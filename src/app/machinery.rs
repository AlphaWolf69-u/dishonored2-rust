//! Client wiring for archive-defined constrained ambient machinery.
mod rigid_motors;
use std::sync::Arc;

use bevy::prelude::*;
use hashbrown::HashMap;

use super::model_motion::{ModelMotionBindings, ModelPose};
use crate::{
    archive::Catalog,
    entities::{Document, PlacedModel},
    gameplay::{game_clock_runtime::ClockRuntime, machinery_world::MachineryWorld},
};

struct SceneAsset {
    animation: crate::gameplay::scene_animation::SceneAnimation,
    model: crate::bmd6::SkinModel,
}
struct SceneSkin {
    asset: Arc<SceneAsset>,
    publication: super::skin_publication::SkinPublication,
    scene_pose_scratch: Option<crate::gameplay::player::animation::Pose>,
    time: Option<i32>,
    lod: crate::gameplay::entity_lod::EntityLod,
    visible_previous: bool,
    source: Option<usize>,
    physics_skin: Option<usize>,
    failed: bool,
}

/// Loading-only handoff. Articulated bodies and wind-driven rigs retain their existing provider.
#[derive(Default)]
pub(super) struct ConstraintAdmission {
    pub legacy: hashbrown::HashSet<String>,
    pub motors: hashbrown::HashSet<String>,
    rigid: Vec<crate::entities::machinery::recipes::AssemblyRecipe>,
    windmills: Vec<crate::entities::machinery::WindmillSettings>,
}

impl ConstraintAdmission {
    fn stage(&mut self, recipes: &mut crate::entities::machinery::recipes::MachineryRecipes) {
        let mut retained = Vec::new();
        for assembly in recipes.assemblies.drain(..) {
            let mut motors = assembly.joints.iter().filter(|joint| joint.motor.is_some());
            let Some(motor) = motors.next() else {
                retained.push(assembly);
                continue;
            };
            let eligible = motor.entity_a.is_some()
                && motor.entity_b.is_some()
                && motors.next().is_none()
                && assembly
                    .joints
                    .iter()
                    .all(|joint| joint.joint_a.is_none() && joint.joint_b.is_none())
                && assembly.bodies.len() == 2
                && assembly
                    .bodies
                    .iter()
                    .all(|b| b.wind.is_none() && b.attached_to.is_none())
                && assembly.bodies.iter().any(|b| b.mass.is_some());
            if eligible {
                self.motors.insert(motor.constraint_id.clone());
                self.rigid.push(assembly);
            } else {
                retained.push(assembly);
            }
        }
        recipes.assemblies = retained;
        for motor in std::mem::take(&mut recipes.windmills) {
            if self.motors.contains(&motor.constraint) {
                self.windmills.push(motor);
            } else {
                recipes.windmills.push(motor);
            }
        }
    }

    // Each connected assembly has one solver owner. If any companion joint
    // cannot be hosted by the gameplay world, preserve the existing assembly.
    pub(super) fn unavailable_assemblies(
        &self,
        available: &hashbrown::HashSet<&str>,
    ) -> hashbrown::HashSet<&str> {
        self.rigid
            .iter()
            .filter(|assembly| {
                assembly
                    .joints
                    .iter()
                    .any(|joint| !available.contains(joint.constraint_id.as_str()))
            })
            .flat_map(|assembly| {
                assembly
                    .joints
                    .iter()
                    .map(|joint| joint.constraint_id.as_str())
            })
            .collect()
    }

