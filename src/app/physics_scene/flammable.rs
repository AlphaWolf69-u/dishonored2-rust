//! 1404af7d0/1404b0620/1404b0640: authored ignition on live components.
use super::super::usable_effects::EffectRequests;
use super::*;
use crate::gameplay::{
    component_state::ComponentInstance,
    damage::{DamageType, Parameters},
    entity_events::{EntityEvents, Event, Listener, Payload},
    entity_lifetime::{EntityId, LiveEntities, Stage},
};
use bevy::prelude::World;

pub(super) struct Component {
    pub owner: ComponentOwner,
    definition: Arc<Definition>,
    pending: Option<Option<EntityId>>,
    burning: bool,
    /// Authored burning scenes stay cold until the first accepted ignition.
    /// Their Arc leases are released with this component when the entity retires.
    burning_scenes: Vec<Arc<crate::assets::midnight_scene::PlayerScene>>,
    burning_remaining: Option<f32>,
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
                .and_then(|id| self.shared_indices.get(&id))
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
                let burning_midnights: Vec<Arc<str>> = entities::scope(
                    entities::field(&configuration, "m_burningMidnights"),
                )
                .into_iter()
                .flat_map(|fields| fields.iter())
                .filter_map(|(key, value)| {
                    key.strip_prefix("item[")
                        .and_then(|index| index.strip_suffix(']'))
                        .and_then(|_| match value {
                            entities::Value::Atom(path)
                                if !path.trim_matches('"').is_empty() => {
                                    Some(Arc::<str>::from(path.trim_matches('"')))
                                }
                            _ => None,
                        })
                })
                .collect();
                let definition = match definitions
                    .entry((
                        death.map(str::to_owned),
                        effect.map(str::to_owned),
                        burning_midnights.iter().map(|path| path.to_string()).collect::<Vec<_>>(),
                    ))
                {
                    std::collections::hash_map::Entry::Occupied(entry) => Arc::clone(entry.get()),
                    std::collections::hash_map::Entry::Vacant(entry) => Arc::clone(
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
                let declaration = self.types.declaration(
                    self.factories[63],
                    0,
                    scheduling(&configuration, DeclarationScheduling::from_base_flags(0))?,
                )?;
                let handle = ComponentFactory {
                    declaration: &declaration,
                    pool: &mut self.flammables,
                    registry,
                    grow_one_at_a_time: false,
                }
                .create(
                    &mut self.entities[index].components,
                    declaration.scheduling.starts_on_spawn(),
                    |_, _, _| {
                        Ok(Component {
                            owner: Default::default(),
                            definition,
                            pending: None,
                            burning: false,
                            burning_scenes: Vec::new(),
                            burning_remaining: None,
                        })
                    },
                    |_, _, _| Ok(()),
                )?
                .ok_or("Flammable component creation disabled")?;
                self.declarations.insert(handle.packed(), declaration);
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
            .flammables
            .get_mut(handle.slot)
            .ok_or("Flammable Initialize payload absent")?;
        component.owner.mark_initialized();
        let id = self.entities[component.owner.entity.ok_or("Flammable entity absent")?].shared;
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
            .flammables
            .get(handle.slot)
            .ok_or("Flammable Deinitialize payload absent")?;
        let id = self.entities[component.owner.entity.ok_or("Flammable entity absent")?].shared;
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
        self.ignitions.retain(|queued| *queued != handle);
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
            .flammables
            .get_mut(handle.slot)
            .ok_or("Flammable event component absent")?;
        let id = self.entities[component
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
                self.ignitions.push_back(handle);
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
        for _ in 0..self.ignitions.len() {
            let handle = *self.ignitions.front().ok_or("Flammable ignition queue changed")?;
            let component = self
                .flammables
                .get(handle.slot)
                .ok_or("Flammable update payload absent")?;
            let entity = &self.entities[component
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
                self.flammables.get_mut(handle.slot).unwrap().pending = None;
                self.ignitions.pop_front();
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
                                crate::assets::midnight_scene::acquire_player(
                                    &catalog,
                                    path,
                                    None,
                                )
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
                self.flammables
                    .get_mut(handle.slot)
                    .ok_or("Flammable ignition payload disappeared")?
                    .burning_scenes = acquired;
                self.flammables
                    .get_mut(handle.slot)
                    .ok_or("Flammable ignition payload disappeared")?
                    .burning_remaining = (remaining > 0.0).then_some(remaining);
            }
            // 4b01f0 removes the non-NPC's Breakable before it accepts the
            // pending ignition. Its ordinary bullet debris must not be
            // released by the subsequent authored death damage.
            if !self.entity_is_a(live, id, b"arkNPC")? {
                if let Some(breakable) = self.breakable_component(live, id)? {
                    let generation = self.owner(breakable)?.generation;
                    let mut drain = self.gameplay_component_drain.take().unwrap_or_default();
                    let result = super::lifetime::request_component_release(
                        world, self, live, events, breakable, generation, &mut drain,
                    );
                    self.gameplay_component_drain = Some(drain);
                    result?;
                    self.ignitions.rotate_left(1);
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
                world.resource_mut::<EffectRequests>()
                    .start_world_once(Arc::from(format!("flammable:{id:?}")), path, frame);
            }
            let component = self.flammables.get_mut(handle.slot).unwrap();
            component.burning = true;
            component.pending = None;
            self.ignitions.pop_front();
        }
        Ok(())
    }
}

fn advance_burning_scenes(scene: &mut PhysicsScene, delta: f32) {
    if delta <= 0.0 {
        return;
    }
    for component in scene.flammables.iter_mut() {
        let Some(remaining) = component.burning_remaining.as_mut() else {
            continue;
        };
        *remaining -= delta;
        if *remaining <= 0.0 {
            component.burning_remaining = None;
            component.burning_scenes.clear();
        }
    }
}

pub(in crate::app) fn update(world: &mut World) -> Result<(), String> {
    let delta = world
        .get_resource::<crate::gameplay::game_clock_runtime::ClockRuntime>()
        .and_then(|clock| clock.entity_delta(3))
        .unwrap_or(0.0);
    if world.get_resource::<PhysicsScene>().is_none_or(|scene| {
        scene.retirement.is_some()
            || (scene.ignitions.is_empty()
                && !scene.flammables.iter().any(|component| component.burning_remaining.is_some()))
    }) {
        return Ok(());
    }
    super::super::runtime_entities::with_scene(world, |world, scene, live, events| {
        scene.apply_ignitions(world, live, events)?;
        advance_burning_scenes(scene, delta);
        Ok(())
    })
}
