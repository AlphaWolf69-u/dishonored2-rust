//! arkCpntAudio deferred startup and retained default sound objects.
use super::spatial::{Position, Propagated, Scene};
use crate::gameplay::sound::{
    acoustic_world::AcousticWorld,
    admission::{Admission, Query as AdmissionQuery},
    component::StartupAction,
    paths::{self, ListenerState},
    positions, propagation, Emitter, Request,
};
use bevy::prelude::*;
use hashbrown::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Object {
    source: Option<Vec3>,
    zone: Option<usize>,
    listener: ListenerState,
    audible_mask: u32,
    error: Option<String>,
    volume_revision: u64,
}

pub(super) struct Evaluation {
    pub origin: Admission,
    pub inaudible: bool,
    pub propagated: Option<Propagated>,
}

#[derive(Resource)]
pub(in crate::app) struct LevelAudio {
    pub(super) world: Arc<Mutex<AcousticWorld>>,
    objects: HashMap<Emitter, Object>,
    listener_position: Option<Vec3>,
    listener_zone: Option<usize>,
    auxiliary_buses: crate::gameplay::sound::auxiliary::Buses,
}
impl LevelAudio {
    pub(in crate::app) fn acoustic_world(&self) -> Arc<Mutex<AcousticWorld>> {
        self.world.clone()
    }
    pub(in crate::app) fn load(
        catalog: &crate::archive::Catalog,
        entities: &str,
    ) -> Result<Self, String> {
        let path = format!("{}.soundpropa", entities.trim_end_matches(".entities"));
        let graph = crate::assets::sound_propagation::Propagation::load(catalog, &path)?
            .ok_or_else(|| format!("missing acoustic resource {path}"))?;
        let auxiliary_buses =
            crate::gameplay::sound::auxiliary::Buses::load(&graph, catalog, |path| {
                catalog
                    .read(path)
                    .map(|bytes| bytes.map(crate::entities::owned_declaration_text))
                    .map_err(|error| error.to_string())
            })?;
        let constants = crate::assets::physics_material::MaterialConstants::acquire(catalog)?;
        Ok(Self {
            world: Arc::new(Mutex::new(AcousticWorld::with_material_constants(
                graph, constants,
            )?)),
            objects: HashMap::new(),
            listener_position: None,
            listener_zone: None,
            auxiliary_buses,
        })
    }
    pub(super) fn release_object(&mut self, emitter: Emitter) {
        self.objects.remove(&emitter);
    }
    pub(super) fn emitters(&self) -> impl Iterator<Item = Emitter> + '_ {
        self.objects.keys().copied()
    }

    /// Shared c2b60/c3a00 publication for retained component and FX objects.
    /// The caller supplies the object's actual range and settings; this owner
    /// retains the single acoustic world, zone cache and listener path state.
    pub(super) fn evaluate(
        &mut self,
        emitter: Emitter,
        position: Vec3,
        front: Vec3,
        range: f32,
        propagation: bool,
        settings: crate::gameplay::sound::component::Settings,
        allocated: bool,
        unranged: bool,
        scene: &Scene,
        detail: i32,
    ) -> Result<Evaluation, String> {
        let mut world = self.world.lock().unwrap_or_else(|error| error.into_inner());
        let listener = scene
            .listener()
            .ok_or("sound object has no active listener")?;
        if self.listener_position != Some(listener.position) {
            self.listener_zone = world.zone_at(listener.position.to_array())?;
            self.listener_position = Some(listener.position);
        }
        let object = self.objects.entry(emitter).or_default();
        let volume_revision = world.volume_revision();
        if object.source != Some(position) {
            object.zone = world.zone_at(position.to_array())?;
            object.source = Some(position);
        }
        let query = AdmissionQuery {
            source: position,
            listener: listener.position,
            range: range,
            vertical_scale: 1.0,
            propagation: propagation,
            source_zone: object.zone,
            listener_zone: self.listener_zone,
        };
        let origin = if unranged {
            Admission::Admitted
        } else {
            propagation::admission(&world.graph, &query, 1.0)?
        };
        // Retained allocated objects update their listener mask even while
        // their startup list is stopped, so reentry can restart that list.
        if allocated || origin != Admission::Inaudible {
            let path_query = paths::Query {
                source: position,
                listener: listener.position,
                source_zone: object.zone,
                listener_zone: self.listener_zone,
                range: query.range,
                propagation: propagation,
                reflection_normal: scene.reflection_normal(),
                source_occlusion_scale: settings.source_occlusion_scale(),
            };
            if unranged {
                object.listener.update_unranged(
                    &world.graph,
                    &path_query,
                    1,
                    &mut object.audible_mask,
                )?;
            } else {
                object.listener.update(
                    &world.graph,
                    &path_query,
                    query.range,
                    object.volume_revision != volume_revision,
                    1,
                    &mut object.audible_mask,
                )?;
            }
            object.volume_revision = volume_revision;
        }
        // Resolve host inputs before consuming the component's pending
        // start; an unsupported path must not lose its startup request.
        let propagated = if object.audible_mask != 0 {
            let results = &object.listener.results;
            let closest = results.closest.and_then(|index| results.paths.get(index));
            let positions = positions::for_mixing(&[results], closest, query.range, front)?
                .into_iter()
                .map(|position| Position {
                    position: position.position,
                    front: Some(position.front),
                })
                .collect();
            let levels = object
                .listener
                .levels(scene.minimum(), settings.level_scale())
                .into();
            let auxiliary = crate::gameplay::sound::auxiliary::project(
                &world.graph,
                closest,
                settings.auxiliary_sends && scene.collects_environment(),
                detail,
                |name| self.auxiliary_buses.resolve(name),
            )?;
            Some(Propagated {
                positions,
                levels,
                auxiliary,
            })
        } else {
            None
        };
        Ok(Evaluation {
            origin,
            inaudible: object.audible_mask == 0,
            propagated,
        })
    }
}