    pub(super) fn finish(
        self,
        machinery: &mut AmbientMachinery,
        scene: &mut super::physics_scene::PhysicsScene,
        live: &crate::gameplay::entity_lifetime::LiveEntities,
        events: &mut crate::gameplay::entity_events::EntityEvents,
    ) -> Result<(), String> {
        let mut fallback = crate::entities::machinery::recipes::MachineryRecipes {
            assemblies: Vec::new(),
            windmills: Vec::new(),
            systems: Vec::new(),
            unsupported: Vec::new(),
        };
        for assembly in self.rigid {
            let motor = assembly
                .joints
                .iter()
                .find(|joint| joint.motor.is_some())
                .ok_or("staged assembly has no motor")?;
            if let Some(joint) = scene.driven_joint(live, &motor.constraint_id)? {
                machinery
                    .rigid_motors
                    .push(rigid_motors::Motor::new(assembly, joint)?);
            } else {
                fallback.assemblies.push(assembly);
            }
        }
        for windmill in self.windmills {
            if !scene.set_motor(
                live,
                &windmill.constraint,
                None,
                None,
                Some(windmill.speed_degrees * f32::from_bits(0x3c8efa35)),
                None,
            )? {
                fallback.windmills.push(windmill);
            }
        }
        if !fallback.assemblies.is_empty() {
            let first = machinery.physics.bodies.len();
            machinery.physics.append_recipes(&fallback, |_| {})?;
            let warmup = crate::platform::console::shared()
                .read()
                .cvars
                .int("lod_dist_warmup_framecount")
                .unwrap_or(3);
            for body in &mut machinery.physics.bodies[first..] {
                if body.entity_placement.is_some() {
                    body.lod = crate::gameplay::entity_lod::EntityLod::spawned(warmup);
                }
            }
            machinery
                .visible_previous
                .resize(machinery.physics.bodies.len(), false);
        }
        machinery.breakable_endpoints = vec![None; machinery.physics.bodies.len()];
        for (index, body) in machinery.physics.bodies.iter().enumerate() {
            if let Some(placement) = body.placement {
                machinery.breakable_endpoints[index] =
                    scene.link_articulated_breakable(placement, live, events)?;
            }
        }
        Ok(())
    }
}

#[derive(Resource, Default)]
pub(crate) struct AmbientMachinery {
    physics: MachineryWorld,
    rigid_motors: Vec<rigid_motors::Motor>,
    breakable_endpoints: Vec<Option<crate::gameplay::entity_lifetime::EntityId>>,
    scenes: crate::gameplay::scene_motion::SceneMotion,
    /// Per body: its owner's render source, resolved once sources exist.
    sources: Option<Vec<Option<usize>>>,
    /// Render +0x1c31 keeps the main view's visibility for two frame parities.
    visible_previous: Vec<bool>,
    skins: Vec<super::physics_skinning::SystemSkin>,
    scene_skins: HashMap<usize, SceneSkin>,
}
impl AmbientMachinery {
    /// Copy the articulated solver's current transforms into the breakable
    /// release journal before the owner is retired. The scene's published
    /// frame can be one or more updates behind the ambient machinery world,
    /// and each child must retain its own pose when the assembly is detached.
    pub(super) fn snapshot_breakable_frames(
        &self,
        scene: &mut super::physics_scene::PhysicsScene,
        live: &crate::gameplay::entity_lifetime::LiveEntities,
        owner: crate::gameplay::entity_lifetime::EntityId,
    ) -> Result<(), String> {
        let mut hierarchy = vec![owner];
        let mut at = 0;
        while at < hierarchy.len() {
            hierarchy.extend_from_slice(live.children(hierarchy[at])?);
            at += 1;
        }
        for body in &self.physics.bodies {
            let Some(placement) = body.placement else {
                continue;
            };
            if super::breakables::trace_handoff_enabled() {
                eprintln!("ACTION_BREAKABLE_SNAPSHOT placement={placement}");
            }
            let matrix = body.body_transform();
            let frame = crate::gameplay::reference_frame::ReferenceFrame {
                position: matrix[3][..3].try_into().unwrap(),
                basis: std::array::from_fn(|axis| matrix[axis][..3].try_into().unwrap()),
            };
            // The parent placement is owned by the breakable endpoint itself.
            // Several staged children can legally carry the same placement
            // metadata, but they are not additional copies of the parent
            // body's solver pose. Assigning the parent frame to all of them
            // was the source of the repeated upward reset between destruction
            // stages; their own attached/local or scene body frame is handled
            // below instead.
            let matching_entities: Vec<_> = [owner]
                .into_iter()
                .filter(|id| {
                    hierarchy.contains(id)
                        && scene
                            .entities_for_rigid_placement(placement)
                            .any(|candidate| candidate == *id)
                })
                .collect();
            for id in matching_entities {
                if scene.has_breakable_dynamic_snapshot(id) {
                    continue;
                }
                if super::breakables::trace_handoff_enabled() {
                    eprintln!("ACTION_BREAKABLE_SNAPSHOT entity={id:?} placement={placement}");
                }
                scene.snapshot_articulated_breakable_frame(id, frame, body.motion_record())?;
            }
            for (child_placement, child_matrix, motion) in
                self.physics.attached_body_frames(placement)
            {
                let child_frame = crate::gameplay::reference_frame::ReferenceFrame {
                    position: child_matrix[3][..3].try_into().unwrap(),
                    basis: std::array::from_fn(|axis| child_matrix[axis][..3].try_into().unwrap()),
                };
                let matching_entities: Vec<_> = scene
                    .entities_for_rigid_placement(child_placement)
                    .filter(|id| *id != owner && hierarchy.contains(id))
                    .collect();
                for id in matching_entities {
                    if scene.has_breakable_dynamic_snapshot(id) {
                        continue;
                    }
                    if super::breakables::trace_handoff_enabled() {
                        eprintln!("ACTION_BREAKABLE_SNAPSHOT entity={id:?} placement={child_placement} attached=true");
                    }
                    scene.snapshot_articulated_breakable_frame(id, child_frame, motion)?;
                }
            }
        }
        Ok(())
    }

