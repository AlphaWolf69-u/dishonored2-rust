//! Runtime particle-image leases using the scene's existing streaming slots.
use std::sync::{atomic::Ordering, Arc, Weak};

use bevy::prelude::*;
use hashbrown::HashMap;

use crate::rendering::{
    bevy_backend::particle_images::SceneParticleImages, particles::image_resources::ParticleImage,
};

struct Slot {
    index: usize,
    image: Weak<ParticleImage>,
    alternate_images: Vec<Weak<ParticleImage>>,
    owned: bool,
    registered: bool,
    added_consumer: bool,
    wanted: bool,
    discard_read: bool,
    lease: Option<Arc<super::resident_images::ResidentImage>>,
}

impl Slot {
    fn note_image(&mut self, image: &Arc<ParticleImage>) {
        let identity = Arc::as_ptr(image);
        if self.image.as_ptr() == identity {
            return;
        }
        self.alternate_images
            .retain(|other| other.strong_count() != 0);
        if self.image.strong_count() == 0 {
            self.alternate_images
                .retain(|other| other.as_ptr() != identity);
            self.image = Arc::downgrade(image);
        } else if !self
            .alternate_images
            .iter()
            .any(|other| other.as_ptr() == identity)
        {
            // Editable acquisitions can have separate descriptors for the
            // same path. The scene lease still belongs to the first identity.
            self.alternate_images.push(Arc::downgrade(image));
        }
    }

    fn has_external_owner(&self) -> bool {
        self.image.strong_count() > usize::from(self.added_consumer)
            || self
                .alternate_images
                .iter()
                .any(|image| image.strong_count() != 0)
    }

    fn registration_image(&mut self) -> Option<Arc<ParticleImage>> {
        if let Some(image) = self.image.upgrade() {
            return Some(image);
        }
        let index = self
            .alternate_images
            .iter()
            .position(|image| image.strong_count() != 0)?;
        let source = self.alternate_images.swap_remove(index);
        let image = source.upgrade()?;
        self.image = source;
        Some(image)
    }
}

#[derive(Resource, Default)]
pub(super) struct RuntimeFxImages {
    slots: HashMap<Arc<str>, Slot>,
    free: Vec<usize>,
    first_owned_slot: Option<usize>,
    seen_revision: Option<u64>,
    seen_world_revision: Option<u64>,
    world_entries: hashbrown::HashSet<String>,
    pub(super) requested: Vec<usize>,
    pub(super) failure: Option<(u64, String)>,
}

impl RuntimeFxImages {
    /// Scene streaming slot only after its particle image identity has been
    /// registered with the shared consumer owner.
    pub(super) fn slot(&self, path: &str) -> Option<usize> {
        self.slots
            .get(path)
            .filter(|slot| slot.registered)
            .map(|slot| slot.index)
    }

    pub(super) fn has_owned_slots(&self) -> bool {
        self.first_owned_slot.is_some() && !self.slots.is_empty()
    }

    /// Material coordination can withdraw a lease after the last slot sync.
    pub(super) fn read_abandoned(&self, index: usize, path: &str) -> bool {
        self.first_owned_slot.is_some_and(|first| index >= first)
            && self
                .slots
                .get(path)
                .is_some_and(|slot| slot.owned && !slot.has_external_owner())
    }
}

