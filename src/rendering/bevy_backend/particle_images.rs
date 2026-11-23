//! Backend residency of immutable particle images. The game's image registry
//! (1400607f0/14005feb0) owns one image independently of material draw states.
//! Compiled blocks are uploaded unchanged; samplers belong to material bindings.
use hashbrown::{HashMap};
use bevy::render::{render_resource::*, renderer::{RenderDevice, RenderQueue}};
use bevy::{prelude::{Resource, Handle, Image}, render::{extract_resource::ExtractResource, render_asset::RenderAssets, texture::GpuImage}};
use std::{collections::{}, sync::{Arc, Weak}, time::{Duration, Instant}};

type SceneHandles = HashMap<Arc<str>, Handle<Image>>;

/// Material consumers of scene-owned 2D images. Handle snapshots change only
/// at residency commits; immutable definitions/demands share their identity.
#[derive(Resource, Clone, Default, ExtractResource)]
pub(crate) struct SceneParticleImages {
    pub slots: Arc<Vec<(usize, Arc<crate::rendering::particles::image_resources::ParticleImage>)>>,
    pub handles: Arc<SceneHandles>,
    pub world_materials: Arc<HashMap<String, Vec<Arc<crate::rendering::particles::image_resources::ParticleImage>>>>,
}

struct ResidentImage {
    // Retaining the acquired identity prevents allocator address reuse from
    // aliasing another image while its GPU texture is still cached.
    _source: Arc<crate::rendering::particles::image_resources::ParticleImage>,
    _texture: Texture,
    view: TextureView,
}

pub(super) struct ParticleImagesGpu {
    resident: HashMap<(TextureDimension, usize), ResidentImage>,
    scene_handles: Weak<SceneHandles>,
    scene_views_current: bool,
    scene_views: HashMap<Arc<str>, TextureView>,
    pub changed_paths: hashbrown::HashSet<Arc<str>>,
    shared: bool,
    timing: bool,
    requests: usize,
    uploads: usize,
    bytes: usize,
    cpu_released_bytes: usize,
    elapsed: Duration,
}

impl Default for ParticleImagesGpu {
    fn default() -> Self {
        Self {
            resident: Default::default(), scene_handles: Weak::new(), scene_views_current: false,
            scene_views: Default::default(), changed_paths: Default::default(),
            shared: std::env::var("DH2_DEBUG_DUPLICATE_PARTICLE_IMAGES").as_deref() != Ok("1"),
            timing: std::env::var("DH2_DEBUG_LOAD_TIMING").as_deref() == Ok("1"),
            requests: 0, uploads: 0, bytes: 0, cpu_released_bytes: 0, elapsed: Duration::ZERO,
        }
    }
}

impl ParticleImagesGpu {
    /// Called after inactive material bindings retire. The source reference
    /// held here only prevents address reuse; it must not own an otherwise
    /// unused texture for the remainder of the level.
    pub fn retire_unused(&mut self) {
        let trace = super::world_effects::trace_lifecycle();
        let before = self.resident.len();
        let bytes_before = trace.then(|| self.resident.values().map(|image| image._source.payload_bytes).sum::<usize>());
        let mut cached = HashMap::<usize, usize>::new();
        for image in self.resident.values() {
            *cached.entry(Arc::as_ptr(&image._source) as usize).or_default() += 1;
        }
        self.resident.retain(|_, image| {
            Arc::strong_count(&image._source) > cached[&(Arc::as_ptr(&image._source) as usize)]
        });
        if let Some(bytes_before) = bytes_before {
            let retained_bytes = self.resident.values().map(|image| image._source.payload_bytes).sum::<usize>();
            eprintln!("FX_LIFECYCLE gpu_images_retired={} released_bytes={} retained_bytes={}",
                before - self.resident.len(), bytes_before.saturating_sub(retained_bytes), retained_bytes);
        }
    }

    /// Drop outgoing view leases even when the next publication has no draws
    /// or its new textures are still being prepared. Retained paths still own
    /// their previously committed views until replacement succeeds.
    pub(super) fn retire_scene_views(&mut self, sources: &SceneParticleImages) {
        if self.scene_handles.as_ptr() == Arc::as_ptr(&sources.handles) { return; }
        self.scene_handles = Arc::downgrade(&sources.handles);
        self.scene_views_current = false;
        self.scene_views.retain(|path, _| sources.handles.contains_key(path));
    }