    pub(super) fn retire_breakable(&mut self, id: crate::gameplay::entity_lifetime::EntityId) {
        if let Some(index) = self
            .breakable_endpoints
            .iter()
            .position(|endpoint| *endpoint == Some(id))
        {
            self.physics.retire_body(index);
            self.breakable_endpoints[index] = None;
        }
    }

    /// Read only when the opt-in gameplay constraint observer is running.
    pub(super) fn observe_motor(
        &self,
        joint: crate::gameplay::physics_world::storage::JointId,
    ) -> Option<([usize; 2], [i32; 2], bool, [usize; 2])> {
        let (placements, levels, frozen) = self
            .rigid_motors
            .iter()
            .find_map(|motor| motor.observe(joint))?;
        let ambient_bodies = placements.map(|placement| {
            self.physics
                .bodies
                .iter()
                .filter(|b| b.placement == Some(placement))
                .count()
        });
        Some((placements, levels, frozen, ambient_bodies))
    }
    pub(crate) fn refresh_moving_world(
        &mut self,
        physics: &std::sync::RwLock<crate::gameplay::world_point_query::level::LevelPointQueries>,
    ) -> Result<&crate::gameplay::havok_fx::dynamic_collide::MovingWorld, String> {
        let mut moving = self.physics.build_moving_world();
        if !self.rigid_motors.is_empty() {
            let guard = physics
                .read()
                .map_err(|_| "particle motor world poisoned")?;
            for motor in &mut self.rigid_motors {
                motor.publish_particle_bodies(&guard.storage, &mut moving)?;
            }
        }
        self.physics.replace_moving_world(moving);
        Ok(self.physics.moving_world())
    }
    pub(crate) fn physics_moving_world(
        &self,
    ) -> &crate::gameplay::havok_fx::dynamic_collide::MovingWorld {
        self.physics.moving_world()
    }
    /// Placements whose MD6 vertices are re-posed from simulated bodies.
    pub(super) fn deformed_placements(&self) -> hashbrown::HashSet<usize> {
        self.skins
            .iter()
            .map(|s| s.placement())
            .chain(self.scene_skins.keys().copied())
            .collect()
    }
    pub(super) fn physics_placements(&self) -> hashbrown::HashSet<usize> {
        self.skins.iter().map(|s| s.placement()).collect()
    }
    pub(super) fn scene_layer_active(&self, placement: usize) -> bool {
        self.scene_skins.contains_key(&placement)
    }
    pub(super) fn animated_palette(
        &self,
        placement: usize,
        animation: &[super::physics_skinning::Affine],
        joint_frames: Option<&mut super::joint_frames::JointFrames>,
    ) -> Option<Result<Vec<super::physics_skinning::Affine>, String>> {
        self.skins
            .iter()
            .find(|skin| skin.placement() == placement)
            .map(|skin| skin.animated_palette(&self.physics, animation, joint_frames))
    }
    ///Use the same lower-tree -> Midnight -> physics order as the live
    ///scene publisher, at its actual admitted startup scene clock.
    pub(super) fn initial_joint_matrices(
        &self,
        placement: usize,
        skeleton: &Arc<crate::edge_skeleton::EdgeSkeleton>,
        animations: &super::usable_animation::UsableAnimations,
    ) -> Result<Option<Vec<super::physics_skinning::Affine>>, String> {
        let lower_matrices = animations.initial_joint_matrices(placement, skeleton)?;
        let matrices;
        if let Some(skin) = self.scene_skins.get(&placement) {
            let animation = &skin.asset.animation;
            if !Arc::ptr_eq(animation.skeleton(), skeleton) {
                return Err("attachment and scene skeleton owners differ".into());
            }
            let time = self
                .scenes
                .animated_groups()
                .find_map(|(index, _, _, time)| (index == placement).then_some(time))
                .ok_or("startup scene skin has no admitted scene clock")?;
            let pose = match animations.local_pose(placement) {
                Some((lower_skeleton, lower)) => {
                    if !Arc::ptr_eq(lower_skeleton, skeleton) {
                        return Err("scene and lower tree skeleton owners differ".into());
                    }
                    animation.pose_over(time, lower.clone())?
                }
                None => animation.pose(time)?,
            };
            matrices = Some(animation.matrices_from_pose(&pose)?);
        } else {
            matrices = lower_matrices.map(|pose| pose.to_vec());
        }
        if let Some(skin) = self.skins.iter().find(|skin| skin.placement() == placement) {
            if !Arc::ptr_eq(skin.skeleton(), skeleton) {
                return Err("attachment and physics pose skeleton owners differ".into());
            }
            return Ok(Some(
                skin.current_with_animation(&self.physics, matrices.as_deref())?,
            ));
        }
        Ok(matrices)
    }
    pub(super) fn skin_models(
        &self,
    ) -> impl Iterator<Item = (usize, &std::sync::Arc<crate::bmd6::ModelInfo>)> {
        self.skins
            .iter()
            .map(|skin| (skin.placement(), skin.model()))
    }
    pub(super) fn load_with_texts_cancellable(
        catalog: &Catalog,
        document: Option<&Document>,
        placements: &[PlacedModel],
        texts: &mut crate::assets::declaration_texts::PhysicsSeed,
        shape_sources: &mut crate::physworld::source::ShapeSources,
        cancelled: Option<&dyn Fn() -> bool>,
        mut admitted_constraints: Option<&mut ConstraintAdmission>,
    ) -> Result<Self, String> {
        let Some(document) = document else {
            return Ok(Self::default());
        };
        let mut recipes = crate::entities::machinery::recipes::load_with_sources(
            catalog,
            document,
            placements,
            texts,
            shape_sources,
        )?;
        for diagnostic in &recipes.unsupported {
            warn!("Ambient machinery assembly unsupported: {diagnostic}");
        }
        if let Some(admission) = admitted_constraints.as_deref_mut() {
            admission.stage(&mut recipes);
        }
        let mut world = MachineryWorld::from_recipes_with_constraint_admission(&recipes, |name| {
            if let Some(owners) = admitted_constraints.as_deref_mut() {
                owners.legacy.insert(name.to_owned());
            }
        })?;
        // 14087caa0 -> 14064c820: owners queue for lod_dist_warmup_framecount.
        let warmup = crate::platform::console::shared()
            .read()
            .cvars
            .int("lod_dist_warmup_framecount")
            .unwrap_or(3);
        for body in &mut world.bodies {
            if body.entity_placement.is_some() {
                body.lod = crate::gameplay::entity_lod::EntityLod::spawned(warmup);
            }
        }
        info!("Ambient machinery: {} assemblies, {} bodies, {} constraints, {} unsupported assemblies",recipes.assemblies.len(),world.bodies.iter().filter(|b|b.placement.is_some()).count(),world.joint_count(),recipes.unsupported.len());
        let graphs = crate::entities::scene_motion::load_cancellable(catalog, document, cancelled)?;
        let counter = crate::platform::performance_counter::counter()? as u64;
        let scenes = crate::gameplay::scene_motion::SceneMotion::new(graphs, placements, counter);
        for diagnostic in &scenes.diagnostics {
            warn!("Ambient scene motion: {diagnostic}");
        }
        info!(
            "Ambient scene motion: {} playing groups",
            scenes.playing_count()
        );
        let visible_previous = vec![false; world.bodies.len()];
        let skins = super::physics_skinning::load_skins(catalog, &world, placements);
        // Only playback admitted by the startup graph acquires skeletal data.
        // Each started instance leases an immutable asset; no scene references
        // alone preload rigs, meshes or compressed animations.
        let mut scene_skins = HashMap::new();
        let mut scene_assets = HashMap::new();
        for (placement, clip, group, _) in scenes.animated_groups() {
            let Some(placed) = placements.get(placement) else {
                continue;
            };
            let key = (
                placed.resource_path.clone(),
                Arc::as_ptr(clip) as usize,
                group,
                catalog.has_overlays().then_some(placement),
            );
            let asset =
                scene_assets
                    .entry(key)
                    .or_insert_with(|| -> Result<Arc<SceneAsset>, String> {
                        let declaration = crate::bmd6::declaration_path(&placed.resource_path)
                            .ok_or("scene model is not a compiled MD6")?;
                        let model_name = declaration
                            .strip_prefix("generated/decls/md6def/")
                            .and_then(|name| name.strip_suffix(".decl"))
                            .ok_or("scene MD6 path is invalid")?;
                        let rig = crate::assets::animation_rig::Rig::acquire(catalog, model_name)?;
                        let model = crate::bmd6::ModelSources::acquire_skin_for_rig(
                            catalog,
                            &placed.resource_path,
                            &rig,
                            None,
                        )?;
                        let uid = clip.motion.groups[group].uid;
                        let animation = crate::gameplay::scene_animation::SceneAnimation::load(
                            catalog,
                            rig,
                            Arc::clone(clip),
                            uid,
                        )?;
                        Ok(Arc::new(SceneAsset { animation, model }))
                    });
            match asset {
                Ok(asset) => {
                    if scene_skins.contains_key(&placement) {
                        warn!("Multiple scene animation tracks target placement {placement}");
                        continue;
                    }
                    scene_skins.insert(
                        placement,
                        SceneSkin {
                            asset: Arc::clone(asset),
                            publication: Default::default(),
                            scene_pose_scratch: None,
                            time: None,
                            lod: crate::gameplay::entity_lod::EntityLod::spawned(warmup),
                            visible_previous: false,
                            source: None,
                            physics_skin: skins
                                .iter()
                                .position(|skin| skin.placement() == placement),
                            failed: false,
                        },
                    );
                }
                Err(error) => {
                    warn!("Scene animation unavailable for placement {placement}: {error}")
                }
            }
        }
        info!(
            "Physics systems: {} simulated, {} skinned",
            world.systems.len(),
            skins.len()
        );
        Ok(Self {
            physics: world,
            rigid_motors: Vec::new(),
            breakable_endpoints: Vec::new(),
            scenes,
            sources: None,
            visible_previous,
            skins,
            scene_skins,
        })
    }
}
/// The top render view for 14064cff0: camera position and the game
/// horizontal field of view of the viewport.
fn lod_view(
    cameras: &Query<(&Camera, &Transform, &Projection), With<Camera3d>>,
) -> Option<crate::gameplay::entity_lod::LodView> {
    let (camera, transform, projection) = cameras.single().ok()?;
    let viewport = camera.physical_viewport_size()?;
    let reference = super::reference_fov_from_projection(projection).ok()?;
    let horizontal_fov = crate::tome::render_fov_radians(reference, viewport.x, viewport.y, 1.0)
        .ok()?
        .0;
    let position = super::view_to_game(transform.translation);
    Some(crate::gameplay::entity_lod::LodView {
        positions: [position; 2],
        horizontal_fov,
    })
}

