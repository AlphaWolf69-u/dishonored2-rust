//! FlashSurface4b0740 and InteractiveMap39efb0, with actual pooled identities.
use super::*;
use crate::{
    app::flash_surfaces::Key,
    assets::flash_surface::{Definition, MapDefinition},
    gameplay::{
        component_state::ComponentInstance,
        entity_events::{EntityEvents, Event, Listener, Payload},
        entity_lifetime::LiveEntities,
    },
};

pub(super) struct Surface {
    pub owner: ComponentOwner,
    pub definition: Arc<Definition>,
    started: bool,
    requested: bool,
    loaded: bool,
    playing: bool,
    requires_configuration: bool,
    configured: bool,
    rendered: bool,
    shown: bool,
    static_released: bool,
    capture_remaining: f32,
    pending_map: Option<Arc<MapDefinition>>,
    cooking: Option<Cooking>,
}
///39ed10 stores the initial fraction/type;39ed20 updates only the live gauge.
struct Cooking {
    initial: f32,
    kind: i32,
    initialize: bool,
    value: Option<f32>,
    last_value: Option<f32>,
}
impl Surface {
    fn new(definition: Arc<Definition>) -> Self {
        Self {
            owner: Default::default(),
            capture_remaining: definition.capture_delay,
            definition,
            started: false,
            requested: false,
            loaded: false,
            playing: false,
            requires_configuration: false,
            configured: false,
            rendered: false,
            shown: false,
            static_released: false,
            pending_map: None,
            cooking: None,
        }
    }
}
pub(super) struct Map {
    pub owner: ComponentOwner,
    pub definition: Arc<MapDefinition>,
    listening: bool,
}
macro_rules! instance {
    ($t:ty) => {
        impl ComponentInstance for $t {
            fn owner(&self) -> &ComponentOwner {
                &self.owner
            }
            fn owner_mut(&mut self) -> &mut ComponentOwner {
                &mut self.owner
            }
        }
    };
}
instance!(Surface);
instance!(Map);

