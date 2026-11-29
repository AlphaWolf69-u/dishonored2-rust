//! Canonical owned buffers used by creation, publication and world queries.
//! This projects the corresponding c8c250 owners; geometry and components are
//! borrowed from the level, never duplicated in a query-only world.
use super::{
    body_creation::{
        BodyCreation, BodyCreationCallbacks, BodyCreationGeometry, BodyInfoModifier,
        DisabledCreationProgress,
    },
    BodyAddition, BodyPublication, PublicationContext, PublicationEvents, TransformCallbacks,
    WorldInfo,
};
use crate::assets::physworld::body::BodyInfo;
use crate::gameplay::{
    body_properties::BodyProperties,
    body_quality::{BodyQualityConfig, BodyQualityLibrary},
    body_storage::{BodyActivation, BodyPropertyBits, BodyStorage},
    broadphase::{BroadphaseQuantization, HybridBroadphase},
    collision_body::{BodyCacheSettings, SweptBoundsStep},
    collision_queries::CollisionQueries,
    constraint_links::{ConstraintLink, ConstraintLinks},
    deactivation::DeactivationWorld,
    materials::MaterialOwner,
    motion_storage::MotionStorage,
    point_query::PointQuantization,
    ray_query::RayQuantization,
    shape_point_query::ShapePointContact,
    shape_ray_query::ShapeRayContact,
    shape_registry::ShapeRegistry,
    signal::Signal,
    space_cells::SpaceCells,
    world_point_query::{WorldPointQuery, WorldPointRequest, WorldQueryShape},
    world_ray_query::{WorldRayQuery, WorldRayRequest},
};
mod body_policy;
pub(crate) mod collision_pairs;
mod joints;
pub(crate) mod material_sources;
mod motion_type;
pub(crate) mod simulation;
pub(crate) use joints::JointId;

pub(crate) struct WorldStorage {
    pub info: WorldInfo,
    pub bodies: BodyStorage,
    pub motions: MotionStorage,
    pub deactivation: DeactivationWorld,
    pub broadphase: HybridBroadphase,
    pub quantization: BroadphaseQuantization,
    pub qualities: BodyQualityLibrary,
    pub(crate) lod_variants: crate::gameplay::body_lod::LodVariants,
    pub cells: SpaceCells,
    pub step: SweptBoundsStep,
    pub phase: u32,
    pub step_index: u32,
    pub properties: Vec<BodyPropertyBits>,
    pub materials: MaterialOwner<usize, usize>,
    pub(crate) material_sources: material_sources::MaterialSources,
    pub(crate) collision_pairs: collision_pairs::CollisionPairs,
    pub motion_properties:
        crate::gameplay::motion_properties::MotionPropertiesLibrary<usize, usize>,
    pub(crate) motion_timespaces: Option<crate::gameplay::motion_timespaces::MotionTimespaces>,
    /// Per-body event chains (world+9e8). The source's signal-head word is an
    /// owned typed signal here; no parallel body-to-subscriber map is needed.
    pub body_events: BodyProperties<
        Signal<crate::gameplay::component_state::entity::ComponentHandle, super::BodyEventCallback>,
    >,
    pub constraint_heads: Vec<u32>,
    pub constraints: Vec<ConstraintLink>,
    pub constraint_next: Vec<[u32; 2]>,
    registry: ShapeRegistry,
    removal_scratch: super::publication::RemovalScratch,
    static_addition: super::publication::StaticAdditionScratch,
    dynamic_addition: super::publication::DynamicAdditionScratch,
    transform_progress: Option<TransformProgress>,
    destruction: Option<DestructionProgress>,
    disabled_creation: Option<DisabledCreationProgress>,
    disabled_creation_busy: bool,
    body_mode_progress: Option<motion_type::BodyModeProgress>,
    policy_progress: Option<body_policy::PolicyProgress>,
    activation_scratch: crate::gameplay::body_activation::BodyActivationController,
    simulation: simulation::SimulationScratch,
    joint_owner: joints::JointOwner,
    simulation_busy: bool,
}

struct TransformProgress {
    body: u32,
    frame: crate::gameplay::shape_transform::ShapeMatrix,
    mode: i32,
    step: u8,
    distances: [f32; 2],
    distance_cursor: Option<crate::gameplay::body_storage::TransformDistanceCursor>,
    cell_cursor: Option<crate::gameplay::body_storage::AttachmentCellCursor>,
    target_cell: u8,
    cell_first: u32,
    solver_active: bool,
    activation: crate::gameplay::body_activation::BodyActivationController,
    constraint_current: u32,
    constraint_visited: usize,
    constraint_cursor: Option<crate::gameplay::constraint_links::ConstraintCursor>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum DestructionPhase {
    Unpublish,
    Notify,
    Resources,
    Motion,
    Release,
}
struct DestructionProgress {
    ids: Vec<u32>,
    mode: i32,
    index: usize,
    phase: DestructionPhase,
    motion_step: u8,
    shared_motion: Option<bool>,
}

const TIMESPACE_PROFILE_REMOVED: usize = 0;

impl WorldStorage {
    ///091270/090fc0 reach the existing body-publication owner. Keep the
    /// world mutation fence and its real geometry/activation callbacks.
    pub(crate) fn apply_body_impulse<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        id: u32,
        impulse: [f32; 4],
        point: Option<[f32; 4]>,
    ) -> Result<bool, String> {
        if !self.publication_idle() {
            return Err("body publication must finish before an impulse".into());
        }
        self.edit_bodies(geometry, events, |creation| {
            creation
                .world
                .apply_impulse(id, impulse, point, creation.callbacks)
        })
    }
    /// GameLocal 1400932d0: use the two real timespaces only for the game world;
    /// acoustic and other hknpWorld consumers keep their constructor library.
    pub(crate) fn initialize_game_timespaces(&mut self) -> Result<(), String> {
        if self
            .motion_timespaces
            .as_ref()
            .is_some_and(|timespaces| timespaces.presets_ready())
        {
            return Err("game physics timespaces are already initialized".into());
        }
        if !self.motion_properties.added.is_empty() {
            return Err("initial motion profiles require the original pre-observer phase".into());
        }
        if self.motion_timespaces.is_none() {
            self.motion_timespaces = Some(
                crate::gameplay::motion_timespaces::MotionTimespaces::new(2)?,
            );
        }
        self.motion_timespaces
            .as_mut()
            .ok_or("physics timespace owner is absent")?
            .initialize_presets(&mut self.motion_properties, |_, _, _, _| {
                unreachable!("no initial profile observers")
            })?;
        self.motion_properties
            .removed
            .subscribe(self.registry.owner(), TIMESPACE_PROFILE_REMOVED);
        Ok(())
    }