fn lod_distances() -> crate::gameplay::entity_lod::LodDistances {
    let console = crate::platform::console::shared().read();
    let value = |name: &str| console.cvars.float(name).unwrap_or_default();
    crate::gameplay::entity_lod::LodDistances {
        force_visible: value("lod_forcevisibledistance"),
        levels: std::array::from_fn(|i| value(&format!("lod_dist_level{i}"))),
        far: value("lod_dist_far"),
    }
}

/// 14064cd50 for machinery owners: count the warm-up down, then request
/// 14064c1a0 (render owners) or 14064c3a0 (origin only) levels.
fn update_lod_levels(
    machinery: &mut AmbientMachinery,
    view: &crate::gameplay::entity_lod::LodView,
    distances: &crate::gameplay::entity_lod::LodDistances,
    sources: &super::shadow_updates::ModelShadowSources,
    scene: &super::SceneRenderQueue,
    placements: &super::RenderSourcePlacements,
) {
    use crate::gameplay::entity_lod::{origin_level, render_level};
    if machinery.sources.is_none() && !sources.0.is_empty() {
        machinery.sources = Some(
            machinery
                .physics
                .bodies
                .iter()
                .map(|body| {
                    let placement = body.entity_placement?;
                    sources.0.iter().position(|s| s.placement == placement)
                })
                .collect(),
        );
    }
    let mut changes = Vec::new();
    for index in 0..machinery.physics.bodies.len() {
        let Some(placement) = machinery.physics.bodies[index].entity_placement else {
            continue;
        };
        let source = machinery
            .sources
            .as_ref()
            .and_then(|sources| sources[index])
            .and_then(|i| sources.0.get(i));
        let visible_now = source.is_some_and(|source| {
            scene.instances[source.instances.clone()]
                .iter()
                .any(|i| i.visible)
        });
        let visible = visible_now || machinery.visible_previous[index];
        machinery.visible_previous[index] = visible_now;
        let body = &mut machinery.physics.bodies[index];
        if !body.lod.listed() {
            continue;
        }
        let level = match source {
            Some(source) => render_level(
                source.bounds,
                source.flags_1c30,
                visible,
                false,
                view,
                distances,
            ),
            None => match placements.0.get(placement) {
                Some(placed) => origin_level(placed.position, view, distances),
                None => continue,
            },
        };
        if let Some((old, new)) = body.lod.request(level) {
            changes.push((index, old, new));
        }
    }
    for (index, old, new) in changes {
        machinery.physics.entity_level_changed(index, old, new);
    }
    // 54b430 disables the animation tree at LOD >= 6; its scene clock
    // continues so reappearing actors resume at the current scene time.
    for (&placement, skin) in &mut machinery.scene_skins {
        if !skin
            .source
            .and_then(|i| sources.0.get(i))
            .is_some_and(|s| s.placement == placement)
        {
            skin.source = sources.0.iter().position(|s| s.placement == placement);
        }
        let source = skin.source.and_then(|i| sources.0.get(i));
        let visible_now = source.is_some_and(|source| {
            scene.instances[source.instances.clone()]
                .iter()
                .any(|i| i.visible)
        });
        let visible = visible_now || skin.visible_previous;
        skin.visible_previous = visible_now;
        if !skin.lod.listed() {
            continue;
        }
        let level = match source {
            Some(source) => render_level(
                source.bounds,
                source.flags_1c30,
                visible,
                false,
                view,
                distances,
            ),
            None => match placements.0.get(placement) {
                Some(placed) => origin_level(placed.position, view, distances),
                None => continue,
            },
        };
        skin.lod.request(level);
    }
}

