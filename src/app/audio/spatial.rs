//! World/listener integration for the recovered Wwise spatial calculations.
use crate::gameplay::sound::environment::{self, ControlLevels, FilterRay};
use crate::{
    assets::wwise::{Attenuation, MediaProperties},
    gameplay::sound::{
        panning::{Rule, Stereo},
        spatial, Emitter,
    },
};
use bevy::prelude::*;
use hashbrown::HashMap;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) struct Position {
    pub position: Vec3,
    pub front: Option<Vec3>,
}

/// The runtime supplies at most the event, breath, and time-dilation
/// parameters to a playing voice. Keep this short-lived collection on the
/// stack so every voice update does not allocate a temporary Vec.
pub(super) struct Parameters {
    values: [(u32, f32); 3],
    len: usize,
}
impl Parameters {
    fn new(parameter: Option<(u32, f32)>) -> Self {
        let values = [(0, 0.0); 3];
        let mut result = Self { values, len: 0 };
        if let Some(parameter) = parameter {
            result.push(parameter);
        }
        result
    }
    fn remove(&mut self, id: u32) {
        let mut write = 0;
        for read in 0..self.len {
            let value = self.values[read];
            if value.0 != id {
                self.values[write] = value;
                write += 1;
            }
        }
        self.len = write;
    }
    fn push(&mut self, value: (u32, f32)) {
        debug_assert!(self.len < self.values.len());
        if self.len < self.values.len() {
            self.values[self.len] = value;
            self.len += 1;
        }
    }
    pub(super) fn as_slice(&self) -> &[(u32, f32)] {
        &self.values[..self.len]
    }
}

pub(super) struct Propagated {
    pub positions: Vec<Position>,
    pub levels: ControlLevels,
    pub auxiliary: Vec<crate::gameplay::sound::auxiliary::Send>,
}

pub(super) struct Targets {
    pub gains: [f32; 4],
    /// Game, then user sends; each is reduced independently across rays.
    pub auxiliary: [[f32; 4]; 2],
    pub voice_filters: [f32; 2],
    pub output_filters: [Option<f32>; 2],
    /// Dry, game-send and user-send volume of the loudest admitted ray,
    /// before panning: 1410fc0f0 takes each connection's volume from these.
    pub rays: [f32; 3],
}

/// Per-kind maximum of the admitted rays' volumes.
fn loudest(rays: impl IntoIterator<Item = [f32; 3]>) -> [f32; 3] {
    rays.into_iter().fold([0.0; 3], |loudest, ray| {
        std::array::from_fn(|kind| loudest[kind].max(ray[kind]))
    })
}