    /// Retain exactly this component generation's unpublished c8e5b0 request.
    /// The component keeps its shape/declaration leases through resume or abort.
    pub(crate) fn begin_disabled_component_body(
        &mut self,
        component: crate::gameplay::component_state::entity::ComponentHandle,
        generation: u32,
        info: &BodyInfo,
    ) -> Result<(), String> {
        if self.disabled_creation.is_some() || self.disabled_creation_busy {
            return Err("another disabled component body is being created".into());
        }
        if !self.publication_idle() {
            return Err("world publication must finish before component body creation".into());
        }
        if info.reserved_body_id & 0xffffff != 0xffffff {
            return Err("component creation cannot adopt an externally reserved body slot".into());
        }
        if info.reserved_motion_id != 0x7fff_ffff {
            let motion = self
                .motions
                .get(info.reserved_motion_id)
                .filter(|motion| info.reserved_motion_id != 0 && motion.requires_dynamic_body())
                .ok_or("component creation requires a live dynamic shared motion")?;
            let first = self
                .bodies
                .get(motion.first_body_id)
                .ok_or("shared motion has no live first body")?;
            if first.motion_id != info.reserved_motion_id {
                return Err("shared motion's first body has a different owner".into());
            }
        }
        self.disabled_creation = Some(DisabledCreationProgress::new(
            (component, generation),
            info.clone(),
        ));
        Ok(())
    }

    pub(crate) fn disabled_component_creation_owner(
        &self,
    ) -> Option<(
        crate::gameplay::component_state::entity::ComponentHandle,
        u32,
    )> {
        self.disabled_creation.as_ref().map(|progress| progress.key)
    }