struct SceneMotors<'a> {
    ambient: &'a mut MachineryWorld,
    scene: Option<&'a mut super::physics_scene::PhysicsScene>,
    live: Option<&'a crate::gameplay::entity_lifetime::LiveEntities>,
}
impl crate::gameplay::scene_motion::MotorControls for SceneMotors<'_> {
    fn get(&self, id: &str) -> Result<Option<(bool, f32, f32, f32)>, String> {
        if let Some(parameters) = self.ambient.motor_parameters(id) {
            return Ok(Some(parameters));
        }
        match (self.scene.as_deref(), self.live) {
            (Some(scene), Some(live)) => scene.motor_parameters(live, id),
            _ => Ok(None),
        }
    }
    fn set(
        &mut self,
        id: &str,
        enabled: Option<bool>,
        position: Option<f32>,
        velocity: Option<f32>,
        acceleration: Option<f32>,
    ) -> Result<(), String> {
        if !self
            .ambient
            .set_motor_parameters(id, enabled, position, velocity, acceleration)
        {
            if let (Some(scene), Some(live)) = (self.scene.as_deref_mut(), self.live) {
                scene.set_motor(live, id, enabled, position, velocity, acceleration)?;
            }
        }
        Ok(())
    }
}

pub(super) fn update_machinery(
    clock: Res<ClockRuntime>,
    mut machinery: ResMut<AmbientMachinery>,
    mut pending: ResMut<ModelMotionBindings>,
    mut physics_scene: Option<ResMut<super::physics_scene::PhysicsScene>>,
    live: Option<Res<crate::gameplay::entity_lifetime::LiveEntities>>,
    world_wind: Res<super::fog_scene::WorldWind>,
    winds: Option<Res<super::vegetation_wind::VegetationWind>>,
    cameras: Query<(&Camera, &Transform, &Projection), With<Camera3d>>,
    sources: Res<super::shadow_updates::ModelShadowSources>,
    scene: Res<super::SceneRenderQueue>,
    placements: Res<super::RenderSourcePlacements>,
) {
    if !clock.advanced() {
        return;
    }
    let Ok(clock) = clock.clock() else {
        return;
    };
    let machinery = &mut *machinery;
    if let Some(view) = lod_view(&cameras) {
        let distances = lod_distances();
        update_lod_levels(machinery, &view, &distances, &sources, &scene, &placements);
        if let Some(physics) = physics_scene.as_deref_mut() {
            for motor in &mut machinery.rigid_motors {
                if let Err(error) =
                    motor.update_lod(physics, &view, &distances, &sources, &scene, &placements)
                {
                    error!("Unable to apply constraint LOD: {error}");
                }
            }
        }
    }
    if let Err(error) = machinery.scenes.advance_motor_controls(
        clock.delta(3).expect("five clock groups"),
        &mut SceneMotors {
            ambient: &mut machinery.physics,
            scene: physics_scene.as_deref_mut(),
            live: live.as_deref(),
        },
    ) {
        error!("Unable to apply machinery motor control: {error}");
    }
    let manager = winds.as_deref().map(|winds| winds.manager());
    // 7b8340 -> 807680, before the physics step: a body inside trigger winds
    // uses the first (if started); otherwise the registered world wind.
    let actor_seconds = clock.delta(3).expect("five clock groups");
    if actor_seconds > 0. {
        for index in 0..machinery.physics.bodies.len() {
            let body = &machinery.physics.bodies[index];
            let Some(state) = &body.wind else {
                continue;
            };
            let world = world_wind.0.as_ref();
            let wind = if !state.triggers.is_empty() || world.is_none() {
                state.triggers.first().and_then(|&index| {
                    let manager = manager?;
                    manager.trigger_shapes[index]
                        .1
                        .then(|| &manager.triggers[index])
                })
            } else {
                world
            };
            if let Some(wind) = wind {
                let velocity = wind.velocity(Vec3::from_array(body.mass_center()));
                machinery
                    .physics
                    .apply_wind(index, velocity.to_array(), actor_seconds);
            }
        }
    }
    // 8af460 fills exactly two entries from1422952d8: clock groups3/4.
    // Raw wall/view clocks are not physics timespaces.
    machinery.physics.step(std::array::from_fn(|i| {
        clock
            .entity_delta(i as u32)
            .expect("two physics timespaces")
    }));
    if let Some(manager) = manager {
        for body in &mut machinery.physics.bodies {
            body.update_wind_triggers(&manager.trigger_shapes);
        }
    }
    for (index, body) in machinery.physics.bodies.iter().enumerate() {
        let Some(placement) = body.placement else {
            continue;
        };
        if let Some(id) = machinery.breakable_endpoints.get(index).copied().flatten() {
            if let Some(scene) = physics_scene.as_deref_mut() {
                let matrix = body.body_transform();
                let frame = crate::gameplay::reference_frame::ReferenceFrame {
                    position: matrix[3][..3].try_into().unwrap(),
                    basis: std::array::from_fn(|axis| matrix[axis][..3].try_into().unwrap()),
                };
                match scene.publish_articulated_breakable(
                    id,
                    frame,
                    body.motion_record(),
                    clock.frame_marker(),
                ) {
                    Ok(true) => pending.pending.push(ModelPose {
                        placement,
                        delta: body.delta(),
                    }),
                    Ok(false) => {}
                    Err(error) => error!("Unable to publish articulated Breakable pose: {error}"),
                }
            }
        } else {
            pending.pending.push(ModelPose {
                placement,
                delta: body.delta(),
            });
        }
    }
    machinery.scenes.step(
        clock.delta(3).expect("five clock groups"),
        |placement, delta| pending.pending.push(ModelPose { placement, delta }),
    );
}