#[derive(Resource)]
pub(super) struct Scene {
    listener: Option<spatial::Listener>,
    motion: crate::gameplay::sound::admission::ListenerMotion,
    minimum: environment::Levels,
    reflection: bool,
    collects_environment: bool,
    rule: Rule,
    panner: Stereo,
    emitters: HashMap<Emitter, Position>,
    propagated: HashMap<Emitter, Propagated>,
    rates: HashMap<Emitter, (f32, bool)>,
    frozen_count: usize,
    time_dilation: Option<u32>,
    /// 4c1160 AA(-2) belongs to all objects of the real player's Audio
    ///component, including its camera-joint sound object, not equipment.
    breath_parameter: Option<(u32, f32)>,
    observe_sources: Option<super::observation::SourceSamples>,
    blink_epoch: Option<Arc<std::sync::atomic::AtomicU64>>,
    closed: bool,
}
impl Default for Scene {
    fn default() -> Self {
        Self {
            listener: None,
            motion: Default::default(),
            minimum: environment::Levels::default(),
            reflection: false,
            collects_environment: false,
            rule: Rule::Speakers,
            panner: Stereo::default(),
            emitters: HashMap::new(),
            propagated: HashMap::new(),
            rates: HashMap::new(),
            frozen_count: 0,
            time_dilation: None,
            breath_parameter: None,
            observe_sources: None,
            blink_epoch: None,
            closed: false,
        }
    }
}
impl Scene {
    pub(super) fn observe_sources(
        &mut self,
        sink: super::observation::SourceSamples,
        blink: Arc<std::sync::atomic::AtomicU64>,
    ) {
        self.observe_sources = Some(sink);
        self.blink_epoch = Some(blink);
    }
    pub(super) fn blink_epoch(&self) -> Option<Arc<std::sync::atomic::AtomicU64>> {
        self.blink_epoch.clone()
    }
    pub(super) fn observes_sources(&self) -> bool {
        self.observe_sources.is_some()
    }
    pub(super) fn source_observer(&self) -> Option<super::observation::SourceSamples> {
        self.observe_sources.clone()
    }
    pub(super) fn close(&mut self) {
        self.closed = true;
    }
    /// Reopen this SAME owner only after genuine object-return acknowledgements
    /// emptied outgoing level entries. Menu state and source-observer sink stay.
    pub(super) fn open_level(&mut self) -> Result<(), String> {
        if self.objects().any(|emitter| emitter != Emitter::Menu) {
            return Err("audio spatial level opened before registered objects returned".into());
        }
        self.listener = None;
        self.motion = Default::default();
        self.minimum = environment::Levels::default();
        self.reflection = false;
        self.collects_environment = false;
        self.time_dilation = None;
        self.breath_parameter = None;
        self.closed = false;
        Ok(())
    }
    pub(super) fn release_object(&mut self, emitter: Emitter) {
        self.emitters.remove(&emitter);
        self.propagated.remove(&emitter);
        if self
            .rates
            .remove(&emitter)
            .is_some_and(|(_, frozen)| frozen)
        {
            self.frozen_count = self.frozen_count.saturating_sub(1);
        }
    }
    /// The existing object state, including objects which never admitted a
    /// voice. Iteration borrows identity keys; it owns no second object table.
    pub(super) fn objects(&self) -> impl Iterator<Item = Emitter> + '_ {
        self.emitters
            .keys()
            .chain(self.propagated.keys())
            .chain(self.rates.keys())
            .copied()
    }
    /// An actual object can have been registered by a delivered animation key
    /// even when no declaration/startup voice populated the equipment journal.
    pub(super) fn equipment_owner(
        &self,
        entity: crate::gameplay::entity_lifetime::EntityId,
    ) -> Result<Option<Emitter>, String> {
        let mut owner = None;
        for emitter in self.objects().map(Emitter::player_owner) {
            if !matches!(emitter,Emitter::Equipment{entity:actual,..} if actual==entity) {
                continue;
            }
            if owner.is_some_and(|previous| previous != emitter) {
                return Err(format!(
                    "registered equipment sound objects disagree on owner part for {entity:?}"
                ));
            }
            owner = Some(emitter);
        }
        Ok(owner)
    }

    pub fn emitter(&self, emitter: Emitter) -> Option<Position> {
        self.emitters.get(&emitter).copied()
    }
    ///709ee0/709f70 publishes the actual object frame independently of listener availability.
    pub(super) fn publish_frame(&mut self, emitter: Emitter, position: Position) {
        if !self.closed || emitter == Emitter::Menu {
            self.emitters.insert(emitter, position);
        }
    }
    /// Already accepted A9 posts drain before708620 returns their exact slot.
    /// This explicit handoff is not admission by a stopped pose producer.
    pub(super) fn publish_accepted_frame(&mut self, emitter: Emitter, position: Position) {
        self.emitters.insert(emitter, position);
    }
    pub fn propagated(&self, emitter: Emitter) -> Option<&Propagated> {
        self.propagated.get(&emitter)
    }
    pub fn listener(&self) -> Option<spatial::Listener> {
        self.listener
    }
    pub fn listener_motion(&self) -> Option<crate::gameplay::sound::admission::ListenerMotion> {
        self.listener.map(|_| self.motion)
    }
    pub fn minimum(&self) -> environment::Levels {
        self.minimum
    }
    pub fn collects_environment(&self) -> bool {
        self.collects_environment
    }
    pub fn set_rate(&mut self, emitter: Emitter, rate: f32, frozen: bool) {
        if !self.closed || emitter == Emitter::Menu {
            if let Some((_, old_frozen)) = self.rates.get(&emitter) {
                if *old_frozen != frozen {
                    if frozen {
                        self.frozen_count += 1;
                    } else {
                        self.frozen_count = self.frozen_count.saturating_sub(1);
                    }
                }
            } else if frozen {
                self.frozen_count += 1;
            }
            self.rates.insert(emitter, (rate, frozen));
        }
    }
    pub fn reflection_normal(&self) -> Option<Vec3> {
        self.listener
            .filter(|_| self.reflection)
            .map(|listener| listener.axis.z_axis)
    }
    pub fn publish(
        &mut self,
        emitter: Emitter,
        position: Position,
        propagated: Propagated,
        rate: f32,
        frozen: bool,
    ) {
        if self.closed && emitter != Emitter::Menu {
            return;
        }
        self.emitters.insert(emitter, position);
        self.propagated.insert(emitter, propagated);
        if let Some((_, old_frozen)) = self.rates.get(&emitter) {
            if *old_frozen != frozen {
                if frozen {
                    self.frozen_count += 1;
                } else {
                    self.frozen_count = self.frozen_count.saturating_sub(1);
                }
            }
        } else if frozen {
            self.frozen_count += 1;
        }
        self.rates.insert(emitter, (rate, frozen));
    }
    pub fn frozen(&self, emitter: Emitter) -> bool {
        self.rates.get(&emitter).is_some_and(|(_, frozen)| *frozen)
    }
    pub fn has_frozen(&self) -> bool {
        self.frozen_count != 0
    }
    pub(super) fn parameters(&self, emitter: Emitter, parameter: Option<(u32, f32)>) -> Parameters {
        let mut parameters = Parameters::new(parameter);
        if emitter.player_owner() == Emitter::PlayerBody {
            if let Some((id, value)) = self.breath_parameter {
                parameters.remove(id);
                parameters.push((id, value));
            }
        }
        if let (Some(id), Some(&(rate, _))) = (self.time_dilation, self.rates.get(&emitter)) {
            // The component's time parameter is written after posting the
            // event (140708b00), and replaces any prior value of the same ID.
            parameters.remove(id);
            parameters.push((id, rate));
        }
        parameters
    }
}

