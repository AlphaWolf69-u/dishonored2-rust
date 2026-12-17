//! 1404af7d0/1404b0620/1404b0640: authored ignition on live components.
use bevy::prelude::World;

use super::{super::usable_effects::EffectRequests, *};
use crate::gameplay::{
    component_state::ComponentInstance,
    damage::{DamageType, Parameters},
    entity_events::{EntityEvents, Event, Listener, Payload},
    entity_lifetime::{EntityId, LiveEntities, Stage},
};

pub(super) struct Component {
    pub owner: ComponentOwner,
    definition: Arc<Definition>,
    pending: Option<Option<EntityId>>,
    burning: bool,
    /// Authored burning scenes stay cold until the first accepted ignition.
    /// Their Arc leases are released with this component when the entity retires.
    burning_scenes: Vec<Arc<crate::assets::midnight_scene::PlayerScene>>,
    burning_remaining: Option<f32>,
    burning_elapsed_ms: i32,
    burning_sound_cursor: usize,
    burning_sounds: Vec<(i32, Arc<crate::assets::wwise::SoundEventDeclaration>)>,
}

struct Definition {
    death: Option<Arc<crate::assets::damage::Declaration>>,
    effect: Option<Arc<str>>,
    burning_midnights: Arc<[Arc<str>]>,
}

impl ComponentInstance for Component {
    fn owner(&self) -> &ComponentOwner {
        &self.owner
    }
    fn owner_mut(&mut self) -> &mut ComponentOwner {
        &mut self.owner
    }
}

impl PhysicsScene {
    pub(super) fn admit_flammables(
        &mut self,
        catalog: &archive::Catalog,
        document: &entities::Document,
        live: &LiveEntities,
        registry: &mut ComponentRegistry,
    ) -> Result<(), String> {
        use entities::components::{entry_class, entry_fields, scheduling};
        let declarations: HashMap<_, _> = document
            .definitions
            .iter()
            .filter(|entry| entry.kind == "component")
            .map(|entry| (entry.id.as_str(), entry))
            .collect();
        let mut fields = HashMap::new();
        let mut definitions = HashMap::new();
        let mut read =
            |name: &str| crate::assets::declaration_texts::read_common_or_catalog(catalog, name);
        for entity in document
            .definitions
            .iter()
            .filter(|entry| entry.kind == "entity")
        {
            let Some(&index) = live
                .find(&entity.id)
                .and_then(|id| self.entity_registry.shared_indices.get(&id))
            else {
                continue;
            };
            let Some(entries) = entities::scope(entities::field(&entity.fields, "edit"))
                .and_then(|edit| entities::scope(entities::field(edit, "m_componentDecls")))
            else {
                continue;
            };
            for (_, value) in entries
                .iter()
                .filter(|(key, _)| key.starts_with("item_add["))
            {
                let Some(entry) = entities::scope(Some(value)) else {
                    continue;
                };
                if entry_class(entry, &declarations)?.as_deref() != Some("cpntflammable") {
                    continue;
                }
                let Some(configuration) = entry_fields(
                    entry,
                    "cpntflammable",
                    &declarations,
                    &mut fields,
                    &mut read,
                )?
                else {
                    continue;
                };
                let reference = |key| {
                    entities::scene_motion::atom(&configuration, key)
                        .filter(|value| !value.is_empty() && !value.eq_ignore_ascii_case("NULL"))
                };
                let death = reference("m_deathDamage");
                let effect = reference("m_burningFX");
                let burning_midnights: Vec<Arc<str>> =
                    entities::scope(entities::field(&configuration, "m_burningMidnights"))
                        .into_iter()
                        .flat_map(|fields| fields.iter())
                        .filter_map(|(key, value)| {
                            key.strip_prefix("item[")
                                .and_then(|index| index.strip_suffix(']'))
                                .and_then(|_| match value {
                                    entities::Value::Atom(path)
                                        if !path.trim_matches('"').is_empty() =>
                                    {
                                        Some(Arc::<str>::from(path.trim_matches('"')))
                                    }
                                    _ => None,
                                })
                        })
                        .collect();
                let definition = match definitions.entry((
                    death.map(str::to_owned),
                    effect.map(str::to_owned),
                    burning_midnights
                        .iter()
                        .map(|path| path.to_string())
                        .collect::<Vec<_>>(),
                )) {
                    hashbrown::hash_map::Entry::Occupied(entry) => Arc::clone(entry.get()),
                    hashbrown::hash_map::Entry::Vacant(entry) => Arc::clone(
                        entry.insert(Arc::new(Definition {
                            death: death
                                .map(|name| {
                                    crate::assets::damage::Declaration::acquire(catalog, name)
                                })
                                .transpose()?,
                            effect: effect.map(Arc::from),
                            burning_midnights: burning_midnights.clone().into(),
                        })),
                    ),
                };
                let declaration = self.entity_registry.types.declaration(
                    self.entity_registry.factories[63],
                    0,
                    scheduling(&configuration, DeclarationScheduling::from_base_flags(0))?,
                )?;
                let handle = ComponentFactory {
                    declaration: &declaration,
                    pool: &mut self.persistent_world.flammables,
                    registry,
                    grow_one_at_a_time: false,
                }
                .create(
                    &mut self.entity_registry.entities[index].components,
                    declaration.scheduling.starts_on_spawn(),
                    |_, _, _| {
                        Ok(Component {
                            owner: Default::default(),
                            definition,
                            pending: None,
                            burning: false,
                            burning_scenes: Vec::new(),
                            burning_remaining: None,
                            burning_elapsed_ms: 0,
                            burning_sound_cursor: 0,
                            burning_sounds: Vec::new(),
                        })
                    },
                    |_, _, _| Ok(()),
                )?
                .ok_or("Flammable component creation disabled")?;
                self.entity_registry
                    .declarations
                    .insert(handle.packed(), declaration);
            }
        }
        Ok(())
    }

