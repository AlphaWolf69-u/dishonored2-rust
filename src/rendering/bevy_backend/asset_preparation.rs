//! bevy_backend: prepare payloads off-thread using the existing asset owner's
//! handle allocator. Publication transfers each payload once; no second owner,
//! GPU upload path, or independently allocated asset identity is introduced.
use bevy::{
    asset::{Asset, AssetHandleProvider, AssetId, AssetMut},
    prelude::*,
};
use hashbrown::HashMap;

pub trait AssetWrite<A: Asset> {
    fn add(&mut self, value: A) -> Handle<A>;
    fn get(&self, handle: &Handle<A>) -> Option<&A>;
    fn get_mut(&mut self, handle: &Handle<A>) -> Option<&mut A>;
}
impl<A: Asset> AssetWrite<A> for Assets<A> {
    fn add(&mut self, value: A) -> Handle<A> {
        Assets::add(self, value)
    }
    fn get(&self, handle: &Handle<A>) -> Option<&A> {
        Assets::get(self, handle)
    }
    fn get_mut(&mut self, handle: &Handle<A>) -> Option<&mut A> {
        Assets::get_mut(self, handle).map(AssetMut::into_inner)
    }
}
impl<A: Asset> AssetWrite<A> for ResMut<'_, Assets<A>> {
    fn add(&mut self, value: A) -> Handle<A> {
        Assets::add(self, value)
    }
    fn get(&self, handle: &Handle<A>) -> Option<&A> {
        Assets::get(self, handle)
    }
    fn get_mut(&mut self, handle: &Handle<A>) -> Option<&mut A> {
        Assets::get_mut(self, handle).map(AssetMut::into_inner)
    }
}
impl<A: Asset> AssetWrite<A> for Mut<'_, Assets<A>> {
    fn add(&mut self, value: A) -> Handle<A> {
        Assets::add(self, value)
    }
    fn get(&self, handle: &Handle<A>) -> Option<&A> {
        Assets::get(self, handle)
    }
    fn get_mut(&mut self, handle: &Handle<A>) -> Option<&mut A> {
        Assets::get_mut(self, handle).map(AssetMut::into_inner)
    }
}
pub(crate) struct AssetBatch<A: Asset> {
    provider: AssetHandleProvider,
    values: HashMap<AssetId<A>, (Handle<A>, A)>,
}
impl<A: Asset> AssetBatch<A> {
    pub fn new(assets: &Assets<A>) -> Self {
        Self {
            provider: assets.get_handle_provider(),
            values: HashMap::new(),
        }
    }
    pub fn ids(&self, included: impl Fn(&A) -> bool) -> Vec<AssetId<A>> {
        self.values
            .iter()
            .filter_map(|(id, (_, value))| included(value).then_some(*id))
            .collect()
    }
    pub fn contains(&self, id: AssetId<A>) -> bool {
        self.values.contains_key(&id)
    }
    pub fn publish(self, assets: &mut Assets<A>) {
        for (id, (_handle, value)) in self.values {
            assets.insert(id, value).expect("reserved asset identity");
        }
    }
}
impl<A: Asset> AssetWrite<A> for AssetBatch<A> {
    fn add(&mut self, value: A) -> Handle<A> {
        let handle = self.provider.reserve_handle().typed::<A>();
        self.values.insert(handle.id(), (handle.clone(), value));
        handle
    }
    fn get(&self, handle: &Handle<A>) -> Option<&A> {
        self.values.get(&handle.id()).map(|(_, value)| value)
    }
    fn get_mut(&mut self, handle: &Handle<A>) -> Option<&mut A> {
        self.values.get_mut(&handle.id()).map(|(_, value)| value)
    }
}

/// bevy_backend: an asset writer over a shared `Assets<A>` borrow. New values
/// receive reserved handles and changed existing values are staged as copies;
/// `AssetWrites::publish` applies both later. Systems that only add or rewrite
/// assets can then hold `Res<Assets<A>>` and run beside each other.
pub(crate) struct DeferredAssets<'a, A: Asset> {
    live: &'a Assets<A>,
    writes: AssetWrites<A>,
}
pub(crate) struct AssetWrites<A: Asset> {
    added: AssetBatch<A>,
    replaced: HashMap<AssetId<A>, A>,
}
impl<'a, A: Asset> DeferredAssets<'a, A> {
    pub fn new(live: &'a Assets<A>) -> Self {
        Self {
            live,
            writes: AssetWrites {
                added: AssetBatch::new(live),
                replaced: HashMap::new(),
            },
        }
    }
    pub fn into_writes(self) -> AssetWrites<A> {
        self.writes
    }
    /// Adds writes staged by another writer over the same `Assets<A>`; the
    /// two must not have touched the same asset.
    pub fn merge(&mut self, other: AssetWrites<A>) {
        self.writes.added.values.extend(other.added.values);
        self.writes.replaced.extend(other.replaced);
    }
}
impl<A: Asset + Clone> AssetWrite<A> for DeferredAssets<'_, A> {
    fn add(&mut self, value: A) -> Handle<A> {
        self.writes.added.add(value)
    }
    fn get(&self, handle: &Handle<A>) -> Option<&A> {
        self.writes
            .added
            .get(handle)
            .or_else(|| self.writes.replaced.get(&handle.id()))
            .or_else(|| self.live.get(handle))
    }
    fn get_mut(&mut self, handle: &Handle<A>) -> Option<&mut A> {
        let id = handle.id();
        if self.writes.added.contains(id) {
            return self.writes.added.get_mut(handle);
        }
        if !self.writes.replaced.contains_key(&id) {
            let current = self.live.get(handle)?.clone();
            self.writes.replaced.insert(id, current);
        }
        self.writes.replaced.get_mut(&id)
    }
}
impl<A: Asset> AssetWrites<A> {
    /// Inserts the reserved values and rewrites the changed ones (a
    /// modification, as a direct `get_mut` would have been).
    pub fn publish(self, assets: &mut Assets<A>) {
        self.added.publish(assets);
        for (id, value) in self.replaced {
            if let Some(mut current) = assets.get_mut(id) {
                *current = value;
            }
        }
    }
}