pub(super) fn update(
    mut scene: ResMut<Scene>,
    cameras: Query<&Transform, With<Camera3d>>,
    player: Option<Res<super::super::player::PlayerState>>,
    mix: Res<super::AudioMix>,
    clock: Option<Res<crate::gameplay::game_clock_runtime::ClockRuntime>>,
) {
    // c5b70 stores the last published frame in the registered sound object;
    // c68e0/709ee0/709f70 can skip updates without invalidating it. Only
    // reap_retiring_objects' real return ACK calls release_object. A withdrawn
    // animation/presentation producer is not middleware unregistration.
    scene.time_dilation = mix.time_dilation;
    scene.listener = None;
    scene.minimum = environment::Levels::default();
    scene.reflection = false;
    scene.collects_environment = false;
    let rate = clock
        .as_ref()
        .and_then(|clock| {
            clock
                .clock()
                .ok()?
                .entity_rates(clock.player_timespace().ok()?)
        })
        .map(|rates| rates[1]);
    if let Some(player) = player.as_ref().and_then(|state| state.player.as_ref()) {
        scene.breath_parameter = player.breath_audio().and_then(|audio| audio.parameter());
        if let Some((listener, settings)) = player.sound_listener() {
            scene.listener = Some(listener);
            scene.minimum = settings.minimum;
            scene.reflection = settings.swap_back_to_front;
            scene.collects_environment = settings.collects_environment;
        }
        // Global listener/UI controls still update; closing only withdraws
        // world pose admission, so returned aliases cannot be recreated.
        if !scene.closed {
            for emitter in [
                Emitter::PlayerBody,
                Emitter::PlayerLeftArm,
                Emitter::PlayerRightArm,
                Emitter::PlayerLeftEquipment,
                Emitter::PlayerRightEquipment,
            ] {
                if let Some((position, axis)) = player.sound_transform(emitter) {
                    scene.emitters.insert(
                        emitter,
                        Position {
                            position,
                            front: Some(axis.x_axis),
                        },
                    );
                    if let Some(rate) = rate {
                        if let Some(value) = player.sound_rate(emitter, rate) {
                            scene.rates.insert(emitter, (value, rate == 0.0));
                        }
                    }
                }
            }
            player.visit_equipment_audio_frames(|emitter, position, axis, settings| {
                scene.emitters.insert(
                    emitter,
                    Position {
                        position,
                        front: Some(axis.x_axis),
                    },
                );
                if let Some(rate) = rate {
                    scene
                        .rates
                        .insert(emitter, (settings.rate(rate), rate == 0.0));
                }
            });
            player.visit_animation_sound_emitters(|emitter| {
                if let Some((position, axis)) = player.sound_transform(emitter) {
                    scene.emitters.insert(
                        emitter,
                        Position {
                            position,
                            front: Some(axis.x_axis),
                        },
                    );
                    if let Some(rate) = rate {
                        if let Some(value) = player.sound_rate(emitter, rate) {
                            scene.rates.insert(emitter, (value, rate == 0.0));
                        }
                    }
                }
            });
        }
    }
    // G is a host diagnostic camera; ordinary gameplay uses the component's
    // declared skeleton joints above, independently of the rendered camera.
    if player.as_ref().is_some_and(|state| state.debug_free_fly) {
        scene.listener = cameras.single().ok().map(|camera| {
            let game = |value| Vec3::from_array(super::super::view_to_game(value));
            spatial::Listener {
                position: game(camera.translation),
                axis: Mat3::from_cols(
                    game(*camera.right()),
                    game(*camera.up()),
                    game(*camera.forward()),
                ),
                distance_scale: 1.0,
            }
        });
    }
    if let Some(listener) = scene.listener {
        scene.motion.publish(listener.position);
    }
    scene.rule = if crate::platform::console::shared()
        .read()
        .cvars
        .int("s_useHeadphoneMode")
        .unwrap_or(0)
        != 0
    {
        Rule::Headphones
    } else {
        Rule::Speakers
    };
}