/// After update_machinery: skin simulated physics-system placements.
pub(super) fn pose_physics_systems(
    mut machinery: ResMut<AmbientMachinery>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<super::ShaderBuffer>>,
    mut queue: ResMut<super::SceneRenderQueue>,
    mut sources: ResMut<super::shadow_updates::ModelShadowSources>,
    placements: Res<super::RenderSourcePlacements>,
    animations: Option<Res<super::usable_animation::UsableAnimations>>,
    mut joint_frames: Option<ResMut<super::joint_frames::JointFrames>>,
) {
    let machinery = &mut *machinery;
    if machinery.skins.is_empty() {
        return;
    }
    super::physics_skinning::pose_physics_systems(
        &mut machinery.skins,
        &machinery.physics,
        &mut meshes,
        &mut buffers,
        &mut queue,
        &mut sources,
        &placements,
        animations.as_deref(),
        |placement| machinery.scene_skins.contains_key(&placement),
        joint_frames.as_deref_mut(),
    );
}

/// Compose the live lower tree and scene tracks before caster collection.
/// Startup loops own independently prepared meshes until map retirement.
pub(super) fn pose_scene_systems(
    mut machinery: ResMut<AmbientMachinery>,
    animations: Option<Res<super::usable_animation::UsableAnimations>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<super::ShaderBuffer>>,
    mut queue: ResMut<super::SceneRenderQueue>,
    mut sources: ResMut<super::shadow_updates::ModelShadowSources>,
    placements: Res<super::RenderSourcePlacements>,
    mut joint_frames: Option<ResMut<super::joint_frames::JointFrames>>,
) {
    let machinery = &mut *machinery;
    let (scenes, skins, physics_skins, physics) = (
        &machinery.scenes,
        &mut machinery.scene_skins,
        &machinery.skins,
        &machinery.physics,
    );
    for (placement, _, _, time) in scenes.animated_groups() {
        let Some(skin) = skins.get_mut(&placement) else {
            continue;
        };
        let lower = animations.as_deref().and_then(|a| a.local_pose(placement));
        if skin.failed || skin.lod.level >= 6 || (skin.time == Some(time) && lower.is_none()) {
            continue;
        }
        if !skin
            .source
            .and_then(|index| sources.0.get(index))
            .is_some_and(|source| source.placement == placement)
        {
            skin.source = sources
                .0
                .iter()
                .position(|source| source.placement == placement);
        }
        let (Some(source_index), Some(placed)) = (skin.source, placements.0.get(placement)) else {
            continue;
        };
        let animation = &skin.asset.animation;
        let result = (|| {
            let matrices = match lower {
                Some((skeleton, pose)) => {
                    if !Arc::ptr_eq(skeleton, animation.skeleton()) {
                        return Err("scene and lower tree skeleton owners differ".into());
                    }
                    let scratch = skin.scene_pose_scratch.get_or_insert_with(|| pose.clone());
                    animation.pose_over_into(time, pose, scratch)?;
                    animation.matrices_from_pose(scratch)?
                }
                None => animation.matrices_from_pose(&animation.pose(time)?)?,
            };
            if let Some(physics_skin) = skin
                .physics_skin
                .and_then(|index| physics_skins.get(index))
                .filter(|skin| skin.placement() == placement)
            {
                if !Arc::ptr_eq(physics_skin.skeleton(), animation.skeleton()) {
                    return Err("scene and physics skeleton owners differ".into());
                }
                physics_skin.animated_palette(physics, &matrices, joint_frames.as_deref_mut())
            } else {
                if let Some(frames) = joint_frames.as_deref_mut() {
                    frames.publish(placement, &matrices);
                }
                // 24c340 uses SIMD-padded banks; this host evaluates only the
                // logical joints. Project the same logical lanes, as usable and
                // physics skin owners do; never invent transforms for padding.
                let inverse = animation
                    .skeleton()
                    .inverse_bind
                    .get(..matrices.len())
                    .ok_or("scene skeleton has fewer inverse bind matrices than joints")?;
                crate::edge_skeleton::skin_palette(&matrices, inverse)
            }
        })();
        match result {
            Ok(palette) => {
                super::skin_publication::publish_target(
                    placed,
                    &mut sources.0[source_index],
                    skin.asset.model.surfaces(),
                    palette,
                    &mut skin.publication,
                    &mut meshes,
                    &mut buffers,
                    &mut queue,
                );
                skin.time = Some(time);
            }
            Err(error) => {
                warn!("Scene pose unavailable for placement {placement}: {error}");
                skin.failed = true;
            }
        }
    }
}