pub(super) fn update(
    level: Option<ResMut<LevelAudio>>,
    physics: Option<ResMut<super::super::physics_scene::PhysicsScene>>,
    bound: Option<Res<super::super::model_motion::BoundModels>>,
    mut scene: ResMut<Scene>,
    clock: Option<Res<crate::gameplay::game_clock_runtime::ClockRuntime>>,
    live: Option<Res<crate::gameplay::entity_lifetime::LiveEntities>>,
    paused: Option<Res<crate::gameplay::game_clock_runtime::GamePaused>>,
    joints: Option<Res<super::super::joint_frames::JointFrames>>,
    mut completions: ResMut<super::SoundCompletions>,
    engine: Res<super::bevy_backend::Engine>,
    playing: Query<&super::AudioTarget>,
    mut events: MessageWriter<super::SoundEvent>,
) {
    let (Some(mut level), Some(mut physics), Some(listener), Some(bound), Some(clock), Some(live)) =
        (level, physics, scene.listener(), bound, clock, live)
    else {
        return;
    };
    let Ok(clock) = clock.clock() else { return };
    let detail = crate::platform::console::shared()
        .read()
        .cvars
        .int("s_environmentalDetailLevel");
    let Some(detail) = detail else {
        error!("Environmental audio detail cvar is absent");
        return;
    };
    let level = &mut *level;
    if level.listener_position != Some(listener.position) {
        match level
            .world
            .clone()
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .zone_at(listener.position.to_array())
        {
            Ok(zone) => {
                level.listener_zone = zone;
                level.listener_position = Some(listener.position);
            }
            Err(error) => {
                error!("Audio listener zone query failed: {error}");
                return;
            }
        }
    }
    let result =
        physics.visit_audio_instances(&live, clock, |handle, binding, audio, frame, rate| {
            //709f70 joint objects use this SAME propagation/settings owner, not
            //the default entity object or a second acoustic world.
            for joint in audio.joints.iter().filter(|joint| joint.allocated) {
                let emitter = Emitter::ComponentJoint {
                    handle: handle.packed(),
                    generation: audio.owner.generation,
                    joint: joint.joint,
                };
                let frame = joints
                    .as_ref()
                    .ok_or("Audio joint pose owner absent")?
                    .bound_audio_frame(joint.placement, joint.joint, frame)?
                    .ok_or("Audio joint actual sampled frame absent")?;
                let position = Vec3::from_array(frame.position);
                let front = Vec3::from_array(frame.basis[0]);
                scene.set_rate(emitter, binding.settings.rate(rate), rate == 0.0);
                let range = completions
                    .component_range(emitter)
                    .into_iter()
                    .chain(
                        audio
                            .posts
                            .iter()
                            .filter(|post| post.joint == joint.joint)
                            .map(|post| post.event.max_distance),
                    )
                    .reduce(f32::max);
                let Some(range) = range else {
                    scene.publish_frame(
                        emitter,
                        Position {
                            position,
                            front: Some(front),
                        },
                    );
                    continue;
                };
                let evaluation = level.evaluate(
                    emitter,
                    position,
                    front,
                    range,
                    binding.propagation,
                    binding.settings,
                    true,
                    false,
                    &scene,
                    detail,
                )?;
                let propagated = evaluation.propagated.unwrap_or(Propagated {
                    positions: Vec::new(),
                    levels: Default::default(),
                    auxiliary: Vec::new(),
                });
                scene.publish(
                    emitter,
                    Position {
                        position,
                        front: Some(front),
                    },
                    propagated,
                    binding.settings.rate(rate),
                    rate == 0.0,
                );
            }
            if !audio.startup.deferred && !audio.allocated {
                // A real joint slot does not allocate the default slot. Its A9
                //posts still transfer immediately after the joint publication.
                return super::animation::drain_published_posts(
                    handle,
                    audio,
                    joints.as_deref(),
                    &mut scene,
                    &mut events,
                    &mut completions,
                );
            }
            let emitter = Emitter::Component {
                handle: handle.packed(),
                generation: audio.owner.generation,
            };
            scene.set_rate(emitter, binding.settings.rate(rate), rate == 0.0);
            let dynamic = audio.runtime_definition.is_some();
            let frame = if dynamic { frame } else { binding.frame };
            let mut position = Vec3::from_array(frame.position);
            let mut front = Vec3::from_array(frame.basis[0]);
            if let Some(delta) = (!dynamic)
                .then(|| bound.entity_delta(&binding.entity_id))
                .flatten()
            {
                let rotate = |value: Vec3| {
                    Vec3::from_array(std::array::from_fn(|row| {
                        delta[row][0] * value.x + delta[row][1] * value.y + delta[row][2] * value.z
                    }))
                };
                position = rotate(position) + Vec3::new(delta[0][3], delta[1][3], delta[2][3]);
                front = rotate(front);
            }
            let result = (|| -> Result<(), String> {
                let callback_range = completions
                    .component_range(emitter)
                    .into_iter()
                    .chain(
                        audio
                            .posts
                            .iter()
                            .filter(|post| post.joint < 0)
                            .map(|post| post.event.max_distance),
                    )
                    .reduce(f32::max);
                let range = callback_range.map_or(audio.startup.max_distance, |range| {
                    range.max(audio.startup.max_distance)
                });
                let evaluation = level.evaluate(
                    emitter,
                    position,
                    front,
                    range,
                    binding.propagation,
                    binding.settings,
                    audio.allocated,
                    false,
                    &scene,
                    detail,
                )?;
                // A zero owner clock freezes the component update (8abb10).
                if rate != 0.0 && !paused.as_ref().is_some_and(|paused| paused.0) {
                    match audio.startup.update(
                        audio.allocated,
                        evaluation.inaudible,
                        evaluation.origin == Admission::Inaudible,
                    ) {
                        StartupAction::Stop => {
                            // 1400c5d80 stops every playing ID, zero milliseconds,
                            // while preserving the allocated default object slot.
                            for target in &playing {
                                if target.emitter == emitter {
                                    engine.stop_event(target.event, emitter);
                                }
                            }
                        }
                        StartupAction::Post => {
                            audio.allocated = true; // 140708340 precedes PostEvent.
                            for event in binding.events.iter().flatten() {
                                events.write(super::SoundEvent(Request::Post {
                                    event: event.id,
                                    emitter,
                                }));
                            }
                            audio.startup.posted(audio.allocated);
                        }
                        StartupAction::None => {}
                    }
                }
                if audio.allocated {
                    // An empty listener mask admits no rays: the object stays
                    // published and its voices keep playing at zero connection
                    // volume (1410fcf50), as the FX objects' publication does.
                    let propagated = evaluation.propagated.unwrap_or(Propagated {
                        positions: Vec::new(),
                        levels: Default::default(),
                        auxiliary: Vec::new(),
                    });
                    scene.publish(
                        emitter,
                        Position {
                            position,
                            front: Some(front),
                        },
                        propagated,
                        binding.settings.rate(rate),
                        rate == 0.0,
                    );
                }
                Ok(())
            })();
            let object = level.objects.entry(emitter).or_default();
            match result {
                Ok(()) => {
                    object.error = None;
                    super::animation::drain_published_posts(
                        handle,
                        audio,
                        joints.as_deref(),
                        &mut scene,
                        &mut events,
                        &mut completions,
                    )?;
                }
                Err(error) => {
                    if object.error.as_ref() != Some(&error) {
                        error!(
                            "Audio component {} {}: {error}",
                            binding.entity_id, binding.slot
                        );
                        object.error = Some(error);
                    }
                }
            }
            Ok(())
        });
    if let Err(error) = result {
        error!("Level audio component lookup failed: {error}");
    }
}