    /// Stable frames compare one publication identity without copying its map.
    pub fn sync_scene(&mut self, sources: &SceneParticleImages,
        images: &RenderAssets<GpuImage>, force: bool) -> Result<bool, String> {
        self.retire_scene_views(sources);
        if !force && self.scene_views_current { return Ok(false); }
        if sources.handles.len() != sources.slots.len() {
            return Err("particle image handles await scene registration".into());
        }
        let mut next = HashMap::with_capacity(sources.handles.len());
        for (path, handle) in sources.handles.iter() {
            let image = images.get(handle.id()).ok_or_else(|| format!("particle image awaits scene upload: {path}"))?;
            next.insert(path.clone(), image.texture_view.clone());
        }
        self.changed_paths.clear();
        for (path, view) in &next {
            if self.scene_views.get(path).is_none_or(|old| old.id() != view.id()) {
                self.changed_paths.insert(path.clone());
            }
        }
        self.scene_views = next;
        self.scene_views_current = true;
        Ok(!self.changed_paths.is_empty())
    }

    pub fn acquire(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        source: &Arc<crate::rendering::particles::image_resources::ParticleImage>,
        descriptor: &TextureDescriptor,
        order: TextureDataOrder,
    ) -> Result<TextureView, String> {
        let started = self.timing.then(Instant::now);
        self.requests += 1;
        if source.scene_owned {
            if descriptor.dimension != TextureDimension::D2 {
                return Err("scene-owned particle image has incompatible dimension".into());
            }
            let view = self.scene_views.get(&source.path)
                .ok_or_else(|| format!("particle image is not scene-resident: {}", source.path))?.clone();
            if let Some(started) = started { self.elapsed += started.elapsed(); }
            return Ok(view);
        }
        let key = (descriptor.dimension, Arc::as_ptr(source) as usize);
        if self.shared {
            if let Some(image) = self.resident.get(&key) {
                if let Some(started) = started { self.elapsed += started.elapsed(); }
                return Ok(image.view.clone());
            }
        }
        let (texture, released) = source.upload(|bytes| device.create_texture_with_data(queue, descriptor, order, bytes))?;
        self.cpu_released_bytes += released;
        let view = texture.create_view(&Default::default());
        self.uploads += 1;
        self.bytes += source.payload_bytes;
        if self.shared {
            self.resident.insert(key, ResidentImage {
                _source: source.clone(), _texture: texture, view: view.clone(),
            });
        }
        if let Some(started) = started { self.elapsed += started.elapsed(); }
        Ok(view)
    }
}

impl Drop for ParticleImagesGpu {
    fn drop(&mut self) {
        if self.timing && self.requests != 0 {
            eprintln!("MEMORY particle image GPU release: shared={} requests={} uploads={} upload_bytes={} cached={} cpu_released_bytes={} shared_2d={} acquire_ms={:.3}",
                self.shared, self.requests, self.uploads, self.bytes, self.resident.len(), self.cpu_released_bytes, self.scene_views.len(), self.elapsed.as_secs_f64() * 1000.0);
        }
    }
}

/// Observe the idle cache with GPU assets from an installed FX publication.
pub(crate) fn observe_scene_retirement(
    sources: &SceneParticleImages,
    images: &RenderAssets<GpuImage>,
    retired: &hashbrown::HashSet<bevy::asset::AssetId<Image>>,
) -> Result<(), String> {
    let handles: SceneHandles = sources.handles.iter().filter(|(_, handle)| images.get(handle.id()).is_some())
        .map(|(path, handle)| (path.clone(), handle.clone())).collect();
    let slots = sources.slots.iter().filter(|(_, source)| handles.contains_key(&source.path)).cloned().collect();
    let mut current = SceneParticleImages { handles: Arc::new(handles), slots: Arc::new(slots), ..Default::default() };
    let old_handles = Arc::downgrade(&current.handles);
    let mut gpu = ParticleImagesGpu::default();
    gpu.sync_scene(&current, images, false)?;
    let before = gpu.scene_views.len();
    let removed = current.handles.values().filter(|handle| retired.contains(&handle.id())).count();
    Arc::make_mut(&mut current.handles).retain(|_, handle| !retired.contains(&handle.id()));
    gpu.retire_scene_views(&current);
    eprintln!("PARTICLE_SCENE_IMAGE_RETIREMENT before={before} retired={removed} after={} old_snapshot_owners={}",
        gpu.scene_views.len(), old_handles.strong_count());
    Ok(())
}
