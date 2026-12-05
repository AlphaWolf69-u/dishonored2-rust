//! Selected power and real UsePower/Blink state instances. The app executes
//! family callbacks on input/release; these states own arm scenes and motion.
use bevy_math::Vec3;

use super::{
    combat::{ActionDecl, ActionRuntime, ActionStep, ActionType},
    diagnostics::{TraversalEvent, TraversalHistory},
    states::{Frame, Scenes, StateId},
    Player,
};
use crate::{
    assets::entities::Value,
    gameplay::{
        options::decl::atom,
        powers::{
            self,
            action::{Action, Scenes as SceneHost},
            traversal::{BlinkContact, BlinkMotion, BlinkStep},
            Admission, AdmissionContext, Cast, Phase,
        },
    },
};

#[derive(Clone, Debug, PartialEq)]
pub struct UsePowerDecl {
    pub action: ActionDecl,
    pub windblast: bool,
    pub out_of_mana: Option<String>,
    pub out_of_mana_slide: Option<String>,
}
impl UsePowerDecl {
    pub fn read(fields: &[(String, Value)]) -> Result<Self, String> {
        let path = |name| {
            atom(fields, name)
                .filter(|v| !v.is_empty() && !v.eq_ignore_ascii_case("NULL"))
                .map(str::to_owned)
        };
        let mut action = ActionDecl::read(fields)?;
        // 1408560c0 writes 1 at decl+0x70: ACTION_ONRELEASE, overriding
        // arkDeclPlayerStateAction's ONPRESS default when not authored.
        if atom(fields, "m_type").is_none() {
            action.kind = ActionType::Release;
        }
        Ok(Self {
            action,
            windblast: false,
            out_of_mana: path("m_outOfManaMidnight"),
            out_of_mana_slide: path("m_outOfManaMidnightSlide"),
        })
    }
}

#[derive(Default)]
pub struct Runtime {
    pub selected: Option<Cast>,
    /// 140619640/14061c1a0: an owned power entity survives unequip. Move
    /// its one mutable Cast between this table and selected, preserving
    /// native cooldown/free-window timestamps until actual item depletion.
    owned_casts: hashbrown::HashMap<i32, (Cast, Scenes)>,
    scenes: Scenes,
    action: Action,
    pub now: f64,
    owned: bool,
    family_available: bool,
    health_overcast: bool,
    cost_factor: f32,
    pub active: bool,
    pub cancel: bool,
    pub blink: Option<BlinkMotion>,
    pub(super) traversal_history: TraversalHistory,
    pub grapple: Option<super::grapple_state::Runtime>,
    pub grapple_pending: bool,
    pub(super) grapple_feedback: std::sync::Arc<super::grapple_state::Feedback>,
    pub grapple_effects: Vec<super::grapple_state::Effect>,
    pub grapple_equipment_events: Vec<super::grapple_state::EquipmentEvent>,
    pub(super) grapple_scenes: std::sync::Arc<Scenes>,
    pub blink_pending: bool,
    contacts: Vec<BlinkContact>,
    previous_posture: usize,
    pub blink_finished: bool,
    pub(super) blink_restart_time: bool,
    blink_from_swimming: bool,
    pub sound_events: Vec<u32>,
    camera_modifier_applied: bool,
    camera_gamepad: bool,
    action_state: ActionRuntime,
    action_button: i32,
    execution_requested: bool,
    mana_potion_requested: bool,
    pub blink_mantle_sensor: Option<super::sensors::MantleSensor>,
    ///8603b0 chooses sensor2 while12 is still active, before the host's
    ///batched deactivation callbacks run.
    pub blink_mantle_requested: bool,
    pub mantle_sensor_swapped: bool,
    pub blink_from_sprinting: bool,
    pub blink_from_sliding: bool,
    pub blink_from_falling: bool,
    pub blink_aborted: bool,
    input_pressure: f32,
    input_analog: bool,
    cooldown_bypass: bool,
    lifecycle: Vec<PowerLifecycle>,
    attribute_messages: u32,
    wind_released: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct PowerInputs {
    pub held: bool,
    pub pressure: f32,
    pub analog: bool,
}

impl Runtime {
    pub fn frame_work_pending(&self) -> bool {
        self.selected
            .as_ref()
            .is_some_and(|cast| cast.phase() != Phase::Idle)
            || self.active
            || self.cancel
            || self.execution_requested
            || self.mana_potion_requested
            || self.grapple_pending
            || self.blink_pending
            || self.blink_finished
            || self.blink_aborted
            || self.blink_mantle_requested
            || self.mantle_sensor_swapped
            || self.grapple.as_ref().is_some_and(|run| run.has_activity())
            || !self.grapple_effects.is_empty()
            || !self.grapple_equipment_events.is_empty()
            || !self.sound_events.is_empty()
            || !self.lifecycle.is_empty()
            || self.attribute_messages != 0
            || self.wind_released
    }