impl PhysicsScene {
    pub(super) fn is_surface_class(&self, class: i32) -> bool {
        class == self.entity_registry.classes[52] || class == self.entity_registry.classes[54]
    }
    fn surface(&self, handle: ComponentHandle) -> Result<&Surface, String> {
        let pool = if handle.class_id == self.entity_registry.classes[52] {
            &self.persistent_world.flash_surfaces
        } else if handle.class_id == self.entity_registry.classes[54] {
            &self.persistent_world.cooking_surfaces
        } else {
            return Err("world movie component is not a FlashSurface class".into());
        };
        pool.get(handle.slot)
            .ok_or_else(|| "world FlashSurface payload absent".into())
    }
    fn surface_mut(&mut self, handle: ComponentHandle) -> Result<&mut Surface, String> {
        let pool = if handle.class_id == self.entity_registry.classes[52] {
            &mut self.persistent_world.flash_surfaces
        } else if handle.class_id == self.entity_registry.classes[54] {
            &mut self.persistent_world.cooking_surfaces
        } else {
            return Err("world movie component is not a FlashSurface class".into());
        };
        pool.get_mut(handle.slot)
            .ok_or_else(|| "world FlashSurface payload absent".into())
    }
    ///Direct construction rollback reaches model destruction before the
    ///ordinary entity batch. Finish the same source7e7c00 Stop/ACK first;
    ///never remove a movie behind a still-started component or steal another
    ///accepted scoped release cursor.
    pub(in crate::app) fn prepare_flash_model_retirement(
        &mut self,
        world: &mut bevy::prelude::World,
        live: &mut LiveEntities,
        events: &mut EntityEvents,
        id: crate::gameplay::entity_lifetime::EntityId,
    ) -> Result<bool, String> {
        let Some(&index) = self.entity_registry.shared_indices.get(&id) else {
            return Ok(true);
        };
        if live.get(id).is_none() {
            return Err("FlashSurface pre-render retirement generation stale".into());
        }
        let pending = self.entity_registry.entities[index]
            .components
            .entries
            .values()
            .iter()
            .any(|&packed| {
                ComponentHandle::from_packed(packed)
                    .ok()
                    .filter(|h| self.is_surface_class(h.class_id))
                    .and_then(|h| self.surface(h).ok())
                    .is_some_and(|s| s.requested)
            });
        if !pending {
            return Ok(true);
        }
        if !self
            .physics_body_state
            .simulation
            .as_ref()
            .is_some_and(|driver| driver.is_idle())
        {
            return Ok(false);
        }
        let registry = self
            .component_lifecycle
            .registry
            .as_ref()
            .ok_or("FlashSurface pre-render retirement registry borrowed")?;
        if registry.scoped_release.is_some() || registry.scoped_release_running {
            return Ok(false);
        }
        let mut registry = self
            .component_lifecycle
            .registry
            .take()
            .ok_or("FlashSurface pre-render retirement registry absent")?;
        let result = (|| {
            //The actual entity component map is stable during queued Stop;
            //no second per-entity queue or retained handle snapshot is needed.
            let mut cursor = 0;
            loop {
                let handle = self.entity_registry.entities[index]
                    .components
                    .entries
                    .values()
                    .iter()
                    .filter_map(|&packed| ComponentHandle::from_packed(packed).ok())
                    .filter(|h| self.is_surface_class(h.class_id))
                    .nth(cursor);
                let Some(handle) = handle else { break };
                cursor += 1;
                registry.request_stop(
                    handle,
                    &mut interaction_components::Startup {
                        world: Some(&mut *world),
                        scene: &mut *self,
                        live: &mut *live,
                        events: &mut *events,
                    },
                )?;
            }
            Ok::<(), String>(())
        })();
        self.component_lifecycle.registry = Some(registry);
        result?;
        if self.component_lifecycle.gameplay_component_drain.is_none() {
            self.component_lifecycle.gameplay_component_drain =
                Some(lifetime::Retirement::default());
        }
        if !lifetime::finish_gameplay_drain(world, self, live, events)? {
            return Ok(false);
        }
        Ok(!self.entity_registry.entities[index]
            .components
            .entries
            .values()
            .iter()
            .any(|&packed| {
                ComponentHandle::from_packed(packed)
                    .ok()
                    .filter(|h| self.is_surface_class(h.class_id))
                    .and_then(|h| self.surface(h).ok())
                    .is_some_and(|s| s.requested)
            }))
    }
    pub(in crate::app) fn write_flash_surface_diagnostics(&self, report: &mut String) {
        use std::fmt::Write;
        let _ = writeln!(
            report,
            "\nWorld FlashSurface owners={} maps={} cooking={} ready={}",
            self.persistent_world.flash_surfaces.roster.used,
            self.persistent_world.interactive_maps.roster.used,
            self.persistent_world.cooking_surfaces.roster.used,
            self.flash_surfaces_ready()
        );
        for position in 0..(self.persistent_world.flash_surfaces.roster.used
            + self.persistent_world.cooking_surfaces.roster.used)
            as usize
        {
            let Some(key) = self.flash_update_key(position).ok().flatten() else {
                continue;
            };
            let slot = key.handle.slot;
            let Ok(surface) = self.surface(key.handle) else {
                continue;
            };
            let entity = surface
                .owner
                .entity
                .and_then(|index| self.entity_registry.entities.get(index));
            let _ = writeln!(
                report,
                "  entity={:?} name={:?} slot={} generation={} flags={:#x} iggy_info={} started={} requested={} loaded={} playing={} requires_configuration={} configured={} rendered={} static={} capture_remaining={} static_released={} pending_map={}",
                entity.map(|e| e.shared),
                entity.map(|e| e.name.as_str()),
                slot,
                surface.owner.generation,
                surface.owner.flags,
                surface.definition.iggy_info,
                surface.started,
                surface.requested,
                surface.loaded,
                surface.playing,
                surface.requires_configuration,
                surface.configured,
                surface.rendered,
                surface.definition.is_static_texture,
                surface.capture_remaining,
                surface.static_released,
                surface.pending_map.is_some()
            );
            if let Some(cooking) = &surface.cooking {
                let _ = writeln!(report, "    cooking initial={} kind={} init_pending={} value_pending={:?} last_value={:?}",
                    cooking.initial, cooking.kind, cooking.initialize, cooking.value, cooking.last_value);
            }
        }
    }
    pub(super) fn admit_placed_flash_components(
        &mut self,
        catalog: &archive::Catalog,
        document: &entities::Document,
        live: &mut LiveEntities,
        registry: &mut ComponentRegistry,
        constructor_tag: crate::gameplay::name_pool::NameId,
    ) -> Result<(), String> {
        use entities::scene_motion::{atom, child};
        let declarations = document
            .definitions
            .iter()
            .filter(|d| d.kind == "component")
            .map(|d| (d.id.as_str(), d))
            .collect::<HashMap<_, _>>();
        let mut cache = HashMap::new();
        let mut surfaces = HashMap::<String, Arc<Definition>>::new();
        let mut maps = HashMap::<String, Arc<MapDefinition>>::new();
        let names = self
            .entity_registry
            .types
            .classes()
            .hierarchy()
            .registration_order()
            .iter()
            .map(|&index| {
                let metadata = self
                    .entity_registry
                    .types
                    .classes()
                    .metadata(index)
                    .ok_or("world Flash entity metadata absent")?;
                Ok((
                    self.entity_registry
                        .types
                        .classes()
                        .name_text(metadata.name)
                        .ok_or("world Flash entity class name absent")?
                        .to_vec(),
                    index,
                ))
            })
            .collect::<Result<HashMap<_, _>, String>>()?;
        let mut read =
            |path: &str| crate::assets::declaration_texts::read_common_or_catalog(catalog, path);
        let mut source = 0;
        for authored in document.definitions.iter().filter(|d| d.kind == "entity") {
            for (slot, value) in child(child(&authored.fields, "edit"), "m_componentDecls")
                .iter()
                .filter(|(slot, _)| slot.starts_with("item_add["))
            {
                let Some(entry) = entities::scope(Some(value)) else {
                    continue;
                };
                for (kind, factory) in [("cpntflashsurface", 52), ("cpntinteractivemap", 53)] {
                    let Some(fields) = entities::components::entry_fields(
                        entry,
                        kind,
                        &declarations,
                        &mut cache,
                        &mut read,
                    )?
                    else {
                        continue;
                    };
                    let index = if let Some(index) = self
                        .entity_registry
                        .entities
                        .iter()
                        .position(|e| !e.retired && e.name == authored.id)
                    {
                        index
                    } else {
                        let class = atom(&authored.fields, "class")
                            .ok_or("world Flash entity class absent")?;
                        let class = *names
                            .get(class.as_bytes())
                            .ok_or("world Flash entity class unregistered")?;
                        let pose = entities::spawn_frame(authored)?;
                        let index = self.entity_registry.entities.len();
                        let shared = live.allocate_managed(
                            Arc::from(authored.id.as_str()),
                            class,
                            None,
                            0,
                            constructor_tag,
                        )?;
                        self.entity_registry.entities.push(PhysicsEntity {
                            retired: false,
                            external: false,
                            name: authored.id.clone(),
                            shared,
                            components: EntityComponents::new(index),
                            class,
                            environment: None,
                            flags: 0,
                            entity_flags: 0x001e_8008,
                            entity_flags_d7: 0,
                            priority: 0,
                            frame: crate::gameplay::reference_frame::PublishedFrame {
                                pose,
                                ..crate::gameplay::reference_frame::ReferenceFrameCache::default()
                                    .published()
                            },
                            timespace: 0,
                            verified: std::sync::atomic::AtomicU64::new(u64::MAX),
                        });
                        self.entity_flags_d4.push(0);
                        index
                    };
                    let scheduling = entities::components::scheduling(
                        &fields,
                        DeclarationScheduling::from_base_flags(0),
                    )?;
                    let declaration = self.entity_registry.types.declaration(
                        self.entity_registry.factories[factory],
                        source,
                        scheduling,
                    )?;
                    source += 1;
                    let immediate = declaration.scheduling.starts_on_spawn();
                    //Same immutable declaration identity, not one retained
                    //copy of its strings/legend vector for every instance.
                    let key = if let Some(name) = atom(entry, "mapComponentDecl") {
                        format!("map:{name}")
                    } else if entities::field(entry, "inlineDecl").is_none() {
                        format!("decl:{}", atom(entry, "inheritedDecl").unwrap_or(""))
                    } else {
                        format!("{}:{slot}", authored.id)
                    };
                    let handle = if factory == 52 {
                        let definition = match surfaces.get(&key) {
                            Some(value) => value.clone(),
                            None => {
                                let value = Arc::new(Definition::read(&fields)?);
                                surfaces.insert(key, value.clone());
                                value
                            }
                        };
                        self.create_flash_surface(
                            index,
                            definition,
                            &declaration,
                            registry,
                            immediate,
                        )?
                    } else {
                        let definition = match maps.get(&key) {
                            Some(value) => value.clone(),
                            None => {
                                let value = Arc::new(MapDefinition::read(&fields)?);
                                maps.insert(key, value.clone());
                                value
                            }
                        };
                        self.create_interactive_map(
                            index,
                            definition,
                            &declaration,
                            registry,
                            immediate,
                        )?
                    };
                    if let Some(handle) = handle {
                        self.entity_registry
                            .declarations
                            .insert(handle.packed(), declaration);
                    }
                }
            }
        }
        Ok(())
    }
    pub(in crate::app) fn has_flash_surfaces(&self) -> bool {
        self.persistent_world.flash_surfaces.roster.used != 0
            || self.persistent_world.cooking_surfaces.roster.used != 0
    }
    pub(in crate::app) fn flash_surfaces_ready(&self) -> bool {
        // The initial loading gate covers authored world FlashSurfaces only.
        // GrenadeCooking uses the separate cooking-surface pool and may be
        // created before gameplay starts. Its live gauge capture is a runtime
        // interaction, so allowing it to hold the level handoff can leave the
        // completed loading movie on screen forever.
        (0..self.persistent_world.flash_surfaces.roster.used as usize).all(|position| {
            self.flash_update_key(position)
                .ok()
                .flatten()
                .and_then(|key| self.surface(key.handle).ok())
                .is_some_and(|s| {
                    !s.started
                        || (s.loaded
                            && s.playing
                            && s.shown
                            && s.pending_map.is_none()
                            && (!s.requires_configuration || s.configured))
                })
        })
    }
    pub(in crate::app) fn flash_update_key(&self, position: usize) -> Result<Option<Key>, String> {
        let base = self.persistent_world.flash_surfaces.roster.used as usize;
        let (pool, class, position) = if position < base {
            (
                &self.persistent_world.flash_surfaces,
                self.entity_registry.classes[52],
                position,
            )
        } else {
            (
                &self.persistent_world.cooking_surfaces,
                self.entity_registry.classes[54],
                position - base,
            )
        };
        if position >= pool.roster.used as usize {
            return Ok(None);
        }
        self.flash_key(ComponentHandle {
            class_id: class,
            slot: pool.roster.indices[position],
        })
        .map(Some)
    }
    fn checked_surface(&self, key: Key) -> Result<&Surface, String> {
        if !self.is_surface_class(key.handle.class_id) {
            return Err("world movie command targeted another component class".into());
        }
        if self.flash_key(key.handle)? != key {
            return Err("world FlashSurface command generation differs".into());
        }
        self.surface(key.handle)
    }
    fn checked_surface_mut(&mut self, key: Key) -> Result<&mut Surface, String> {
        self.checked_surface(key)?;
        self.surface_mut(key.handle)
    }
    //None: source stopped. Some(None): same generation already requested.
    pub(in crate::app) fn flash_request(
        &self,
        key: Key,
    ) -> Result<Option<Option<(Arc<Definition>, bool)>>, String> {
        let s = self.checked_surface(key)?;
        if !s.started || s.owner.flags & 12 == 12 {
            return Ok(None);
        }
        if s.requested {
            return Ok(Some(None));
        }
        if s.definition.iggy_info.is_empty() {
            return Err("FlashSurface Start has no IggyInfo".into());
        }
        Ok(Some(Some((s.definition.clone(), s.requires_configuration))))
    }
    pub(in crate::app) fn flash_requested(&mut self, key: Key) -> Result<(), String> {
        self.checked_surface_mut(key)?.requested = true;
        Ok(())
    }
    pub(in crate::app) fn flash_stopped_pending(&self, key: Key) -> Result<bool, String> {
        let surface = self.checked_surface(key)?;
        Ok(!surface.started && surface.requested)
    }
    pub(in crate::app) fn flash_stopped_acknowledged(&mut self, key: Key) -> Result<(), String> {
        let surface = self.checked_surface_mut(key)?;
        surface.requested = false;
        surface.loaded = false;
        surface.playing = false;
        surface.configured = false;
        surface.rendered = false;
        surface.shown = false;
        surface.static_released = false;
        Ok(())
    }
    pub(in crate::app) fn flash_static_released(&mut self, key: Key) -> Result<(), String> {
        self.checked_surface_mut(key)?.static_released = true;
        Ok(())
    }
    pub(in crate::app) fn flash_pending_map(
        &self,
        key: Key,
    ) -> Result<Option<Arc<MapDefinition>>, String> {
        let s = self.checked_surface(key)?;
        Ok((s.started && s.owner.flags & 12 != 12)
            .then(|| s.pending_map.clone())
            .flatten())
    }
    pub(in crate::app) fn flash_map_submitted(&mut self, key: Key) -> Result<(), String> {
        self.checked_surface_mut(key)?.pending_map = None;
        Ok(())
    }
    pub(super) fn is_flash_class(&self, class: i32) -> bool {
        self.entity_registry.classes[52..55].contains(&class)
    }
    pub(super) fn create_flash_surface(
        &mut self,
        index: usize,
        definition: Arc<Definition>,
        declaration: &ComponentDeclaration,
        registry: &mut ComponentRegistry,
        immediate: bool,
    ) -> Result<Option<ComponentHandle>, String> {
        ComponentFactory {
            declaration,
            pool: &mut self.persistent_world.flash_surfaces,
            registry,
            grow_one_at_a_time: false,
        }
        .create(
            &mut self.entity_registry.entities[index].components,
            immediate,
            |_, _, _| Ok(Surface::new(definition)),
            |_, _, _| Ok(()),
        )
    }
    pub(super) fn create_cooking_surface(
        &mut self,
        index: usize,
        definition: Arc<Definition>,
        declaration: &ComponentDeclaration,
        registry: &mut ComponentRegistry,
        immediate: bool,
    ) -> Result<Option<ComponentHandle>, String> {
        ComponentFactory {
            declaration,
            pool: &mut self.persistent_world.cooking_surfaces,
            registry,
            grow_one_at_a_time: false,
        }
        .create(
            &mut self.entity_registry.entities[index].components,
            immediate,
            |_, _, _| {
                let mut surface = Surface::new(definition);
                surface.requires_configuration = true;
                surface.cooking = Some(Cooking {
                    initial: 0.,
                    kind: -1,
                    initialize: false,
                    value: None,
                    last_value: None,
                });
                Ok(surface)
            },
            |_, _, _| Ok(()),
        )
    }
    pub(super) fn create_interactive_map(
        &mut self,
        index: usize,
        definition: Arc<MapDefinition>,
        declaration: &ComponentDeclaration,
        registry: &mut ComponentRegistry,
        immediate: bool,
    ) -> Result<Option<ComponentHandle>, String> {
        ComponentFactory {
            declaration,
            pool: &mut self.persistent_world.interactive_maps,
            registry,
            grow_one_at_a_time: false,
        }
        .create(
            &mut self.entity_registry.entities[index].components,
            immediate,
            |_, _, _| {
                Ok(Map {
                    owner: Default::default(),
                    definition,
                    listening: false,
                })
            },
            |_, _, _| Ok(()),
        )
    }
    fn flash_key(&self, h: ComponentHandle) -> Result<Key, String> {
        let owner = self.owner(h)?;
        let index = owner.entity.ok_or("FlashSurface entity absent")?;
        let entity = self
            .entity_registry
            .entities
            .get(index)
            .filter(|e| !e.retired)
            .ok_or("FlashSurface entity retired")?
            .shared;
        Ok(Key {
            entity,
            handle: h,
            generation: owner.generation,
        })
    }
    fn map_listener(&self, h: ComponentHandle) -> Result<Listener, String> {
        Ok(Listener::Component {
            owner: self.owner_id,
            handle: h,
            generation: self.owner(h)?.generation,
            handler: 0x199,
        })
    }
    pub(super) fn initialize_flash_component(
        &mut self,
        live: &LiveEntities,
        events: &mut EntityEvents,
        h: ComponentHandle,
    ) -> Result<(), String> {
        let key = self.flash_key(h)?;
        if live.get(key.entity).is_none() {
            return Err("FlashSurface initialization entity generation stale".into());
        }
        if h.class_id == self.entity_registry.classes[53] {
            if !self
                .persistent_world
                .interactive_maps
                .get(h.slot)
                .ok_or("InteractiveMap payload absent")?
                .listening
            {
                events.register(0x199, Some(key.entity), self.map_listener(h)?);
                self.persistent_world
                    .interactive_maps
                    .get_mut(h.slot)
                    .unwrap()
                    .listening = true;
            }
            let index = self.owner(h)?.entity.ok_or("InteractiveMap owner absent")?;
            if let Some(surface) = self.entity_registry.entities[index]
                .components
                .find_component([self.entity_registry.classes[52]; 2], [0, 0], |h| {
                    Ok(
                        crate::gameplay::component_state::entity_lookup::ComponentLookupState {
                            flags: self.owner(h)?.flags,
                            start_phases: self
                                .entity_registry
                                .declarations
                                .get(&h.packed())
                                .map(|decl| decl.scheduling.start_phases),
                        },
                    )
                })?
            {
                self.persistent_world
                    .flash_surfaces
                    .get_mut(surface.slot)
                    .ok_or("InteractiveMap FlashSurface absent")?
                    .requires_configuration = true;
            }
        }
        self.owner_mut(h)?.mark_initialized();
        Ok(())
    }
    pub(super) fn start_flash_component(&mut self, h: ComponentHandle) -> Result<(), String> {
        if self.is_surface_class(h.class_id) {
            let surface = self.surface_mut(h)?;
            if surface.requested {
                return Err("FlashSurface restart precedes previous movie retirement".into());
            }
            surface.started = true;
            surface.capture_remaining = surface.definition.capture_delay;
        }
        Ok(())
    }
    pub(super) fn dispatch_interactive_map(
        &mut self,
        live: &LiveEntities,
        listener: Listener,
        event: &Event,
    ) -> Result<(), String> {
        let Listener::Component {
            owner,
            handle,
            generation,
            handler: 0x199,
        } = listener
        else {
            return Err("InteractiveMap callback differs".into());
        };
        let key = self.flash_key(handle)?;
        if owner != self.owner_id
            || generation != key.generation
            || event.id != 0x199
            || event.target != Some(key.entity)
            || live.get(key.entity).is_none()
        {
            return Err("InteractiveMap callback generation differs".into());
        }
        let index = self
            .owner(handle)?
            .entity
            .ok_or("InteractiveMap entity absent")?;
        let range = [self.entity_registry.classes[52]; 2];
        let surface = self.entity_registry.entities[index]
            .components
            .find_component(range, [0x28, 0], |h| {
                Ok(
                    crate::gameplay::component_state::entity_lookup::ComponentLookupState {
                        flags: self.owner(h)?.flags,
                        start_phases: self
                            .entity_registry
                            .declarations
                            .get(&h.packed())
                            .map(|decl| decl.scheduling.start_phases),
                    },
                )
            })?;
        if let Some(surface) = surface {
            let definition = self
                .persistent_world
                .interactive_maps
                .get(handle.slot)
                .ok_or("InteractiveMap payload absent")?
                .definition
                .clone();
            self.persistent_world
                .flash_surfaces
                .get_mut(surface.slot)
                .ok_or("InteractiveMap FlashSurface payload absent")?
                .pending_map = Some(definition);
        }
        Ok(())
    }
    pub(super) fn stop_flash_component(
        &mut self,
        world: Option<&mut bevy::prelude::World>,
        events: &mut EntityEvents,
        h: ComponentHandle,
    ) -> Result<(), String> {
        let key = self.flash_key(h)?;
        if self.is_surface_class(h.class_id) {
            let surface = self.surface_mut(h)?;
            surface.started = false;
            surface.pending_map = None;
            if let Some(cooking) = &mut surface.cooking {
                cooking.initialize = false;
                cooking.value = None;
                cooking.last_value = None;
            }
            if surface.requested {
                super::super::flash_surface_movie::remove(
                    world.ok_or("FlashSurface movie retirement requires published world")?,
                    key,
                )?;
            }
        }
        let _ = events;
        Ok(())
    }
    pub(super) fn deinitialize_flash_component(
        &mut self,
        events: &mut EntityEvents,
        h: ComponentHandle,
    ) -> Result<(), String> {
        let key = self.flash_key(h)?;
        if h.class_id == self.entity_registry.classes[53] {
            if self
                .persistent_world
                .interactive_maps
                .get(h.slot)
                .ok_or("InteractiveMap payload absent")?
                .listening
            {
                events.unregister(0x199, Some(key.entity), self.map_listener(h)?);
                self.persistent_world
                    .interactive_maps
                    .get_mut(h.slot)
                    .unwrap()
                    .listening = false;
            }
        }
        Ok(())
    }
    pub(super) fn flash_stop_complete(
        &mut self,
        world: Option<&mut bevy::prelude::World>,
        h: ComponentHandle,
    ) -> Result<bool, String> {
        if !self.is_surface_class(h.class_id) {
            return Ok(true);
        }
        let key = self.flash_key(h)?;
        if !self.surface(h)?.requested {
            return Ok(true);
        }
        let world = world.ok_or("FlashSurface retirement owner absent")?;
        super::super::flash_surface_movie::poll(world)?;
        let retired =
            super::super::flash_surface_movie::status(world, key)?.is_some_and(|s| s.retired);
        if retired {
            super::super::flash_surface_movie::forget(world, key)?;
            self.flash_stopped_acknowledged(key)?;
        }
        Ok(retired)
    }
    pub(in crate::app) fn observe_flash_status(
        &mut self,
        key: Key,
        status: super::super::flash_surface_movie::Status,
        dt: f32,
        events: &mut EntityEvents,
    ) -> Result<(bool, bool), String> {
        let s = self.checked_surface_mut(key)?;
        if !s.started {
            return Ok((false, false));
        }
        if status.loaded && !s.loaded {
            s.loaded = true;
            if let Some(cooking) = &mut s.cooking {
                cooking.initialize = true;
            }
            events.post(Event {
                id: 0x198,
                target: Some(key.entity),
                payload: Payload::None,
            });
        }
        if status.playing && !s.playing {
            s.playing = true;
            events.post(Event {
                id: 0x199,
                target: Some(key.entity),
                payload: Payload::None,
            });
        }
        s.configured = status.configured;
        s.rendered |= status.captured;
        let show = !s.shown
            && s.loaded
            && s.playing
            && status.captured
            && (!s.requires_configuration || s.configured);
        //4b0f40 releases only static playback; the captured image remains
        //bound until Stop's actual target/renderer acknowledgement.
        if s.definition.is_static_texture && s.playing && !s.static_released {
            s.capture_remaining -= dt;
            return Ok((show, s.capture_remaining <= 0. && status.captured));
        }
        Ok((show, false))
    }