/// Register newly acquired images without replacing the scene's existing
/// slot identities. Texture reads continue through TextureReadWorker.
pub(super) fn synchronize(
    owner: Option<Res<super::usable_effects::UsableEffects>>,
    world: Option<ResMut<super::usable_effects::DynamicWorldMaterials>>,
    state: Option<ResMut<RuntimeFxImages>>,
    queue: Option<ResMut<super::SceneRenderQueue>>,
    worker: Option<ResMut<super::texture_streaming::TextureReadWorker>>,
    consumers: Option<ResMut<SceneParticleImages>>,
    decals: Option<Res<super::usable_effects::DynamicDecalMaterials>>,
    prewarm: Res<crate::rendering::bevy_backend::world_effects::DynamicMaterialPrewarm>,
    registry: Option<Res<super::resident_images::ResidentImages>>,
    assets: Res<Assets<Image>>,
) {
    let (
        Some(owner),
        Some(mut world),
        Some(mut state),
        Some(mut queue),
        Some(mut worker),
        Some(mut consumers),
    ) = (owner, world, state, queue, worker, consumers)
    else {
        return;
    };
    if state
        .failure
        .as_ref()
        .is_some_and(|(generation, _)| *generation != world.generation)
    {
        state.failure = None;
    }
    if owner.ready.is_empty()
        && world.images.is_empty()
        && world.extra_images.is_empty()
        && state.slots.is_empty()
        && state.world_entries.is_empty()
    {
        world.images_ready = world.image_revision;
        state.seen_revision = Some(owner.revision);
        state.seen_world_revision = Some(world.image_revision);
        if !state.requested.is_empty() {
            state.requested.clear();
        }
        return;
    }
    let world_changed = state.seen_world_revision != Some(world.image_revision);
    if world_changed {
        // Surviving surfaces include effect tails. Retire only the bindings
        // whose final surface lease is gone, even if a replacement is pending.
        state.world_entries.retain(|name| {
            if world.images.contains_key(name) {
                return true;
            }
            Arc::make_mut(&mut consumers.world_materials).remove(name);
            false
        });
    }
    if state.seen_revision != Some(owner.revision) || world_changed {
        for slot in state.slots.values_mut() {
            slot.wanted = false;
        }
        for source in owner
            .ready
            .values()
            .flat_map(|sources| sources.material_images())
            .chain(
                world
                    .images
                    .values()
                    .flat_map(|images| images.iter().map(|(_, image)| image)),
            )
            .chain(world.extra_images.iter())
            .filter(|image| image.scene_owned)
        {
            let path = source.path.clone();
            if let Some(slot) = state.slots.get_mut(&path) {
                slot.wanted = true;
                slot.note_image(source);
                continue;
            }
            if let Some((index, _)) = consumers.slots.iter().find(|(_, image)| image.path == path) {
                state.slots.insert(
                    path,
                    Slot {
                        index: *index,
                        image: Arc::downgrade(source),
                        alternate_images: Vec::new(),
                        owned: false,
                        registered: true,
                        added_consumer: false,
                        wanted: true,
                        discard_read: false,
                        lease: None,
                    },
                );
                continue;
            }
            let existing = queue
                .diffuse_image_paths
                .iter()
                .position(|name| name == path.as_ref());
            let index = if let Some(index) = existing {
                index
            } else if let Some(index) = state.free.pop() {
                queue.diffuse_image_paths[index] = path.to_string();
                index
            } else {
                let index = queue.diffuse_image_paths.len();
                state.first_owned_slot.get_or_insert(index);
                queue.diffuse_image_paths.push(path.to_string());
                queue.diffuse_image_demands.push(Default::default());
                queue.diffuse_image_materials.push(Vec::new());
                queue.diffuse_image_handles.push(None);
                queue.diffuse_image_pending.push(None);
                queue.diffuse_mip_states.push(Default::default());
                queue.diffuse_image_attempted.push(false);
                queue.diffuse_image_last_visible.push(0);
                worker.inflight.push(false);
                index
            };
            let priority = source.sampling_priority.load(Ordering::Relaxed);
            if existing.is_some() {
                queue.diffuse_image_demands[index].raise_priority(priority);
            } else {
                queue.diffuse_image_demands[index] =
                    super::texture_streaming::image_demand(&path, priority.max(1));
            }
            queue.diffuse_mip_states[index].sampling_priority = priority;
            state.slots.insert(
                path,
                Slot {
                    index,
                    image: Arc::downgrade(source),
                    alternate_images: Vec::new(),
                    owned: existing.is_none(),
                    registered: false,
                    added_consumer: false,
                    wanted: true,
                    discard_read: false,
                    lease: None,
                },
            );
        }
        state.seen_revision = Some(owner.revision);
        state.seen_world_revision = Some(world.image_revision);
    }
    state.requested.clear();
    let mut remove = Vec::new();
    let mut failed = None;
    let state = &mut *state;
    let (slots, requested) = (&mut state.slots, &mut state.requested);
    for (path, slot) in slots {
        if !slot.wanted && !slot.added_consumer && !slot.owned {
            remove.push(path.clone());
            continue;
        }
        // One registered scene consumer is our lease; all other strong
        // references belong to active definitions, instances or GPU material.
        if !slot.has_external_owner() {
            if slot.owned && !slot.wanted && worker.inflight[slot.index] {
                if slot.discard_read || !worker.cancel_queued(slot.index) {
                    // The old slot stays reserved until the submitted read
                    // acknowledges it. Avoid locking its queue again.
                    slot.discard_read = true;
                } else {
                    queue.diffuse_mip_states[slot.index].reserved_bytes = 0;
                }
            }
            if !worker.inflight[slot.index] && queue.diffuse_image_pending[slot.index].is_none() {
                remove.push(path.clone());
            }
            continue;
        }
        slot.discard_read = false;
        if slot.wanted {
            requested.push(slot.index);
        }
        if slot.wanted && queue.diffuse_image_handles[slot.index].is_none() {
            if let Some(error) = worker.initial_failures.get(&slot.index) {
                failed.get_or_insert_with(|| format!("runtime FX image {path}: {error}"));
            }
        }
        let Some(level) = queue.diffuse_mip_states[slot.index].resident else {
            continue;
        };
        let Some(handle) = queue.diffuse_image_handles[slot.index].as_ref().cloned() else {
            continue;
        };
        if let Some(registry) = registry.as_deref() {
            if slot
                .lease
                .as_ref()
                .is_none_or(|lease| lease.handle.id() != handle.id())
            {
                if let Some(mip_count) = assets
                    .get(&handle)
                    .map(|image| image.texture_descriptor.mip_level_count)
                {
                    slot.lease = Some(registry.lease_scene_view(path, &handle, level, mip_count));
                }
            }
        }
        if slot.registered {
            continue;
        }
        let Some(image) = slot.registration_image() else {
            continue;
        };
        Arc::make_mut(&mut consumers.slots).push((slot.index, image));
        Arc::make_mut(&mut consumers.handles).insert(path.clone(), handle);
        slot.registered = true;
        slot.added_consumer = true;
    }
    // Source revisions are published after this system. Never attribute an
    // incoming request's failure to the previous generation.
    if world.generation != 0 && world.generation == owner.revision {
        if let Some(error) = failed {
            state.failure = Some((world.generation, error));
            world.failed.store(world.generation, Ordering::Release);
            if let Some(decals) = decals.as_deref() {
                decals.failed.store(world.generation, Ordering::Release);
            }
            prewarm.failed.store(world.generation, Ordering::Release);
        }
    }
    // A world material can be demanded only once every scene-owned image has
    // a committed handle. Preserve startup bindings when the same material is
    // already part of the level; dynamic entries own only their own keys.
    if world.images_ready != world.image_revision
        && world
            .images
            .values()
            .flatten()
            .map(|(_, image)| image)
            .chain(world.extra_images.iter())
            .all(|image| !image.scene_owned || consumers.handles.contains_key(&image.path))
    {
        for (name, images) in &world.images {
            if state.world_entries.contains(name) || !consumers.world_materials.contains_key(name) {
                let binding: Vec<_> = images.iter().map(|(_, image)| image.clone()).collect();
                let changed = consumers.world_materials.get(name).is_none_or(|old| {
                    old.len() != binding.len()
                        || old.iter().zip(&binding).any(|(a, b)| !Arc::ptr_eq(a, b))
                });
                if changed {
                    Arc::make_mut(&mut consumers.world_materials).insert(name.clone(), binding);
                }
                state.world_entries.insert(name.clone());
            }
        }
        world.images_ready = world.image_revision;
    }
    for path in remove {
        let Some(slot) = state.slots.remove(&path) else {
            continue;
        };
        if slot.added_consumer {
            Arc::make_mut(&mut consumers.slots)
                .retain(|(index, image)| *index != slot.index || image.path != path);
            Arc::make_mut(&mut consumers.handles).remove(&path);
        }
        if slot.owned {
            queue.diffuse_image_paths[slot.index].clear();
            queue.diffuse_image_handles[slot.index] = None;
            queue.diffuse_mip_states[slot.index] = Default::default();
            queue.diffuse_image_attempted[slot.index] = false;
            worker.initial_failures.remove(&slot.index);
            queue.diffuse_image_last_visible[slot.index] = 0;
            queue.diffuse_image_demands[slot.index] = Default::default();
            state.free.push(slot.index);
        }
        drop(slot.lease);
        if let Some(registry) = registry.as_deref() {
            registry.retire_unused_scene_lease(&path);
        }
        prewarm.retired_signal.fetch_add(1, Ordering::Release);
    }
}