    /// Resume successful reservations/initialization and entered observers
    /// without replaying their already completed phases.
    pub(crate) fn resume_disabled_component_body<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        component: crate::gameplay::component_state::entity::ComponentHandle,
        generation: u32,
    ) -> Result<u32, String> {
        if self.disabled_creation_busy {
            return Err("disabled component body creation is active".into());
        }
        let mut progress = self
            .disabled_creation
            .take()
            .ok_or("disabled component body creation is absent")?;
        if progress.key != (component, generation) {
            self.disabled_creation = Some(progress);
            return Err("disabled component body belongs to another generation".into());
        }
        if progress.aborting {
            self.disabled_creation = Some(progress);
            return Err("disabled component body creation is being retired".into());
        }
        self.disabled_creation_busy = true;
        let result = self.edit_bodies(geometry, events, |mut creation| {
            creation.create_disabled_resumable(&mut progress)
        });
        self.disabled_creation_busy = false;
        if result.is_err() {
            self.disabled_creation = Some(progress);
        }
        result
    }

    /// Complete entered observers, then retire their actual objects. Never
    /// release another component's request or reuse an interrupted reservation.
    pub(crate) fn abort_disabled_component_body<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        component: crate::gameplay::component_state::entity::ComponentHandle,
        generation: u32,
    ) -> Result<(), String> {
        if self.disabled_creation_busy {
            return Err("disabled component body creation is active".into());
        }
        let mut progress = self
            .disabled_creation
            .take()
            .ok_or("disabled component body creation is absent")?;
        if progress.key != (component, generation) {
            self.disabled_creation = Some(progress);
            return Err("disabled component body belongs to another generation".into());
        }
        progress.aborting = true;
        self.disabled_creation_busy = true;
        let result = (|| -> Result<(), String> {
            if progress.abort_step == 0 {
                self.edit_bodies(geometry, events, |mut creation| {
                    creation.finish_creation_callback(&mut progress)
                })?;
                progress.abort_step = 1;
            }
            if progress.abort_step == 1 {
                if progress.step >= 11 {
                    events.destroyed(
                        crate::gameplay::body_activation::ActivationOwners {
                            bodies: &mut self.bodies,
                            motions: &mut self.motions,
                            deactivation: &mut self.deactivation,
                            broadphase: &mut self.broadphase,
                        },
                        &[progress.body],
                    )?;
                }
                progress.abort_step = 2;
            }
            if progress.abort_step == 2 {
                if progress.step >= 9 {
                    self.body_events.release_body(progress.body, |signal| {
                        signal.destroy();
                        Ok(())
                    })?;
                }
                progress.abort_step = 3;
            }
            if progress.abort_step == 3 {
                if progress.attachment_step != 0 && progress.info.reserved_motion_id != 0x7fff_ffff
                {
                    self.bodies.unlink_shared_motion(
                        progress.body,
                        &mut self.motions,
                        &mut self.deactivation,
                        &mut progress.unlink_step,
                    )?;
                } else if progress.attachment_step != 0 {
                    let broadphase = &mut self.broadphase;
                    self.bodies.unlink_last_motion(
                        progress.body,
                        &mut self.motions,
                        &mut self.deactivation,
                        &mut progress.unlink_step,
                        |bodies, motions, deactivation, motion| {
                            events.motion_destroyed(
                                crate::gameplay::body_activation::ActivationOwners {
                                    bodies,
                                    motions,
                                    deactivation,
                                    broadphase: &mut *broadphase,
                                },
                                motion,
                            )
                        },
                    )?;
                } else if progress.info.reserved_motion_id == 0x7fff_ffff
                    && progress.motion != u32::MAX
                    && progress.motion != 0
                {
                    if progress.step == 5 {
                        self.motions
                            .cancel_uninitialized_reservation(progress.motion)?;
                    } else {
                        if progress.step >= 8 {
                            events.motion_destroyed(
                                crate::gameplay::body_activation::ActivationOwners {
                                    bodies: &mut self.bodies,
                                    motions: &mut self.motions,
                                    deactivation: &mut self.deactivation,
                                    broadphase: &mut self.broadphase,
                                },
                                progress.motion,
                            )?;
                        }
                        progress.abort_step = 4;
                        self.motions.release_detached(progress.motion)?;
                    }
                }
                progress.abort_step = 5;
            }
            if progress.abort_step == 4 {
                self.motions.release_detached(progress.motion)?;
                progress.abort_step = 5;
            }
            if progress.abort_step == 5 {
                if progress.body != u32::MAX {
                    self.material_sources.remove(progress.body);
                    self.collision_pairs.retire_body(progress.body);
                    if progress.step < 9 {
                        self.bodies
                            .cancel_uninitialized_reservation(progress.body)?;
                    } else {
                        self.bodies.release_detached(progress.body)?;
                    }
                }
                progress.abort_step = 6;
            }
            Ok(())
        })();
        self.disabled_creation_busy = false;
        if result.is_err() {
            self.disabled_creation = Some(progress);
        }
        result
    }

    pub(crate) fn set_body_transform<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        id: u32,
        frame: crate::gameplay::shape_transform::ShapeMatrix,
        mode: i32,
    ) -> Result<bool, String> {
        if !self.motion_properties.removal_idle() {
            return Err("motion-property removal must finish before publication".into());
        }
        if self.disabled_creation.is_some() || self.disabled_creation_busy {
            return Err("disabled component body creation must finish before a transform".into());
        }
        if !self.activation_scratch.is_idle()
            || self.body_mode_progress.is_some()
            || self.static_addition.body().is_some()
            || self.dynamic_addition.body().is_some()
            || !self.removal_scratch.is_idle()
            || self.destruction.is_some()
        {
            return Err("body publication must finish before a transform".into());
        }
        let mut progress = if let Some(progress) = self.transform_progress.take() {
            if progress.body != id
                || progress.mode != mode
                || !progress
                    .frame
                    .iter()
                    .flatten()
                    .zip(frame.iter().flatten())
                    .all(|(a, b)| a.to_bits() == b.to_bits())
            {
                self.transform_progress = Some(progress);
                return Err("another body transform is incomplete".into());
            }
            progress
        } else {
            let body = self.bodies.get(id).ok_or("transformed body is missing")?;
            if crate::gameplay::shape_transform::matches_transform(
                body.transform,
                frame,
                f32::from_bits(0x3400_0000),
            ) {
                return Ok(false);
            }
            if body.motion_id != 0 {
                self.motions
                    .get(body.motion_id)
                    .ok_or("body transform motion is missing")?;
            }
            TransformProgress {
                body: id,
                frame,
                mode,
                step: 0,
                distances: [0.; 2],
                distance_cursor: None,
                cell_cursor: None,
                target_cell: 0,
                cell_first: 0,
                solver_active: false,
                activation: Default::default(),
                constraint_current: id,
                constraint_visited: 0,
                constraint_cursor: None,
            }
        };
        let result = self.edit_bodies(geometry, events, |creation| {
            if progress.step == 0 {
                creation
                    .world
                    .bodies
                    .get_mut(id)
                    .ok_or("transformed body is missing")?
                    .set_transform(frame);
                progress.step = if creation
                    .world
                    .bodies
                    .get(id)
                    .ok_or("transformed body is missing")?
                    .motion_id
                    == 0
                {
                    1
                } else {
                    10
                };
            }
            if progress.step == 1 {
                // c85860 -> c88590 also handles a published static body.
                // Its old and new bounds wake overlapping sleeping bodies.
                let orientation =
                    crate::assets::physworld::basis_quaternion([frame[0], frame[1], frame[2]]);
                creation.world.update_motion_transform(
                    id,
                    Some(orientation),
                    false,
                    mode,
                    creation.cells,
                    creation.callbacks,
                )?;
                progress.step = 2;
            }
            if progress.step == 2 {
                creation.callbacks.transform_changed(
                    crate::gameplay::body_activation::ActivationOwners {
                        bodies: &mut *creation.world.bodies,
                        motions: &mut *creation.world.motions,
                        deactivation: &mut *creation.world.deactivation,
                        broadphase: &mut *creation.world.broadphase,
                    },
                    id,
                    true,
                )?;
                progress.step = 3;
            }
            if progress.step == 3 {
                creation.callbacks.transform_changed(
                    crate::gameplay::body_activation::ActivationOwners {
                        bodies: &mut *creation.world.bodies,
                        motions: &mut *creation.world.motions,
                        deactivation: &mut *creation.world.deactivation,
                        broadphase: &mut *creation.world.broadphase,
                    },
                    id,
                    false,
                )?;
                progress.step = 4;
            }
            if progress.step == 10 {
                let body = creation
                    .world
                    .bodies
                    .get_mut(id)
                    .ok_or("transformed body is missing")?;
                body.status |= 0x80;
                let motion_id = body.motion_id;
                let orientation =
                    crate::assets::physworld::basis_quaternion([frame[0], frame[1], frame[2]]);
                progress.distances = creation
                    .world
                    .motions
                    .get_mut(motion_id)
                    .ok_or("transformed motion is missing")?
                    .update_body_pose(body, Some(orientation), false);
                progress.step = 11;
            }
            if progress.step == 11 {
                let motion_id = creation
                    .world
                    .bodies
                    .get(id)
                    .ok_or("transformed body is missing")?
                    .motion_id;
                let motion = creation
                    .world
                    .motions
                    .get(motion_id)
                    .ok_or("transformed motion is missing")?;
                let cell = creation.cells.select(motion.pose.center)?;
                if cell != motion.cell {
                    progress.target_cell = cell;
                    progress.cell_first = motion.first_body_id;
                    progress.solver_active =
                        motion.solver_id != 0 && motion.solver_id != 0x7fff_ffff;
                    progress.step = 12;
                } else {
                    progress.step = 16;
                }
            }
            if progress.step == 12 {
                let motion = creation
                    .world
                    .bodies
                    .get(id)
                    .ok_or("transformed body is missing")?
                    .motion_id;
                if progress.solver_active {
                    creation.world.motions.remove_from_solver(motion)?;
                }
                progress.step = 13;
            }
            if progress.step == 13 {
                let motion = creation
                    .world
                    .bodies
                    .get(id)
                    .ok_or("transformed body is missing")?
                    .motion_id;
                creation
                    .world
                    .motions
                    .get_mut(motion)
                    .ok_or("transformed motion is missing")?
                    .cell = progress.target_cell;
                progress.step = 14;
            }
            if progress.step == 14 {
                let motion = creation
                    .world
                    .bodies
                    .get(id)
                    .ok_or("transformed body is missing")?
                    .motion_id;
                if progress.solver_active {
                    creation.world.motions.add_to_solver(motion)?;
                }
                progress.step = 15;
            }
            if progress.step == 15 {
                let cursor = progress.cell_cursor.get_or_insert_with(|| {
                    crate::gameplay::body_storage::AttachmentCellCursor::new(progress.cell_first)
                });
                creation.world.bodies.update_attachment_cell_resumable(
                    progress.cell_first,
                    progress.target_cell,
                    cursor,
                )?;
                progress.step = 16;
            }
            if progress.step == 16 {
                let cursor = progress.distance_cursor.get_or_insert_with(|| {
                    crate::gameplay::body_storage::TransformDistanceCursor::new(id)
                });
                let motions = &mut *creation.world.motions;
                let deactivation = &mut *creation.world.deactivation;
                let broadphase = &mut *creation.world.broadphase;
                creation
                    .world
                    .bodies
                    .accumulate_transform_distance_resumable(
                        id,
                        [progress.distances[0]; 4],
                        [progress.distances[1]; 4],
                        creation.world.step.contact_distance_scale,
                        cursor,
                        |bodies, body| {
                            creation.callbacks.refresh_transform_cache(
                                crate::gameplay::body_activation::ActivationOwners {
                                    bodies,
                                    motions: &mut *motions,
                                    deactivation: &mut *deactivation,
                                    broadphase: &mut *broadphase,
                                },
                                body,
                            )
                        },
                    )?;
                progress.step = 17;
            }
            if progress.step == 17 {
                if creation.world.enable_deactivation
                    && creation
                        .world
                        .bodies
                        .get(id)
                        .ok_or("transformed body is missing")?
                        .broadphase_id
                        != u32::MAX
                {
                    if mode == 0 {
                        creation.world.activate_body_resumable(
                            id,
                            &mut progress.activation,
                            creation.callbacks,
                        )?;
                        progress.step = 22;
                    } else {
                        progress.step = 19;
                    }
                } else {
                    progress.step = 22;
                }
            }
            if progress.step == 19 {
                let body = creation
                    .world
                    .bodies
                    .get(id)
                    .ok_or("transformed body is missing")?;
                if body.flags & 9 == 0 {
                    progress.step = 255;
                    creation
                        .world
                        .deactivation
                        .queue_island(creation.world.bodies, id, 0)?;
                    crate::gameplay::deactivation::queue_attached_bodies(
                        creation.world.bodies,
                        id,
                        &mut creation.world.deactivation.pending_bodies,
                    )?;
                }
                progress.step = 20;
            }
            while progress.step == 20 {
                if progress.constraint_visited >= creation.world.bodies.capacity() {
                    return Err("transformed attachment ring does not close".into());
                }
                let current = progress.constraint_current;
                let cursor = progress
                    .constraint_cursor
                    .get_or_insert_with(|| creation.world.constraints.cursor(current));
                progress.step = 255;
                creation.world.constraints.activate_neighbors_resumable(
                    creation.world.enable_deactivation,
                    creation.world.bodies,
                    current,
                    cursor,
                    |first, second| {
                        creation.world.deactivation.link_bodies(
                            creation.world.bodies,
                            creation.world.motions,
                            first,
                            second,
                            creation.world.step_index,
                        )
                    },
                )?;
                let next = creation
                    .world
                    .bodies
                    .get(current)
                    .ok_or("transformed attachment disappeared")?
                    .next_attached_body_id;
                progress.constraint_visited += 1;
                progress.constraint_current = next;
                progress.constraint_cursor = None;
                progress.step = if next == id { 22 } else { 20 };
            }
            if progress.step == 255 {
                return Err("dynamic transform failed after an invariant mutation".into());
            }
            if progress.step == 22 {
                creation.world.broadphase.mark_bodies([id]);
                let body = creation
                    .world
                    .bodies
                    .get_mut(id)
                    .ok_or("transformed body is missing")?;
                if body.broadphase_id != u32::MAX {
                    body.tim_angle = u16::MAX;
                    body.max_tim_distance = u16::MAX;
                    body.angular_tim_distance = u16::MAX;
                }
                progress.step = 18;
            }
            if progress.step == 18 {
                creation.callbacks.transform_changed(
                    crate::gameplay::body_activation::ActivationOwners {
                        bodies: &mut *creation.world.bodies,
                        motions: &mut *creation.world.motions,
                        deactivation: &mut *creation.world.deactivation,
                        broadphase: &mut *creation.world.broadphase,
                    },
                    id,
                    false,
                )?;
                progress.step = 4;
            }
            Ok(())
        });
        if result.is_err() {
            self.transform_progress = Some(progress);
        }
        result.map(|()| true)
    }

    /// c8e930 dispatches from the body's CURRENT motion-backed bit. Binding
    /// can change a dormant component's mode before its first Start.
    pub(crate) fn add_body_resumable<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        id: u32,
        activation: BodyActivation,
    ) -> Result<(), String> {
        //An accepted partial publication keeps its existing cursor; never
        //select another branch while a callback is awaiting acknowledgement.
        if self.static_addition.body().is_some() {
            return self.add_static_body_resumable(geometry, events, id, activation);
        }
        if self.dynamic_addition.body().is_some() {
            return self.add_dynamic_body_resumable(geometry, events, id, activation);
        }
        let motion_backed = self.bodies.get(id).ok_or("added body is missing")?.flags & 2 != 0;
        if motion_backed {
            self.add_dynamic_body_resumable(geometry, events, id, activation)
        } else {
            self.add_static_body_resumable(geometry, events, id, activation)
        }
    }

    pub(crate) fn add_static_body_resumable<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        id: u32,
        activation: BodyActivation,
    ) -> Result<(), String> {
        if !self.motion_properties.removal_idle() {
            return Err("motion-property removal must finish before publication".into());
        }
        if self.disabled_creation.is_some() || self.disabled_creation_busy {
            return Err("disabled component body creation must finish before publication".into());
        }
        if self.dynamic_addition.body().is_some() {
            return Err("dynamic body publication is incomplete".into());
        }
        if !self.activation_scratch.is_idle()
            || self.body_mode_progress.is_some()
            || !self.removal_scratch.is_idle()
            || self.destruction.is_some()
        {
            return Err("another world publication is incomplete".into());
        }
        if self.transform_progress.is_some() {
            return Err("body transform must finish before publication".into());
        }
        let mut scratch = std::mem::take(&mut self.static_addition);
        let result = self.edit_bodies(geometry, events, |creation| {
            creation
                .world
                .add_static_resumable(id, activation, &mut scratch, creation.callbacks)
        });
        self.static_addition = scratch;
        result
    }

    pub(crate) fn add_dynamic_body_resumable<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        id: u32,
        activation: BodyActivation,
    ) -> Result<(), String> {
        if !self.motion_properties.removal_idle() {
            return Err("motion-property removal must finish before publication".into());
        }
        if self.disabled_creation.is_some() || self.disabled_creation_busy {
            return Err("disabled component body creation must finish before publication".into());
        }
        if self.static_addition.body().is_some() {
            return Err("static body publication is incomplete".into());
        }
        if !self.activation_scratch.is_idle()
            || self.body_mode_progress.is_some()
            || !self.removal_scratch.is_idle()
            || self.destruction.is_some()
        {
            return Err("another world publication is incomplete".into());
        }
        if self.transform_progress.is_some() {
            return Err("body transform must finish before publication".into());
        }
        let mut scratch = std::mem::take(&mut self.dynamic_addition);
        let result = self.edit_bodies(geometry, events, |creation| {
            creation
                .world
                .add_dynamic_resumable(id, activation, &mut scratch, creation.callbacks)
        });
        self.dynamic_addition = scratch;
        result
    }

    /// Host mutation fence for resumable owner operations.
    pub(crate) fn publication_idle(&self) -> bool {
        self.removal_scratch.is_idle()
            && self.destruction.is_none()
            && self.policy_progress.is_none()
            && self.body_mode_progress.is_none()
            && self.activation_scratch.is_idle()
            && self.disabled_creation.is_none()
            && !self.disabled_creation_busy
            && self.motion_properties.removal_idle()
            && self.transform_progress.is_none()
            && self.static_addition.body().is_none()
            && self.dynamic_addition.body().is_none()
    }

    /// 140c8f080 cancels pending publication and removes live broadphase bodies.
    pub(crate) fn unpublish_bodies<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        ids: &[u32],
        mode: i32,
    ) -> Result<(), String> {
        if self.disabled_creation.is_some() || self.disabled_creation_busy {
            return Err("disabled creation must complete or abort before unpublication".into());
        }
        if self.transform_progress.is_some()
            || self.static_addition.body().is_some()
            || self.dynamic_addition.body().is_some()
        {
            return Err(
                "body transform or Start publication must finish before unpublication".into(),
            );
        }
        if self.destruction.is_some() {
            return Err("body destruction must finish before another unpublication".into());
        }
        if self.body_mode_progress.is_some() || !self.activation_scratch.is_idle() {
            return Err("body mode or activation update must finish before unpublication".into());
        }
        //7164c0 numeric joint destruction is consolidated here before the
        //same source Removed signal and before any endpoint body mutation.
        if self.removal_scratch.is_idle() {
            self.retire_body_joints(geometry, events, ids)?;
        }
        let mut scratch = std::mem::take(&mut self.removal_scratch);
        let result = self.edit_bodies(geometry, events, |creation| {
            creation
                .world
                .remove(ids, mode, &mut scratch, creation.callbacks)
        });
        self.removal_scratch = scratch;
        result
    }

    /// 140c8f6b0 releases observers, shape registration, motion and body slots in order.
    pub(crate) fn destroy_bodies<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        ids: &[u32],
        mode: i32,
    ) -> Result<(), String> {
        if self.disabled_creation.is_some() || self.disabled_creation_busy {
            return Err("disabled creation must complete or abort before destruction".into());
        }
        if self.transform_progress.is_some()
            || self.static_addition.body().is_some()
            || self.dynamic_addition.body().is_some()
        {
            return Err(
                "body transform or Start publication must finish before destruction".into(),
            );
        }
        // A failed Stop must finish its own publication request before
        // deinitialization can establish a different destruction owner.
        if self.destruction.is_none() && !self.removal_scratch.is_idle() {
            return Err("body unpublication must finish before destruction".into());
        }
        if self.body_mode_progress.is_some() || !self.activation_scratch.is_idle() {
            return Err("body mode or activation update must finish before destruction".into());
        }
        let mut progress = if let Some(progress) = self.destruction.take() {
            if progress.ids != ids || progress.mode != mode {
                self.destruction = Some(progress);
                return Err("another body destruction is incomplete".into());
            }
            progress
        } else {
            let mut owned = Vec::new();
            owned
                .try_reserve_exact(ids.len())
                .map_err(|error| format!("body destruction identity: {error}"))?;
            owned.extend_from_slice(ids);
            DestructionProgress {
                ids: owned,
                mode,
                index: 0,
                phase: DestructionPhase::Unpublish,
                motion_step: 0,
                shared_motion: None,
            }
        };
        let result = (|| -> Result<(), String> {
            loop {
                match progress.phase {
                    DestructionPhase::Unpublish => {
                        self.unpublish_bodies(geometry, events, &progress.ids, mode)?;
                        progress.phase = DestructionPhase::Notify;
                    }
                    DestructionPhase::Notify => {
                        events.destroyed(
                            crate::gameplay::body_activation::ActivationOwners {
                                bodies: &mut self.bodies,
                                motions: &mut self.motions,
                                deactivation: &mut self.deactivation,
                                broadphase: &mut self.broadphase,
                            },
                            &progress.ids,
                        )?;
                        self.collision_pairs.retire_bodies(&progress.ids);
                        progress.phase = DestructionPhase::Resources;
                    }
                    DestructionPhase::Resources => {
                        if progress.index == progress.ids.len() {
                            return Ok(());
                        }
                        self.release_body_resources(geometry, progress.ids[progress.index])?;
                        progress.phase = DestructionPhase::Motion;
                    }
                    DestructionPhase::Motion => {
                        let id = progress.ids[progress.index];
                        let body = self.bodies.get(id).ok_or("destroyed body disappeared")?;
                        let motion = body.motion_id;
                        let shared = *progress
                            .shared_motion
                            .get_or_insert(body.next_attached_body_id != id);
                        if motion != 0 && motion != 0x7fff_ffff {
                            if !shared {
                                let broadphase = &mut self.broadphase;
                                self.bodies.unlink_last_motion(
                                    id,
                                    &mut self.motions,
                                    &mut self.deactivation,
                                    &mut progress.motion_step,
                                    |bodies, motions, deactivation, motion| {
                                        events.motion_destroyed(
                                            crate::gameplay::body_activation::ActivationOwners {
                                                bodies,
                                                motions,
                                                deactivation,
                                                broadphase: &mut *broadphase,
                                            },
                                            motion,
                                        )
                                    },
                                )?;
                            } else {
                                self.bodies.unlink_shared_motion(
                                    id,
                                    &mut self.motions,
                                    &mut self.deactivation,
                                    &mut progress.motion_step,
                                )?;
                            }
                        }
                        progress.phase = DestructionPhase::Release;
                    }
                    DestructionPhase::Release => {
                        self.bodies.release_detached(progress.ids[progress.index])?;
                        progress.index += 1;
                        progress.motion_step = 0;
                        progress.shared_motion = None;
                        progress.phase = DestructionPhase::Resources;
                    }
                }
            }
        })();
        if result.is_err() {
            self.destruction = Some(progress);
        }
        result
    }

    /// 140ceab10 and 140cdffd0 release the property chain and mutable-shape registration.
    pub(crate) fn release_body_resources<G: BodyCreationGeometry>(
        &mut self,
        geometry: &mut G,
        id: u32,
    ) -> Result<(), String> {
        self.validate_body_no_joint(id)?;
        let shape = self.bodies.get(id).ok_or("retired body is missing")?.shape;
        let mutable = geometry.is_mutable(shape)?;
        if mutable {
            self.registry.validate_body_removal(shape, id, geometry)?;
        }
        self.body_events.release_body(id, |signal| {
            signal.destroy();
            Ok(())
        })?;
        if mutable {
            self.registry.remove_body(shape, id, geometry)?;
        }
        self.material_sources.remove(id);
        Ok(())
    }

    pub fn new(
        info: WorldInfo,
        identity: usize,
        materials: MaterialOwner<usize, usize>,
    ) -> Result<Self, String> {
        crate::gameplay::physics_world::thread_policy::enter();
        if info.user_body_buffer.is_some() || info.user_motion_buffer.is_some() {
            return Err("external physics buffers require their actual owner".into());
        }
        if info.motion_properties_library.is_some() {
            return Err("external motion-property libraries require their actual owner".into());
        }
        if info.quality_library.is_some()
            || info.broad_phase_config.is_some()
            || info.broad_phase_type != 1
        {
            return Err(
                "custom physics quality/broadphase resources require their actual owner".into(),
            );
        }
        let [x, y, z, _] = info.gravity;
        let squared = crate::float::add(
            crate::float::add(crate::float::multiply(y, y), crate::float::multiply(x, x)),
            crate::float::multiply(z, z),
        );
        let gravity = if squared <= 0. {
            0.
        } else {
            let estimate =
                crate::gameplay::convex_support::faces::reciprocal_sqrt_estimate(squared);
            let correction = crate::float::subtract(
                3.,
                crate::float::multiply(crate::float::multiply(estimate, squared), estimate),
            );
            crate::float::multiply(
                crate::float::multiply(crate::float::multiply(correction, estimate), 0.5),
                squared,
            )
        };
        let mut motion_properties =
            crate::gameplay::motion_properties::MotionPropertiesLibrary::default();
        // This newly constructed library has no observers yet.
        motion_properties.initialize(gravity, |_, _, _, _| {})?;
        let qualities = BodyQualityLibrary::new(BodyQualityConfig {
            enable_welding_for_default_objects: info.enable_welding_for_default_objects,
            enable_welding_for_critical_objects: info.enable_welding_for_critical_objects,
            enable_contact_caching: info.enable_contact_caching,
        });
        let lod_variants = crate::gameplay::body_lod::LodVariants::new(info.lod);
        let cells = if info.simulation_type == 1 {
            SpaceCells::dynamic(info.num_splitter_cells as usize)?
        } else {
            SpaceCells::Single
        };
        Ok(Self {
            bodies: BodyStorage::new(info.body_buffer_capacity as usize)?,
            motions: MotionStorage::new(info.motion_buffer_capacity as usize)?,
            deactivation: DeactivationWorld::for_motion_capacity(
                info.motion_buffer_capacity as usize,
            )?,
            broadphase: HybridBroadphase::with_body_capacity(info.body_buffer_capacity as usize),
            quantization: BroadphaseQuantization::new(info.broad_phase_aabb),
            registry: ShapeRegistry::new(identity),
            removal_scratch: Default::default(),
            static_addition: Default::default(),
            dynamic_addition: Default::default(),
            transform_progress: None,
            destruction: None,
            disabled_creation: None,
            disabled_creation_busy: false,
            body_mode_progress: None,
            policy_progress: None,
            activation_scratch: Default::default(),
            simulation: Default::default(),
            simulation_busy: false,
            qualities,
            lod_variants,
            cells,
            step: SweptBoundsStep::initial(),
            phase: 0,
            step_index: 0,
            properties: Vec::new(),
            materials,
            material_sources: Default::default(),
            collision_pairs: Default::default(),
            motion_properties,
            motion_timespaces: None,
            body_events: BodyProperties::default(),
            constraint_heads: Vec::new(),
            constraints: Vec::new(),
            constraint_next: Vec::new(),
            joint_owner: Default::default(),
            info,
        })
    }

    /// c8e5b0 on the same buffers later read by WorldPointQuery. Required
    /// creation/activation signals resolve through the caller's live component
    /// owner, including changes made by observers during this call.
    pub fn create_body<G: BodyCreationGeometry, E: PublicationEvents + BodyCreationCallbacks>(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        info: &BodyInfo,
        addition: BodyAddition,
        activation: BodyActivation,
        modifier: Option<&mut dyn BodyInfoModifier>,
    ) -> Result<u32, String> {
        if !self.publication_idle() {
            return Err("world retirement must finish before publication".into());
        }
        self.edit_bodies(geometry, events, |mut creation| {
            creation.create(info, addition, activation, modifier)
        })
    }

    /// c8f000 publishes active and deactivated queues in that order. The
    /// default hybrid broadphase's finalize virtual is 1400998b0 (a no-op).
    pub fn flush_additions<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
    ) -> Result<(), String> {
        if !self.publication_idle() {
            return Err("world retirement must finish before publication".into());
        }
        for activation in [BodyActivation::Activate, BodyActivation::KeepDeactivated] {
            let ids = self.bodies.queued_additions(activation).to_vec();
            if !ids.is_empty() {
                self.add_bodies(geometry, events, &ids, BodyAddition::Immediate, activation)?;
            }
        }
        self.bodies.reset_queued_additions();
        Ok(())
    }

    /// c8e930 admission is separate from creation during component startup.
    pub fn add_bodies<G: BodyCreationGeometry, E: PublicationEvents + BodyCreationCallbacks>(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        ids: &[u32],
        addition: BodyAddition,
        activation: BodyActivation,
    ) -> Result<(), String> {
        if !self.publication_idle() {
            return Err("world retirement must finish before publication".into());
        }
        self.edit_bodies(geometry, events, |creation| {
            creation
                .world
                .add(ids, addition, activation, creation.callbacks)
        })
    }

    pub fn set_material<G: BodyCreationGeometry, E: PublicationEvents + BodyCreationCallbacks>(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        id: u32,
        material: u16,
        mode: i32,
    ) -> Result<bool, String> {
        if !self.publication_idle() {
            return Err("world retirement must finish before publication".into());
        }
        self.edit_bodies(geometry, events, |creation| {
            creation
                .world
                .set_material(id, material, mode, creation.callbacks)
        })
    }

    pub(crate) fn activate_body<
        G: BodyCreationGeometry,
        E: PublicationEvents + BodyCreationCallbacks,
    >(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        id: u32,
    ) -> Result<bool, String> {
        let mut scratch = std::mem::take(&mut self.activation_scratch);
        let result = if !self.publication_idle() {
            Err("world publication must finish before body activation".into())
        } else {
            self.edit_bodies(geometry, events, |creation| {
                creation
                    .world
                    .activate_body_resumable(id, &mut scratch, creation.callbacks)
            })
        };
        self.activation_scratch = scratch;
        result
    }

    fn edit_bodies<G: BodyCreationGeometry, E: PublicationEvents + BodyCreationCallbacks, R>(
        &mut self,
        geometry: &mut G,
        events: &mut E,
        edit: impl FnOnce(BodyCreation<'_, '_, '_, G, E>) -> Result<R, String>,
    ) -> Result<R, String> {
        let links = || ConstraintLinks {
            heads: &self.constraint_heads,
            constraints: &self.constraints,
            next: &self.constraint_next,
        };
        let tolerance = [self.info.collision_tolerance; 4];
        let mut callbacks = PublicationContext {
            geometry,
            events,
            cache: BodyCacheSettings {
                bounds_tolerance: tolerance,
                cache_margin: self.info.aabb_margin,
                lod: Some(self.info.lod),
                step: &self.step,
                packing: &self.quantization.packed,
            },
            qualities: &self.qualities,
            constraints: links(),
            enable_deactivation: self.info.enable_deactivation,
            phase: self.phase,
            step_index: self.step_index,
            timespaces: self.motion_timespaces.as_ref(),
        };
        let mut world = BodyPublication {
            bodies: &mut self.bodies,
            motions: &mut self.motions,
            deactivation: &mut self.deactivation,
            broadphase: &mut self.broadphase,
            packing: &self.quantization.packed,
            qualities: &self.qualities,
            constraints: links(),
            tolerance,
            step: &self.step,
            enable_deactivation: self.info.enable_deactivation,
            phase: self.phase,
            step_index: self.step_index,
        };
        edit(BodyCreation {
            world: &mut world,
            callbacks: &mut callbacks,
            registry: &mut self.registry,
            lod: &self.info.lod,
            cells: &self.cells,
            properties: &mut self.properties,
        })
    }

    /// Execute an immediate query against the canonical published bodies/trees.
    pub fn point_query<'a>(
        &self,
        executor: &mut WorldPointQuery,
        request: &WorldPointRequest,
        resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
        contacts: &mut Vec<ShapePointContact>,
    ) -> Result<(), String> {
        executor.all_hits(
            &self.bodies,
            &self.broadphase.query_trees(),
            PointQuantization {
                offset: self.quantization.offset[..3].try_into().unwrap(),
                scale: self.quantization.inverse_scale[..3].try_into().unwrap(),
            },
            request.point,
            request.hit,
            request.filter,
            resolve,
            contacts,
        )
    }

    pub fn point_query_geometry<'a>(
        &self,
        executor: &mut WorldPointQuery,
        request: &WorldPointRequest,
        resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
        contacts: &mut Vec<crate::gameplay::shape_convex_query::ConvexContact>,
    ) -> Result<(), String> {
        contacts.clear();
        executor.hits_with_geometry(
            &self.bodies,
            &self.broadphase.query_trees(),
            PointQuantization {
                offset: self.quantization.offset[..3].try_into().unwrap(),
                scale: self.quantization.inverse_scale[..3].try_into().unwrap(),
            },
            request.point,
            request.hit,
            request.filter,
            resolve,
            &mut |contact, geometry| {
                contacts.push(crate::gameplay::shape_convex_query::ConvexContact {
                    query: request.hit,
                    target: contact.target,
                    position: geometry.point,
                    normal: geometry.normal,
                    distance: geometry.distance[0],
                    fraction: 0.,
                    flags: 4,
                })
            },
        )
    }

    /// 1287c70/128ed70 query the canonical published bodies and retained shapes.
    pub fn ray_query<'a>(
        &self,
        executor: &mut WorldRayQuery,
        request: &WorldRayRequest,
        query_flags: u32,
        resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
        contacts: &mut Vec<ShapeRayContact>,
    ) -> Result<(), String> {
        executor.all_hits_with_flags(
            &self.bodies,
            &self.broadphase.query_trees(),
            RayQuantization {
                offset: self.quantization.offset[..3].try_into().unwrap(),
                scale: self.quantization.scale[..3].try_into().unwrap(),
            },
            request,
            query_flags,
            resolve,
            contacts,
        )
    }

    pub fn ray_closest_hit<'a>(
        &self,
        executor: &mut WorldRayQuery,
        request: &WorldRayRequest,
        resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
    ) -> Result<Option<ShapeRayContact>, String> {
        executor.closest_hit(
            &self.bodies,
            &self.broadphase.query_trees(),
            RayQuantization {
                offset: self.quantization.offset[..3].try_into().unwrap(),
                scale: self.quantization.scale[..3].try_into().unwrap(),
            },
            request,
            resolve,
        )
    }

    /// 0966e0's any-hit collector over this canonical world's published trees.
    pub fn ray_any_hit<'a>(
        &self,
        executor: &mut WorldRayQuery,
        request: &WorldRayRequest,
        query_flags: u32,
        resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
    ) -> Result<Option<ShapeRayContact>, String> {
        executor.any_hit(
            &self.bodies,
            &self.broadphase.query_trees(),
            RayQuantization {
                offset: self.quantization.offset[..3].try_into().unwrap(),
                scale: self.quantization.scale[..3].try_into().unwrap(),
            },
            request,
            query_flags,
            resolve,
        )
    }

    pub fn convex_query<'a>(
        &self,
        executor: &mut crate::gameplay::world_convex_query::WorldConvexQuery,
        request: &crate::gameplay::world_convex_query::WorldConvexRequest<'_>,
        resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
        hits: &mut Vec<crate::gameplay::shape_convex_query::ConvexContact>,
        start_hits: &mut Vec<crate::gameplay::shape_convex_query::ConvexContact>,
    ) -> Result<(), String> {
        executor.all_hits(
            &self.bodies,
            &self.broadphase.query_trees(),
            RayQuantization {
                offset: self.quantization.offset[..3].try_into().unwrap(),
                scale: self.quantization.scale[..3].try_into().unwrap(),
            },
            request,
            resolve,
            hits,
            start_hits,
        )
    }

    pub fn convex_query_each<'a>(
        &self,
        executor: &mut crate::gameplay::world_convex_query::WorldConvexQuery,
        request: &crate::gameplay::world_convex_query::WorldConvexRequest<'_>,
        resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
        submit: &mut dyn FnMut(crate::gameplay::shape_convex_query::ConvexContact, bool),
    ) -> Result<(), String> {
        executor.for_each_hit(
            &self.bodies,
            &self.broadphase.query_trees(),
            RayQuantization {
                offset: self.quantization.offset[..3].try_into().unwrap(),
                scale: self.quantization.scale[..3].try_into().unwrap(),
            },
            request,
            resolve,
            submit,
        )
    }

    /// Resolve a broadphase-admitted body pair against its retained geometry.
    /// Keep the generation in `target_id`; a recycled body slot is not a hit.
    pub fn convex_body_closest<'a>(
        &self,
        executor: &mut crate::gameplay::shape_convex_query::ShapeConvexQuery,
        request: &crate::gameplay::shape_convex_query::ConvexClosestQuery<'_>,
        target_id: u32,
        mut resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
        contacts: &mut Vec<crate::gameplay::shape_convex_query::ConvexContact>,
    ) -> Result<(), String> {
        crate::gameplay::physics_world::thread_policy::enter();
        let body = self
            .bodies
            .get(target_id)
            .ok_or("closest target body generation absent")?;
        let resource = resolve(body.shape)?;
        executor.closest_hits(
            crate::gameplay::shape_convex_query::ConvexQueryTarget {
                shapes: resource.shapes,
                transform: body.transform,
                hit: crate::gameplay::collision_hit::ShapeHitInfo {
                    body_id: Some(body.id),
                    material_id: body.material_id,
                    shape_key: u32::MAX,
                    filter_info: body.filter_info,
                    user_data: body.user_data,
                },
                materials: resource.materials,
            },
            request,
            &mut |contact| contacts.push(contact),
        )
    }

    /// Resolve queued requests against these actual published bodies/trees.
    /// The resource callback resolves shape handles, never supplies contacts.
    pub fn resolve_point_queries<'a>(
        &self,
        executor: &mut WorldPointQuery,
        queries: &mut CollisionQueries<WorldPointRequest, ShapePointContact>,
        resolve: impl FnMut(usize) -> Result<WorldQueryShape<'a>, String>,
    ) -> Result<(), String> {
        executor.resolve_pending(
            queries,
            &self.bodies,
            &self.broadphase.query_trees(),
            PointQuantization {
                offset: self.quantization.offset[..3].try_into().unwrap(),
                scale: self.quantization.inverse_scale[..3].try_into().unwrap(),
            },
            resolve,
        )
    }

    pub fn detach_shape_observers(
        &mut self,
        geometry: &mut impl BodyCreationGeometry,
    ) -> Result<usize, String> {
        self.registry.detach_all(geometry)
    }
}