pub(super) struct Voice {
    attenuation: Option<Arc<Attenuation>>,
}

impl Voice {
    pub fn read(
        properties: &MediaProperties,
        attenuations: &HashMap<u32, Arc<Attenuation>>,
    ) -> Result<Option<Self>, String> {
        let Some(node) = properties
            .nodes
            .iter()
            .find(|node| node.positioning_flags & 1 != 0)
        else {
            return Ok(None);
        };
        let Some(positioning) = &node.positioning_3d else {
            return Ok(None);
        };
        if positioning.flags & 3 != 1 {
            return Err("Wwise automated positioning requires its path runtime".into());
        }
        let attenuation = if positioning.attenuation == 0 {
            None
        } else {
            Some(
                attenuations
                    .get(&positioning.attenuation)
                    .cloned()
                    .ok_or_else(|| {
                        format!(
                            "missing Wwise attenuation {:#010x}",
                            positioning.attenuation
                        )
                    })?,
            )
        };
        if attenuation
            .as_ref()
            .is_some_and(|attenuation| !attenuation.rtpcs.is_empty())
        {
            return Err("Wwise attenuation RTPCs require spatial property evaluation".into());
        }
        Ok(Some(Self { attenuation }))
    }

    pub fn targets(
        &self,
        scene: &Scene,
        position: Option<Position>,
        channels: u16,
    ) -> Result<Targets, String> {
        let position = position.ok_or("spatial Wwise event has no emitter position")?;
        self.direction_targets(scene, &[position], channels)
    }

    pub fn propagated_targets(
        &self,
        scene: &Scene,
        propagated: &Propagated,
        channels: u16,
        settings: &crate::assets::wwise::EnvironmentSettings,
    ) -> Result<Targets, String> {
        // 1410fcf50 leaves the connection matrices and filter outputs zero
        // when no output rays are admitted; cb3b0's ray reduction is skipped.
        if propagated.positions.is_empty() {
            return Ok(Targets {
                gains: [0.0; 4],
                auxiliary: [[0.0; 4]; 2],
                voice_filters: [0.0; 2],
                output_filters: [None; 2],
                rays: [0.0; 3],
            });
        }
        let listener = scene
            .listener
            .ok_or("propagated Wwise event has no listener")?;
        let attenuation = self.attenuation.as_deref();
        let cone = attenuation.and_then(|attenuation| attenuation.cone.as_ref());
        let mut matrices = Vec::with_capacity(propagated.positions.len());
        let mut rays = Vec::with_capacity(propagated.positions.len());
        let mut volumes = Vec::with_capacity(propagated.positions.len());
        for &position in &propagated.positions {
            let (matrix, _, volume) = self.ray_targets_with_environment(
                scene,
                position,
                channels,
                Some((settings, propagated.levels)),
            )?;
            matrices.push(matrix);
            volumes.push(volume);
            let ray = listener.ray(position.position, position.front.unwrap_or(Vec3::ZERO), 1.0);
            let gains = spatial::gains(
                attenuation,
                ray,
                cone.map_or(0.0, |cone| cone.outside_volume_db),
            );
            rays.push(FilterRay {
                levels: propagated.levels,
                distance: std::array::from_fn(|index| {
                    attenuation
                        .and_then(|attenuation| {
                            spatial::curve(attenuation, 3 + index, ray.distance)
                        })
                        .unwrap_or(0.0)
                }),
                cone: cone.map_or([0.0; 2], |cone| {
                    [
                        gains.cone_ratio * cone.low_pass,
                        gains.cone_ratio * cone.high_pass,
                    ]
                }),
            });
        }
        let filters = environment::filters(settings, &rays, [0.0; 2])?;
        let [gains, game, user] = crate::gameplay::sound::panning::send_directions(matrices);
        Ok(Targets {
            gains,
            auxiliary: [game, user],
            voice_filters: filters.voice,
            output_filters: filters.output,
            rays: loudest(volumes),
        })
    }