    pub(super) fn write_diagnostics(&self, report: &mut String) {
        use std::fmt::Write;
        let _ = writeln!(report, "  power selected={:?} phase={:?} owned={} available={} active={} cancel={} execution_requested={} action={:?} button={} pressure={} analog={} overcast={} cost_factor={} cooldown_bypass={} potion_requested={}", self.selected.as_ref().map(|cast| cast.settings.id), self.selected.as_ref().map(Cast::phase), self.owned, self.family_available, self.active, self.cancel, self.execution_requested, self.action_state, self.action_button, self.input_pressure, self.input_analog, self.health_overcast, self.cost_factor, self.cooldown_bypass, self.mana_potion_requested);
        let _ = writeln!(report, "    blink present={} pending={} finished={} aborted={} contacts={} grapple present={} pending={} effects={} equipment_events={} sound_events={} lifecycle_callbacks={}", self.blink.is_some(), self.blink_pending, self.blink_finished, self.blink_aborted, self.contacts.len(), self.grapple.is_some(), self.grapple_pending, self.grapple_effects.len(), self.grapple_equipment_events.len(), self.sound_events.len(), self.lifecycle.len());
        if let Some(cast) = &self.selected {
            let _ = writeln!(
                report,
                "    power clock={} last_cast={:?} cooldown={} cooldown_ready={} bypass={}",
                self.now,
                cast.last_cast_time(),
                cast.settings.cooldown,
                cast.cooldown_ready(self.now, !self.cooldown_bypass),
                self.cooldown_bypass
            );
        }
        if let Some(motion) = &self.blink {
            motion.write_diagnostics(report);
        }
        self.traversal_history.write(report);
    }
}
#[derive(Clone, Copy, Debug)]
pub enum PowerLifecycle {
    Began(i32),
    Finished { id: i32, committed: bool },
}

/// 8567a0/856b00/856b30 delegate action+d0/d8/e0 to the power's
/// +138/+140/+148 virtuals, rather than the UsePower declaration defaults.
/// Vtables: BendTime141b9b748, Blink141b9bb78, Grapple141b52818,
/// Windblast141b53488. Their release/message and wait policies are distinct.
fn action_policy(id: i32) -> Option<(ActionType, bool)> {
    match id {
        1 | 10 => Some((ActionType::Message, true)),
        2 | 6 => Some((ActionType::Release, false)),
        _ => None,
    }
}
fn action_scene(action: &mut ActionRuntime, id: i32, handle: u32, decl: &ActionDecl) {
    action.after_scene(handle, decl);
    if let Some((_, wait)) = action_policy(id) {
        action.set_wait_for_midnight(wait);
        // All four implemented component classes return literal false at
        // +148, independent of the base action's m_waitBeforeExecute member.
        action.set_wait_for_execute(false);
    }
}

struct PreparedScenes<'a, 'b> {
    scenes: &'a Scenes,
    fallback: &'a Scenes,
    midnight: &'a mut super::midnight::Midnight,
    md6: [&'b str; super::midnight::TARGETS],
    animations: super::midnight::Cast<'b>,
    sounds: &'a mut Vec<u32>,
    /// The game LCG (gameLocal+0x600f8) random graph conditions draw from.
    random: &'a mut u32,
    wind_loop: Option<bool>,
    cancel_event: Option<u32>,
}
impl SceneHost for PreparedScenes<'_, '_> {
    type Error = String;
    fn start(&mut self, path: &str) -> Result<u32, String> {
        let scene = self
            .scenes
            .get(path)
            .or_else(|| self.fallback.get(path))
            .ok_or_else(|| format!("power scene was not prepared: {path}"))?;
        let parts = self
            .md6
            .iter()
            .enumerate()
            .filter(|(_, model)| !model.is_empty())
            .fold(0u8, |mask, (index, _)| mask | (1 << index));
        let booleans = [("ShoudLoop", self.wind_loop.unwrap_or(false))];
        self.midnight.start_with_bools(
            scene,
            self.md6,
            1.0,
            self.animations,
            parts,
            0.0,
            if self.wind_loop.is_some() {
                &booleans
            } else {
                &[]
            },
            self.random,
        )
    }
    fn stop(&mut self, handle: u32) {
        self.midnight.stop(handle);
    }
    fn finished(&self, handle: u32) -> bool {
        self.midnight.finished(handle)
    }
    fn cancel_sound(&mut self, _path: &str) {
        if let Some(event) = self.cancel_event {
            self.sounds.push(event);
        }
    }
}

pub fn can_use(frame: &Frame<'_>, decl: &UsePowerDecl) -> bool {
    let runtime = &*frame.powers;
    runtime.selected.as_ref().is_some_and(|cast| {
        runtime.owned
            && runtime.family_available
            && decl.windblast == (cast.settings.id == 10)
            && cast.phase() == Phase::Idle
            && cast.cooldown_ready(runtime.now, !runtime.cooldown_bypass)
            && runtime.action_state.can_activate(runtime.now, &decl.action)
    })
}
pub fn activate_use(frame: &mut Frame<'_>, sliding: bool, decl: &UsePowerDecl) -> bool {
    let runtime = &mut *frame.powers;
    let Some(cast) = runtime.selected.as_mut() else {
        return false;
    };
    let mut scenes = PreparedScenes {
        scenes: &runtime.scenes,
        fallback: frame.scenes,
        midnight: frame.midnight,
        md6: frame.md6,
        animations: frame.animations,
        sounds: &mut runtime.sound_events,
        random: frame.random,
        wind_loop: decl
            .windblast
            .then(|| attribute_changed(frame.attributes, "ARK_ATTRIBUTE_WINDBLAST_SHOCKWAVE")),
        cancel_event: cast
            .settings
            .cancel_sound_event
            .as_ref()
            .map(|event| event.id),
    };
    let admission = cast.admission(
        runtime.now,
        frame.mana,
        frame.attributes,
        frame.mana_replenishes,
        &AdmissionContext {
            owned: runtime.owned,
            family_available: runtime.family_available,
            check_recharge_target: false,
            cost_factor: runtime.cost_factor,
            health_overcast: runtime.health_overcast,
            health: frame.health,
        },
    );
    if admission != Admission::Allowed {
        // 856160 uses the actual mana-potion owner only when the current
        // target also cannot fund this cast. It still plays failure/quit.
        if admission == Admission::InsufficientMana
            && crate::platform::console::shared()
                .read()
                .cvars
                .int("ark_inventory_mana_potion_autouse")
                .unwrap_or(1)
                != 0
            && cast.admission(
                runtime.now,
                frame.mana,
                frame.attributes,
                frame.mana_replenishes,
                &AdmissionContext {
                    owned: runtime.owned,
                    family_available: runtime.family_available,
                    check_recharge_target: true,
                    cost_factor: runtime.cost_factor,
                    health_overcast: runtime.health_overcast,
                    health: frame.health,
                },
            ) == Admission::InsufficientMana
        {
            runtime.mana_potion_requested = true;
        }
        let failed = if sliding {
            decl.out_of_mana_slide
                .as_deref()
                .or(decl.out_of_mana.as_deref())
        } else {
            decl.out_of_mana.as_deref()
        };
        if let Some(path) = failed {
            if let Err(error) = scenes.start(path) {
                scenes.midnight.last_start_error = Some(error);
            }
        }
        return false;
    }
    match runtime.action.begin(cast, sliding, &mut scenes) {
        Ok(true) => {
            runtime.camera_gamepad = !frame.keyboard;
            runtime.action_state.activate(&decl.action, false);
            // 8549c0 publishes the actual scene into base+24 as well as
            // UsePower's in/loop output handle.
            let mut handle = runtime.action.scene_handle();
            if let Some(path) = &decl.action.midnight {
                match scenes.start(path) {
                    Ok(value) => handle = value,
                    Err(error) => {
                        scenes.midnight.last_start_error = Some(error);
                        return false;
                    }
                }
            }
            action_scene(
                &mut runtime.action_state,
                cast.settings.id,
                handle,
                &decl.action,
            );
            runtime.wind_released = false;
            runtime.active = true;
            runtime.cancel = false;
            runtime.execution_requested = false;
            runtime
                .lifecycle
                .push(PowerLifecycle::Began(cast.settings.id));
            true
        }
        Ok(false) => false,
        Err(error) => {
            scenes.midnight.last_start_error = Some(error);
            false
        }
    }
}
pub fn update_use(frame: &mut Frame<'_>, sliding: bool, decl: &UsePowerDecl) -> bool {
    let runtime = &mut *frame.powers;
    let Some(cast) = runtime.selected.as_ref() else {
        return false;
    };
    if runtime.cancel || !runtime.owned || !runtime.family_available {
        return false;
    }
    if cast.phase() == Phase::Cast
        && !runtime.action_state.executed()
        && runtime.action_state.finish_execution(&decl.action) == ActionStep::Quit
    {
        return false;
    }
    if cast.admission(
        runtime.now,
        frame.mana,
        frame.attributes,
        frame.mana_replenishes,
        &AdmissionContext {
            owned: runtime.owned,
            family_available: runtime.family_available,
            check_recharge_target: false,
            cost_factor: runtime.cost_factor,
            health_overcast: runtime.health_overcast,
            health: frame.health,
        },
    ) != Admission::Allowed
    {
        return false;
    }
    let mut scenes = PreparedScenes {
        scenes: &runtime.scenes,
        fallback: frame.scenes,
        midnight: frame.midnight,
        md6: frame.md6,
        animations: frame.animations,
        sounds: &mut runtime.sound_events,
        random: frame.random,
        wind_loop: decl
            .windblast
            .then(|| attribute_changed(frame.attributes, "ARK_ATTRIBUTE_WINDBLAST_SHOCKWAVE")),
        cancel_event: cast
            .settings
            .cancel_sound_event
            .as_ref()
            .map(|event| event.id),
    };
    let kind = action_policy(cast.settings.id).map_or(decl.action.kind, |policy| policy.0);
    let step = runtime.action_state.update_with_type(
        frame.dt,
        &decl.action,
        frame.controller.down(runtime.action_button),
        scenes.finished(runtime.action_state.scene),
        false,
        kind,
    );
    match step {
        ActionStep::Execute if cast.phase() == Phase::Aiming => runtime.execution_requested = true,
        ActionStep::Quit => return false,
        _ => {}
    }
    let previous_scene = runtime.action.scene_handle();
    match runtime.action.update(cast, sliding, &mut scenes) {
        Ok(()) => {
            let handle = runtime.action.scene_handle();
            if handle != 0 && handle != previous_scene {
                action_scene(
                    &mut runtime.action_state,
                    cast.settings.id,
                    handle,
                    &decl.action,
                );
            }
            // 6924f0: actual released latch controls the authored loop.
            if decl.windblast
                && !runtime.wind_released
                && attribute_changed(frame.attributes, "ARK_ATTRIBUTE_WINDBLAST_SHOCKWAVE")
                && frame.controller.released(runtime.action_button)
            {
                if cast.settings.windblast.as_ref().is_some_and(|settings| {
                    runtime.action_state.elapsed() < settings.hold_minimal_duration_for_shockwave
                }) {
                    scenes
                        .midnight
                        .set_bool(runtime.action.entry_handle(), "ShoudLoop", false);
                }
                if let Err(error) = scenes.midnight.send_message(
                    runtime.action_state.scene,
                    "Loop",
                    false,
                    scenes.animations,
                    scenes.random,
                ) {
                    scenes.midnight.last_start_error = Some(error);
                    return false;
                }
                runtime.wind_released = true;
            }
            true
        }
        Err(error) => {
            scenes.midnight.last_start_error = Some(error);
            false
        }
    }
}
pub fn deactivate_use(frame: &mut Frame<'_>, sliding: bool) {
    let runtime = &mut *frame.powers;
    if let Some(cast) = runtime.selected.as_mut() {
        if runtime.active {
            runtime.lifecycle.push(PowerLifecycle::Finished {
                id: cast.settings.id,
                committed: cast.phase() == Phase::Cast,
            });
        }
        let mut scenes = PreparedScenes {
            scenes: &runtime.scenes,
            fallback: frame.scenes,
            midnight: frame.midnight,
            md6: frame.md6,
            animations: frame.animations,
            sounds: &mut runtime.sound_events,
            random: frame.random,
            wind_loop: None,
            cancel_event: cast
                .settings
                .cancel_sound_event
                .as_ref()
                .map(|event| event.id),
        };
        if let Err(error) = runtime.action.finish(cast, sliding, &mut scenes) {
            scenes.midnight.last_start_error = Some(error);
            runtime.action.stop(&mut scenes);
            cast.finish();
        }
    }
    runtime.active = false;
    runtime.cancel = false;
    runtime.action_state.deactivate(runtime.now);
    runtime.execution_requested = false;
}
pub fn activate_blink(frame: &mut Frame<'_>) {
    let runtime = &mut *frame.powers;
    if let Some(motion) = &runtime.blink {
        runtime.traversal_history.record(
            frame.physics,
            frame.action_time,
            TraversalEvent::BlinkBegin {
                request: motion.request.clone(),
                previous_velocity: motion.prior_velocity,
            },
        );
    }
    runtime.blink_pending = false;
    runtime.blink_finished = false;
    runtime.blink_aborted = false;
    runtime.blink_mantle_requested = false;
    runtime.previous_posture = frame.physics.posture;
    runtime.blink_from_swimming = frame.swimming;
    frame.controller.disable_actions(0x4000);
    frame.physics.instant_motion();
    frame.physics.disable_gravity(true);
    frame.physics.set_gravity_velocity(Vec3::ZERO);
    frame.physics.set_posture(4, 0.0);
    // 857300 suspends the regular ledge search during transit. Sensor 2
    // continues sampling the destination until the state hands it to mantle.
    frame.mantle_sensor.enabled = false;
    if let Some(motion) = &runtime.blink {
        if motion.request.camera_source != Vec3::ZERO {
            frame.physics.set_position(motion.request.camera_source);
        }
        frame
            .vault_sensor
            .enable(true, frame.physics.ground_ray_normal_average);
        frame
            .vault_sensor
            .set_query_frame(motion.request.final_position, frame.axis);
    }
    frame.requests.push_angular(0, Vec3::ZERO);
}
pub fn update_blink(frame: &mut Frame<'_>) -> Option<StateId> {
    let runtime = &mut *frame.powers;
    let motion = runtime.blink.as_mut()?;
    // bevy_backend: movement requests are rebuilt per frame here, whereas
    // the native owner retains its angular-zero request and instant limits.
    // Republish those same values after underlying navigation updates.
    frame.physics.set_motion_limits(
        super::physics::UNSET,
        super::physics::UNSET,
        super::physics::UNSET,
        super::physics::UNSET,
    );
    frame.requests.push_angular(0, Vec3::ZERO);
    match motion.step(
        frame.physics.position(),
        frame.physics.velocity,
        frame.dt,
        &runtime.contacts,
    ) {
        Ok(BlinkStep::Velocity(velocity)) => {
            frame.requests.push_linear(0, velocity);
            None
        }
        step => {
            // 858950 sends a final short step, a blocking contact and low
            // velocity through the same 858010(false) placement and posture
            // handoff. Only the completed short step submits zero velocity.
            if step.is_ok() {
                frame.requests.push_linear(0, Vec3::ZERO);
            }
            let mut position = motion.request.final_position;
            //858010: saved entry mode1 subtracts PhysicsPlayer+15c,
            //the authored posture7 z_offset, from the final destination.
            if runtime.blink_from_swimming {
                position.z -= frame
                    .physics
                    .posture_settings(super::shape::POSTURE_SWIMMING)
                    .z_offset;
            }
            runtime.traversal_history.record(
                frame.physics,
                frame.action_time,
                TraversalEvent::BlinkPlace {
                    interrupted_by: step.err(),
                    position,
                },
            );
            frame.physics.set_position(position);
            runtime.blink_finished = true;
            Some(StateId(motion.request.exit_state))
        }
    }
}
pub fn deactivate_blink(frame: &mut Frame<'_>) {
    let runtime = &mut *frame.powers;
    // 857a30 clears the override and releases the destination sensor.
    frame
        .vault_sensor
        .enable(false, frame.physics.ground_ray_normal_average);
    frame.mantle_sensor.enabled = true;
    if !runtime.blink_finished {
        runtime.traversal_history.record(
            frame.physics,
            frame.action_time,
            TraversalEvent::BlinkInterrupted,
        );
    }
    frame.physics.disable_gravity(false);
    frame.controller.enable_actions(0x4000);
    runtime.blink_finished = true;
    runtime.blink_pending = false;
}

impl Player {
    /// Move the single selected Cast into the player. Shared immutable
    /// prepared scenes retain their existing resource owner leases.
    pub fn equip_power(&mut self, cast: Cast, scenes: Scenes) -> bool {
        if self.powers.active {
            return false;
        }
        let id = cast.settings.id;
        if let Some(selected) = &self.powers.selected {
            return selected.settings.id == id;
        }
        self.register_power(cast, scenes);
        self.equip_registered_power(id)
    }
    pub fn register_power(&mut self, cast: Cast, scenes: Scenes) -> bool {
        let id = cast.settings.id;
        if self
            .powers
            .selected
            .as_ref()
            .is_some_and(|selected| selected.settings.id == id)
            || self.powers.owned_casts.contains_key(&id)
        {
            return false;
        }
        self.powers.owned_casts.insert(id, (cast, scenes));
        true
    }
    pub fn equip_registered_power(&mut self, id: i32) -> bool {
        if self.powers.active {
            return false;
        }
        if let Some(selected) = &self.powers.selected {
            return selected.settings.id == id;
        }
        let Some((cast, scenes)) = self.powers.owned_casts.remove(&id) else {
            return false;
        };
        self.powers.selected = Some(cast);
        self.powers.scenes = scenes;
        self.powers.action_button = self
            .controller
            .mapping
            .iter()
            .find(|mapping| mapping.state == power_state(id))
            .map_or(0, |mapping| mapping.action);
        true
    }
    /// Actual equipment Deactivate/Stop callback (14061c1a0/14061c2a0),
    /// after the outgoing equipment scene has reached its native boundary.
    pub fn unequip_power(&mut self) {
        if let Some(cast) = self.powers.selected.as_mut() {
            if self.powers.active {
                self.powers.lifecycle.push(PowerLifecycle::Finished {
                    id: cast.settings.id,
                    committed: cast.phase() == Phase::Cast,
                });
            }
            let mut scenes = PreparedScenes {
                scenes: &self.powers.scenes,
                fallback: &self.scenes,
                midnight: &mut self.body.midnight,
                md6: super::body::cast_md6(&self.md6, &self.body.arms, &self.body.equipment),
                animations: super::body::cast(
                    &self.body.animations,
                    &self.body.arms,
                    &self.body.equipment,
                ),
                sounds: &mut self.powers.sound_events,
                random: &mut self.random,
                wind_loop: None,
                cancel_event: cast
                    .settings
                    .cancel_sound_event
                    .as_ref()
                    .map(|event| event.id),
            };
            self.powers.action.stop(&mut scenes);
            cast.finish();
        }
        self.powers.active = false;
        self.powers.cancel = false;
        self.powers.execution_requested = false;
        self.powers.action_state.deactivate(self.powers.now);
        self.machine.quit(StateId::USE_POWER);
        self.machine.quit(StateId::USE_WINDBLAST);
        self.update_power_camera_modifier();
        if let Some(cast) = self.powers.selected.take() {
            let scenes = std::mem::take(&mut self.powers.scenes);
            self.powers
                .owned_casts
                .insert(cast.settings.id, (cast, scenes));
        }
    }
    /// Call only for the actual inventory record's quantity-to-zero/removal
    /// callback, after the family world owner retires any live components.
    pub fn remove_power(&mut self, id: i32) {
        if self
            .powers
            .selected
            .as_ref()
            .is_some_and(|cast| cast.settings.id == id)
        {
            self.unequip_power();
        }
        self.powers.owned_casts.remove(&id);
    }
    pub fn has_registered_power(&self, id: i32) -> bool {
        self.powers
            .selected
            .as_ref()
            .is_some_and(|cast| cast.settings.id == id)
            || self.powers.owned_casts.contains_key(&id)
    }
    pub fn selected_power(&self) -> Option<&Cast> {
        self.powers.selected.as_ref()
    }
    /// HUD availability uses the same61bce0 result as casting. Ownership, magic
    /// suppression, actual family availability and mana use one admission.
    pub fn selected_power_hud_status(&self) -> Option<(i32, bool)> {
        let cast = self.powers.selected.as_ref()?;
        let available = cast.admission(
            self.powers.now,
            &self.mana,
            &self.attributes,
            self.mana_replenishes,
            &AdmissionContext {
                owned: self.powers.owned,
                family_available: self.powers.family_available,
                check_recharge_target: false,
                cost_factor: self.powers.cost_factor,
                health_overcast: self.powers.health_overcast,
                health: self.health.current(),
            },
        ) == Admission::Allowed;
        Some((cast.settings.id, available))
    }
    pub fn selected_power_mut(&mut self) -> Option<&mut Cast> {
        self.powers.selected.as_mut()
    }
    pub fn power_cast_active(&self, id: i32) -> bool {
        self.powers.active
            && self
                .powers
                .selected
                .as_ref()
                .is_some_and(|cast| cast.settings.id == id && cast.phase() != Phase::Idle)
    }
    pub fn take_power_sound_events(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.powers.sound_events)
    }
    pub fn take_power_lifecycle_events(&mut self) -> Vec<PowerLifecycle> {
        std::mem::take(&mut self.powers.lifecycle)
    }
    /// The existing attribute owner calls this once for each actual d6
    /// notification; inventory retains its separate attached callback.
    pub fn power_attribute_changed(&mut self) {
        self.powers.attribute_messages = self.powers.attribute_messages.wrapping_add(1);
    }
    pub fn take_power_attribute_change_count(&mut self) -> u32 {
        std::mem::take(&mut self.powers.attribute_messages)
    }
    pub fn set_power_time(&mut self, now: f64) {
        self.powers.now = now;
    }
    pub fn set_power_admission(
        &mut self,
        now: f64,
        owned: bool,
        family_available: bool,
        health_overcast: bool,
        cost_factor: f32,
    ) {
        self.powers.now = now;
        self.powers.owned = owned;
        self.powers.family_available = family_available;
        self.powers.health_overcast = health_overcast;
        self.powers.cost_factor = cost_factor;
    }
    pub fn set_power_cooldown_bypass(&mut self, bypass: bool) {
        self.powers.cooldown_bypass = bypass;
    }
    /// Capture the authored eAction's analog value alongside the controller's
    /// existing held latch; the host forwards the same input events once.
    pub fn update_power_inputs(&mut self, events: &[super::controller::ActionEvent]) {
        for event in events
            .iter()
            .filter(|event| event.action == self.powers.action_button)
        {
            self.powers.input_analog = event.flags & 2 != 0;
            self.powers.input_pressure = if event.flags & 1 == 0 {
                0.0
            } else if self.powers.input_analog {
                event.value[0]
            } else {
                1.0
            };
        }
    }
    pub fn clear_power_inputs(&mut self) {
        self.powers.input_pressure = 0.0;
        self.powers.input_analog = false;
    }
    pub fn power_inputs(&self) -> PowerInputs {
        let held = self.controller.down(self.powers.action_button);
        PowerInputs {
            held,
            pressure: if self.powers.input_analog {
                self.powers.input_pressure
            } else if held {
                1.0
            } else {
                0.0
            },
            analog: self.powers.input_analog,
        }
    }
    pub fn request_power_use(&mut self) -> bool {
        if self.powers.active {
            return false;
        }
        let Some(selected) = self.powers.selected.as_ref() else {
            return false;
        };
        self.machine.request(power_state(selected.settings.id));
        true
    }
    pub fn power_release_ready(&self) -> bool {
        self.powers.active
            && self
                .powers
                .selected
                .as_ref()
                .is_some_and(|cast| cast.phase() == Phase::Aiming)
    }
    pub fn take_power_mana_potion_request(&mut self) -> bool {
        std::mem::take(&mut self.powers.mana_potion_requested)
    }
    pub fn take_power_execution_request(&mut self) -> bool {
        std::mem::take(&mut self.powers.execution_requested) && self.power_release_ready()
    }
    pub fn power_execution_pending(&self) -> bool {
        self.powers.execution_requested && self.power_release_ready()
    }
    /// 8566f0 calls8551c0 at the real family ExecuteFinished boundary.
    /// Finish immediately after the accepted callback; an automatic family
    /// hold cast still uses856c50's next-update committed-flag path.
    pub fn finish_power_execution(&mut self) {
        let id = power_state(
            self.powers
                .selected
                .as_ref()
                .map_or(-1, |cast| cast.settings.id),
        );
        let quit = self.machine.state(id).is_some_and(|state| {
            if let super::states::Kind::UsePower(decl) = &state.decl.kind {
                self.powers.action_state.finish_execution(&decl.action) == ActionStep::Quit
            } else {
                false
            }
        });
        if quit {
            self.machine.quit(id);
        }
    }
    pub fn power_action_message(&mut self, handle: u32) {
        if !self.powers.active {
            return;
        }
        if let Some(state) = self.machine.state(power_state(
            self.powers
                .selected
                .as_ref()
                .map_or(-1, |cast| cast.settings.id),
        )) {
            if let super::states::Kind::UsePower(decl) = &state.decl.kind {
                let kind = self
                    .powers
                    .selected
                    .as_ref()
                    .and_then(|cast| action_policy(cast.settings.id))
                    .map_or(decl.action.kind, |policy| policy.0);
                self.powers.execution_requested |=
                    self.powers.action_state.message_with_type(kind, handle) == ActionStep::Execute;
            }
        }
    }
    pub fn cancel_power_use(&mut self) {
        self.powers.cancel = true;
        self.machine.quit(StateId::USE_POWER);
        self.machine.quit(StateId::USE_WINDBLAST);
    }
    /// 14061bc20/14061be50. Run immediately after state transitions, before
    /// camera update: DAT141b9b5d0=-100 turns (1-factor) into a percentage.
    pub fn update_power_camera_modifier(&mut self) {
        let active = self.powers.active;
        if active == self.powers.camera_modifier_applied {
            return;
        }
        let factor = if self.powers.camera_gamepad {
            self.powers
                .selected
                .as_ref()
                .map_or(1.0, |cast| cast.settings.camera_speed_factor)
        } else {
            1.0
        };
        self.apply_attribute_modifier(
            "player-power-camera",
            0,
            "ARK_ATTRIBUTE_CAMERA_ROTATION_FACTOR",
            0.0,
            (1.0 - factor) * -100.0,
            0.0,
            active,
            self.powers.now,
        );
        self.powers.camera_modifier_applied = active;
    }
    /// Family-specific callback only: failed targeting/spawn must never call
    /// this. Native RNG is shared with the player's other random consumers.
    pub fn commit_power_cast(&mut self, now: f64, cost_factor: f32) -> bool {
        if !self.power_release_ready() {
            return false;
        }
        let random = &mut self.random;
        let factor = powers::attribute_random_cost_factor(&self.attributes, || {
            crate::random::lcg_step(random)
        });
        let Some(deficit) = self.powers.selected.as_mut().and_then(|cast| {
            cast.commit(
                now,
                &mut self.mana,
                &self.attributes,
                cost_factor,
                factor,
                self.mana_replenishes,
            )
        }) else {
            return false;
        };
        if self.powers.health_overcast && deficit > 0.0 {
            self.health.damage(deficit, &self.attributes);
        }
        true
    }
    pub fn begin_blink(&mut self, motion: BlinkMotion) -> bool {
        if !self.machine.blink_request_allowed()
            || self.powers.blink_pending
            || self.machine.is_active(StateId::BLINKING)
        {
            return false;
        }
        self.powers.blink = Some(motion);
        self.powers.blink_pending = true;
        self.machine.request(StateId::BLINKING);
        true
    }
    pub fn set_blink_mantle(&mut self, sensor: super::sensors::MantleSensor) {
        self.powers.blink_mantle_sensor = Some(sensor);
    }
    pub fn take_blink_mantle(&mut self) -> Option<super::sensors::MantleSensor> {
        if self.machine.is_active(StateId::BLINKING)
            || self.machine.is_active(StateId::MANTLE)
            || self.powers.mantle_sensor_swapped
        {
            None
        } else {
            self.powers.blink_mantle_sensor.take()
        }
    }
    pub fn set_blink_contacts(&mut self, contacts: &[BlinkContact]) {
        self.powers.contacts.clear();
        self.powers.contacts.extend_from_slice(contacts);
    }
    pub fn blink_finished(&self) -> bool {
        self.powers.blink_finished
    }
    pub fn blink_aborted(&self) -> bool {
        self.powers.blink_aborted
    }
    pub fn take_blink_mode_restart(&mut self) -> bool {
        std::mem::take(&mut self.powers.blink_restart_time)
    }
    pub fn take_finished_blink(&mut self) -> Option<BlinkMotion> {
        if self.powers.blink_finished && !self.machine.is_active(StateId::BLINKING) {
            self.powers.blink_finished = false;
            self.powers.blink.take()
        } else {
            None
        }
    }
}

fn power_state(id: i32) -> StateId {
    if id == 10 {
        StateId::USE_WINDBLAST
    } else {
        StateId::USE_POWER
    }
}
/// The executable compares each upgrade attribute with its authored base.
pub fn attribute_changed(attributes: &super::states::Attributes, tag: &str) -> bool {
    attributes
        .0
        .get(tag)
        .zip(attributes.1.get(tag))
        .is_some_and(|(value, declaration)| *value != declaration.base)
}

impl Runtime {
    pub(super) fn refresh_owned_cooldown(&mut self, id: i32) {
        if let Some(cast) = self.selected.as_mut().filter(|cast| cast.settings.id == id) {
            cast.refresh_cooldown(self.now);
        } else if let Some((cast, _)) = self.owned_casts.get_mut(&id) {
            cast.refresh_cooldown(self.now);
        }
    }
}