    pub(super) fn initialize_flammable(
        &mut self,
        handle: ComponentHandle,
        events: &mut EntityEvents,
    ) -> Result<(), String> {
        let component = self
            .persistent_world
            .flammables
            .get_mut(handle.slot)
            .ok_or("Flammable Initialize payload absent")?;
        component.owner.mark_initialized();
        let id = self.entity_registry.entities
            [component.owner.entity.ok_or("Flammable entity absent")?]
        .shared;
        for handler in [0xa2, 0x1a6] {
            events.register(
                handler,
                Some(id),
                Listener::Component {
                    owner: self.owner_id,
                    handle,
                    generation: component.owner.generation,
                    handler,
                },
            );
        }
        Ok(())
    }

    pub(super) fn deinitialize_flammable(
        &mut self,
        handle: ComponentHandle,
        events: &mut EntityEvents,
    ) -> Result<(), String> {
        let component = self
            .persistent_world
            .flammables
            .get(handle.slot)
            .ok_or("Flammable Deinitialize payload absent")?;
        let id = self.entity_registry.entities
            [component.owner.entity.ok_or("Flammable entity absent")?]
        .shared;
        for handler in [0xa2, 0x1a6] {
            events.unregister(
                handler,
                Some(id),
                Listener::Component {
                    owner: self.owner_id,
                    handle,
                    generation: component.owner.generation,
                    handler,
                },
            );
        }
        self.persistent_world
            .ignitions
            .retain(|queued| *queued != handle);
        Ok(())
    }

    pub(super) fn flammable_message(
        &mut self,
        listener: Listener,
        event: &Event,
    ) -> Result<(), String> {
        let Listener::Component {
            owner,
            handle,
            generation,
            handler,
        } = listener
        else {
            return Err("Flammable listener differs".into());
        };
        let component = self
            .persistent_world
            .flammables
            .get_mut(handle.slot)
            .ok_or("Flammable event component absent")?;
        let id = self.entity_registry.entities[component
            .owner
            .entity
            .ok_or("Flammable event entity absent")?]
        .shared;
        if owner != self.owner_id
            || generation != component.owner.generation
            || event.target != Some(id)
            || handler != event.id
        {
            return Err("Flammable event generation differs".into());
        }
        let params = match (handler, &event.payload) {
            (0xa2, Payload::Damage { params, result }) if result.accepted => params,
            (0xa2, Payload::Damage { .. }) => return Ok(()),
            (0x1a6, Payload::DamageParameters(params)) => params,
            _ => return Err("Flammable event has no damage payload".into()),
        };
        if component.owner.flags & 0xc == 8
            && !component.burning
            && params.damage_type.intersects(DamageType::IMMOLATE)
        {
            if component
                .pending
                .replace(params.attacker.or(params.inflictor))
                .is_none()
            {
                self.persistent_world.ignitions.push_back(handle);
            }
        }
        Ok(())
    }