    /// Mode 2's per-channel maximum and minimum ray filters (1410cbbb0,
    /// 141104200, 1410cb3b0). The level owner supplies its projected positions.
    pub fn direction_targets(
        &self,
        scene: &Scene,
        positions: &[Position],
        channels: u16,
    ) -> Result<Targets, String> {
        let [first, remaining @ ..] = positions else {
            return Err("spatial Wwise event has no admitted position".into());
        };
        let first = self.ray_targets(scene, *first, channels)?;
        if remaining.is_empty() {
            let [gains, game, user] = first.0;
            return Ok(Targets {
                gains,
                auxiliary: [game, user],
                voice_filters: first.1,
                output_filters: [None; 2],
                rays: first.2,
            });
        }
        let mut matrices = vec![first.0];
        let mut volumes = vec![first.2];
        let mut filters = [100.0; 2];
        for index in 0..2 {
            if first.1[index] <= filters[index] {
                filters[index] = first.1[index];
            }
        }
        for position in remaining {
            let (matrix, next, volume) = self.ray_targets(scene, *position, channels)?;
            matrices.push(matrix);
            volumes.push(volume);
            for index in 0..2 {
                if next[index] <= filters[index] {
                    filters[index] = next[index];
                }
            }
        }
        let [gains, game, user] = crate::gameplay::sound::panning::send_directions(matrices);
        Ok(Targets {
            gains,
            auxiliary: [game, user],
            voice_filters: filters,
            output_filters: [None; 2],
            rays: loudest(volumes),
        })
    }

    fn ray_targets(
        &self,
        scene: &Scene,
        position: Position,
        channels: u16,
    ) -> Result<([[f32; 4]; 3], [f32; 2], [f32; 3]), String> {
        self.ray_targets_with_environment(scene, position, channels, None)
    }

    fn ray_targets_with_environment(
        &self,
        scene: &Scene,
        position: Position,
        channels: u16,
        environment: Option<(&crate::assets::wwise::EnvironmentSettings, ControlLevels)>,
    ) -> Result<([[f32; 4]; 3], [f32; 2], [f32; 3]), String> {
        let listener = scene
            .listener
            .ok_or("spatial Wwise event has no listener")?;
        let attenuation = self.attenuation.as_deref();
        let cone = attenuation.and_then(|attenuation| attenuation.cone.as_ref());
        if cone.is_some() && position.front.is_none() {
            return Err("coned Wwise event has no emitter orientation".into());
        }
        let ray = listener.ray(position.position, position.front.unwrap_or(Vec3::ZERO), 1.0);
        let mut gains = spatial::gains(
            attenuation,
            ray,
            cone.map_or(0.0, |cone| cone.outside_volume_db),
        );
        // 1410ccd30 applies environment gain to the ray before 1410cbbb0
        // multiplies its speaker coefficients; preserve that float order.
        if let Some((settings, levels)) = environment {
            gains = environment::gains(settings, levels, gains);
        }
        let spread = spatial::spread(attenuation, ray);
        let focus = spatial::focus(attenuation, ray);
        let pan = match channels {
            1 => [
                scene.panner.gains(ray.azimuth, spread, focus, scene.rule),
                [0.0; 2],
            ],
            2 => scene
                .panner
                .stereo_gains(ray.azimuth, spread, focus, scene.rule),
            _ => return Err("spatial audio above stereo requires its input speaker layout".into()),
        };
        let filters = spatial::filters(
            attenuation,
            ray,
            gains.cone_ratio,
            cone.map_or([0.0; 2], |cone| [cone.low_pass, cone.high_pass]),
            [0.0; 2],
        );
        let volume = [gains.dry, gains.game_auxiliary, gains.user_auxiliary];
        Ok((
            crate::gameplay::sound::panning::send_matrices(pan, gains),
            filters,
            volume,
        ))
    }
}