    pub(in crate::app) fn acknowledge_flash_visibility(&mut self, key: Key) -> Result<(), String> {
        let surface = self.checked_surface_mut(key)?;
        surface.shown = true;
        Ok(())
    }
    ///HUD45af50/39ed10 initializes the actual subclass before Start. The
    ///later39ed20 value is the canonical Grenade490cd0 output, not a timer.
    pub(in crate::app) fn set_grenade_cooking(
        &mut self,
        live: &LiveEntities,
        entity: crate::gameplay::entity_lifetime::EntityId,
        initial: Option<f32>,
        kind: i32,
        value: f32,
    ) -> Result<(), String> {
        live.get(entity)
            .ok_or("GrenadeCooking entity generation stale")?;
        let index = *self
            .entity_registry
            .shared_indices
            .get(&entity)
            .ok_or("GrenadeCooking entity absent")?;
        let handle = self.entity_registry.entities[index]
            .components
            .find_component([self.entity_registry.classes[54]; 2], [0, 0], |h| {
                Ok(
                    crate::gameplay::component_state::entity_lookup::ComponentLookupState {
                        flags: self.owner(h)?.flags,
                        start_phases: self
                            .entity_registry
                            .declarations
                            .get(&h.packed())
                            .map(|decl| decl.scheduling.start_phases),
                    },
                )
            })?
            .ok_or("HUD gauge entity has no actual GrenadeCooking component")?;
        let cooking = self
            .surface_mut(handle)?
            .cooking
            .as_mut()
            .ok_or("GrenadeCooking subclass state absent")?;
        if let Some(initial) = initial {
            cooking.initial = initial;
            cooking.kind = kind;
        }
        if cooking.last_value != Some(value) {
            cooking.value = Some(value);
            cooking.last_value = Some(value);
        }
        Ok(())
    }
    pub(in crate::app) fn grenade_cooking_can_start(
        &self,
        entity: crate::gameplay::entity_lifetime::EntityId,
    ) -> Result<bool, String> {
        let index = *self
            .entity_registry
            .shared_indices
            .get(&entity)
            .ok_or("GrenadeCooking entity absent")?;
        for &packed in self.entity_registry.entities[index]
            .components
            .entries
            .values()
        {
            let handle = ComponentHandle::from_packed(packed)?;
            if handle.class_id == self.entity_registry.classes[54] {
                let surface = self.surface(handle)?;
                return Ok(!surface.requested || surface.started);
            }
        }
        Err("GrenadeCooking actor has no actual component".into())
    }
    pub(in crate::app) fn flash_pending_cooking(
        &self,
        key: Key,
    ) -> Result<Option<crate::app::flash_surfaces::CookingCommand>, String> {
        let surface = self.checked_surface(key)?;
        if !surface.started || !surface.loaded {
            return Ok(None);
        }
        let Some(cooking) = &surface.cooking else {
            return Ok(None);
        };
        Ok(if cooking.initialize {
            Some(crate::app::flash_surfaces::CookingCommand::Initialize {
                value: cooking.initial,
                kind: cooking.kind,
            })
        } else {
            cooking
                .value
                .map(crate::app::flash_surfaces::CookingCommand::Update)
        })
    }
    pub(in crate::app) fn flash_cooking_submitted(&mut self, key: Key) -> Result<(), String> {
        let cooking = self
            .checked_surface_mut(key)?
            .cooking
            .as_mut()
            .ok_or("GrenadeCooking subclass state absent")?;
        if cooking.initialize {
            cooking.initialize = false;
        } else {
            cooking.value = None;
        }
        Ok(())
    }
}