    fn apply_ignitions(
        &mut self,
        world: &mut World,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
    ) -> Result<(), String> {
        for _ in 0..self.persistent_world.ignitions.len() {
            let handle = *self
                .persistent_world
                .ignitions
                .front()
                .ok_or("Flammable ignition queue changed")?;
            let component = self
                .persistent_world
                .flammables
                .get(handle.slot)
                .ok_or("Flammable update payload absent")?;
            let entity = &self.entity_registry.entities[component
                .owner
                .entity
                .ok_or("Flammable update entity absent")?];
            let id = entity.shared;
            let frame = entity.frame.pose;
            let attacker = component
                .pending
                .flatten()
                .filter(|id| live.get(*id).is_some());
            let definition = Arc::clone(&component.definition);
            if component.owner.flags & 0xc != 8
                || live.stage(id) != Some(Stage::Spawned)
                || self.water_at(frame.position)?
            {
                self.persistent_world
                    .flammables
                    .get_mut(handle.slot)
                    .unwrap()
                    .pending = None;
                self.persistent_world.ignitions.pop_front();
                continue;
            }
            if !definition.burning_midnights.is_empty() {
                let acquired = world
                    .get_resource::<crate::app::SceneData>()
                    .and_then(|scene| scene.catalog.clone())
                    .map(|catalog| {
                        definition
                            .burning_midnights
                            .iter()
                            .filter_map(|path| {
                                crate::assets::midnight_scene::acquire_player(&catalog, path, None)
                                    .ok()
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let remaining = acquired
                    .iter()
                    .flat_map(|scene| scene.scenes.iter())
                    .map(|scene| scene.length_ms.max(0) as f32 / 1000.0)
                    .fold(0.0, f32::max);
                let sounds = if let Some(catalog) = world
                    .get_resource::<crate::app::SceneData>()
                    .and_then(|scene| scene.catalog.clone())
                {
                    acquired
                        .iter()
                        .flat_map(|midnight| midnight.scenes.iter())
                        .flat_map(|authored_scene| authored_scene.groups.iter())
                        .flat_map(|group| group.sounds.iter())
                        .filter_map(|key| {
                            crate::assets::wwise::event_resources::acquire_with(
                                &catalog,
                                &key.event,
                                |path| {
                                    crate::assets::declaration_texts::read_common_or_catalog(
                                        &catalog, path,
                                    )
                                },
                            )
                            .ok()
                            .map(|event| (key.time_ms, event))
                        })
                        .collect::<Vec<_>>()
                } else {
                    Vec::new()
                };
                let mut sounds = sounds;
                sounds.sort_by_key(|(time_ms, _)| *time_ms);
                self.persistent_world
                    .flammables
                    .get_mut(handle.slot)
                    .ok_or("Flammable ignition payload disappeared")?
                    .burning_scenes = acquired;
                let component = self
                    .persistent_world
                    .flammables
                    .get_mut(handle.slot)
                    .ok_or("Flammable ignition payload disappeared")?;
                component.burning_remaining = (remaining > 0.0).then_some(remaining);
                component.burning_elapsed_ms = 0;
                component.burning_sound_cursor = 0;
                component.burning_sounds = sounds;
            }
            // 4b01f0 removes the non-NPC's Breakable before it accepts the
            // pending ignition. Its ordinary bullet debris must not be
            // released by the subsequent authored death damage.
            if !self.entity_is_a(live, id, b"arkNPC")? {
                if let Some(breakable) = self.breakable_component(live, id)? {
                    let generation = self.owner(breakable)?.generation;
                    let mut drain = self
                        .component_lifecycle
                        .gameplay_component_drain
                        .take()
                        .unwrap_or_default();
                    let result = super::lifetime::request_component_release(
                        world, self, live, events, breakable, generation, &mut drain,
                    );
                    self.component_lifecycle.gameplay_component_drain = Some(drain);
                    result?;
                    self.persistent_world.ignitions.rotate_left(1);
                    continue;
                }
            }
            // 1404afda0 uses the placed entity frame for the one-shot FX and
            // the authored death declaration for a susceptible Health owner.
            if let (Some(declaration), Some(health)) =
                (&definition.death, self.health_component(live, id)?)
            {
                if !self
                    .health_payload(health)?
                    .receiver
                    .ignored
                    .intersects(DamageType::IMMOLATE)
                {
                    let mut params = Parameters::from_declaration(declaration);
                    params.attacker = attacker;
                    params.hit_location = Some(bevy_math::Vec3::from_array(frame.position));
                    self.damage_entity(live, events, id, &params)?;
                }
            }
            if let Some(path) = &definition.effect {
                world.resource_mut::<EffectRequests>().start_world_once(
                    Arc::from(format!("flammable:{id:?}")),
                    path,
                    frame,
                );
            }
            let component = self
                .persistent_world
                .flammables
                .get_mut(handle.slot)
                .unwrap();
            component.burning = true;
            component.pending = None;
            self.persistent_world.ignitions.pop_front();
        }
        Ok(())
    }
}

fn advance_burning_scenes(
    world: &mut World,
    scene: &mut PhysicsScene,
    live: &LiveEntities,
    delta: f32,
) -> Result<(), String> {
    if delta <= 0.0 {
        return Ok(());
    }
    let shared_ids: Vec<_> = scene
        .entity_registry
        .entities
        .iter()
        .map(|entity| entity.shared)
        .collect();
    let mut sound_posts = Vec::new();
    for component in scene.persistent_world.flammables.iter_mut() {
        let Some(remaining) = component.burning_remaining.as_mut() else {
            continue;
        };
        let previous_ms = component.burning_elapsed_ms;
        component.burning_elapsed_ms = component
            .burning_elapsed_ms
            .saturating_add((delta * 1000.0).max(0.0) as i32);
        while component.burning_sound_cursor < component.burning_sounds.len()
            && component.burning_sounds[component.burning_sound_cursor].0
                <= component.burning_elapsed_ms
        {
            let (time_ms, event) = &component.burning_sounds[component.burning_sound_cursor];
            if *time_ms >= previous_ms {
                if let Some(index) = component.owner.entity {
                    if let Some(entity) = shared_ids.get(index) {
                        sound_posts.push((*entity, event.clone()));
                    }
                }
            }
            component.burning_sound_cursor += 1;
        }
        *remaining -= delta;
        let elapsed = component
            .burning_scenes
            .iter()
            .flat_map(|scene| scene.scenes.iter())
            .map(|scene| scene.length_ms.max(0) as f32 / 1000.0)
            .max_by(|left, right| left.total_cmp(right))
            .unwrap_or(0.0)
            - (*remaining).max(0.0);
        let mut effect = bevy_math::Vec4::ZERO;
        for midnight in &component.burning_scenes {
            for authored_scene in &midnight.scenes {
                let time = (elapsed * 1000.0) as i32;
                for group in &authored_scene.groups {
                    for key in &group.material_render {
                        let value = match key.curve.as_ref() {
                            Some(crate::entities::midnight::MaterialCurve::Float(curve)) => {
                                crate::gameplay::player::midnight::weight_value(
                                    curve,
                                    time - key.time_ms,
                                )
                            }
                            None => 1.0,
                            Some(crate::entities::midnight::MaterialCurve::Vec2(_)) => continue,
                        };
                        match key.render_parm.to_ascii_lowercase().as_str() {
                            "materialeffects/effect" => effect.x = value,
                            "materialeffects/fadevalue" => effect.y = value,
                            _ => {}
                        }
                    }
                }
            }
        }
        if let Some(id) = component
            .owner
            .entity
            .and_then(|index| shared_ids.get(index).copied())
        {
            if let Some((name, _)) = live.get(id) {
                let placements = world
                    .get_resource::<super::super::RenderSourcePlacements>()
                    .map(|sources| {
                        sources
                            .0
                            .iter()
                            .enumerate()
                            .filter_map(|(index, placement)| {
                                placement.id.eq_ignore_ascii_case(name).then_some(index)
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                super::super::runtime_materials::set_material_effect(world, placements, effect);
            }
        }
        if *remaining <= 0.0 {
            component.burning_remaining = None;
            component.burning_scenes.clear();
            component.burning_sounds.clear();
            component.burning_sound_cursor = 0;
            // Material effects are uniforms on the live render material. The
            // scene owns that material after the fire tail ends, so explicitly
            // clear the authored burn channel instead of leaving the orange
            // midpoint value behind for the next spawn or another nest that
            // shares the same material binding.
            if let Some(id) = component
                .owner
                .entity
                .and_then(|index| shared_ids.get(index).copied())
            {
                if let Some((name, _)) = live.get(id) {
                    let placements = world
                        .get_resource::<super::super::RenderSourcePlacements>()
                        .map(|sources| {
                            sources
                                .0
                                .iter()
                                .enumerate()
                                .filter_map(|(index, placement)| {
                                    placement.id.eq_ignore_ascii_case(name).then_some(index)
                                })
                                .collect::<Vec<_>>()
                        })
                        .unwrap_or_default();
                    super::super::runtime_materials::set_material_effect(
                        world,
                        placements,
                        bevy_math::Vec4::ZERO,
                    );
                }
            }
        }
    }
    for (entity, event) in sound_posts {
        scene.graph_sound(live, entity, event)?;
    }
    Ok(())
}

pub(in crate::app) fn update(world: &mut World) -> Result<(), String> {
    let delta = world
        .get_resource::<crate::gameplay::game_clock_runtime::ClockRuntime>()
        .and_then(|clock| clock.clock().ok().and_then(|clock| clock.delta(3)))
        .unwrap_or(0.0);
    if world.get_resource::<PhysicsScene>().is_none_or(|scene| {
        scene.component_lifecycle.retirement.is_some()
            || (scene.persistent_world.ignitions.is_empty()
                && !scene
                    .persistent_world
                    .flammables
                    .iter()
                    .any(|component| component.burning_remaining.is_some()))
    }) {
        return Ok(());
    }
    super::super::runtime_entities::with_scene(world, |world, scene, live, events| {
        scene.apply_ignitions(world, live, events)?;
        advance_burning_scenes(world, scene, live, delta)?;
        Ok(())
    })
}
