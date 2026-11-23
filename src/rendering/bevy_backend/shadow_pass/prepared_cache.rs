//! Exact draw-descriptor reuse; uniform and storage contents remain live.
use super::*;
use bevy::platform::collections::HashSet;
use bevy::render::render_resource::{BufferId, TextureViewId};

/// A mesh's vertex and index allocations: (buffer, element range).
type MeshSlices = [Option<(BufferId, core::ops::Range<u32>)>; 2];

fn mesh_slices(allocator: &MeshAllocator, mesh: &AssetId<Mesh>) -> MeshSlices {
    [allocator.mesh_vertex_slice(mesh), allocator.mesh_index_slice(mesh)]
        .map(|slice| slice.map(|slice| (slice.buffer.id(), slice.range)))
}

pub(super) struct PreparedRecordCache {
    geometry_epoch: (u32, u32),
    resource_epoch: (u32, u32),
    ring: BufferId,
    stride: u64,
    depth_32_bits: bool,
    layers: Arc<Vec<ShadowLayer>>,
    uniforms: Vec<ShadowUniformRecord>,
    buffers: Vec<(AssetId<ShaderBuffer>, BufferId, u64)>,
    images: Vec<(AssetId<Image>, TextureViewId)>,
    /// The allocator and mesh assets are written every frame, so their change
    /// ticks move without any geometry change; these are what records use.
    meshes: Vec<(AssetId<Mesh>, MeshSlices)>,
    pub records: Arc<Vec<PreparedShadowRecord>>,
}

impl PreparedRecordCache {
    pub fn new(
        layers: Arc<Vec<ShadowLayer>>,
        geometry_epoch: (u32, u32),
        resource_epoch: (u32, u32),
        ring: BufferId,
        stride: u64,
        depth_32_bits: bool,
        uniforms: &[ShadowUniformRecord],
        records: Arc<Vec<PreparedShadowRecord>>,
        images: &RenderAssets<GpuImage>,
        buffers: &RenderAssets<GpuShaderBuffer>,
        allocator: &MeshAllocator,
    ) -> Option<Self> {
        let mut mesh_ids: HashSet<AssetId<Mesh>> = HashSet::default();
        let mut buffer_ids: HashSet<AssetId<ShaderBuffer>> = HashSet::default();
        let mut image_ids: HashSet<AssetId<Image>> = HashSet::default();
        // Collect resource ownership once per distinct consecutive ID set.
        // The asset views stay immutable throughout this submission.
        let mut last_image = None;
        let mut last_buffers = None;
        for instance in layers.iter().flat_map(|layer| &layer.instances) {
            mesh_ids.insert(instance.mesh.id());
            if let Some(alpha) = &instance.alpha_material {
                let image = alpha.diffuse.id();
                if last_image != Some(image) {
                    image_ids.insert(image);
                    last_image = Some(image);
                }
            }
            let resources = match &instance.per_instance_cb {
                ShadowInstanceConstants::Skinned { palette, .. } => {
                    [Some(palette.id()), None, None]
                }
                ShadowInstanceConstants::World {
                    visible_indices,
                    matrices,
                    ..
                } => [Some(visible_indices.id()), Some(matrices.id()), None],
                ShadowInstanceConstants::WorldVegetation {
                    visible_indices,
                    matrices,
                    winds,
                    ..
                } => [
                    Some(visible_indices.id()),
                    Some(matrices.id()),
                    winds.as_ref().map(Handle::id),
                ],
                ShadowInstanceConstants::Rigid(_)
                | ShadowInstanceConstants::Vegetation(_) => continue,
            };
            if last_buffers != Some(resources) {
                buffer_ids.extend(resources.into_iter().flatten());
                last_buffers = Some(resources);
            }
        }
        Some(Self {
            geometry_epoch,
            resource_epoch,
            ring,
            stride,
            depth_32_bits,
            layers,
            uniforms: uniforms.to_vec(),
            records,
            meshes: mesh_ids
                .into_iter()
                .map(|id| (id, mesh_slices(allocator, &id)))
                .collect(),
            buffers: buffer_ids
                .into_iter()
                .map(|id| {
                    buffers
                        .get(id)
                        .map(|gpu| (id, gpu.buffer.id(), gpu.buffer.size()))
                })
                .collect::<Option<_>>()?,
            images: image_ids
                .into_iter()
                .map(|id| images.get(id).map(|gpu| (id, gpu.texture_view.id())))
                .collect::<Option<_>>()?,
        })
    }

    pub fn matches(
        &mut self,
        layers: &[ShadowLayer],
        geometry_epoch: (u32, u32),
        resource_epoch: (u32, u32),
        ring: BufferId,
        stride: u64,
        depth_32_bits: bool,
        uniforms: &[ShadowUniformRecord],
        images: &RenderAssets<GpuImage>,
        buffers: &RenderAssets<GpuShaderBuffer>,
        allocator: &MeshAllocator,
        meshes: &RenderAssets<RenderMesh>,
    ) -> bool {
        // The per-mesh allocator lookups are the costly test; a moving camera
        // changes the uniforms every frame, so test those first.
        let reason = if self.ring != ring || self.stride != stride || self.depth_32_bits != depth_32_bits {
            Some(1)
        } else if self.uniforms != uniforms {
            Some(2)
        } else if self.layers.len() != layers.len()
            || !self.layers.iter().zip(layers).all(|(a, b)| {
                a.instances.len() == b.instances.len()
                    && a.instances
                        .iter()
                        .zip(&b.instances)
                        .all(|(a, b)| same_descriptor(a, b))
            })
        {
            Some(3)
        } else if self.geometry_epoch != geometry_epoch
            && !self.meshes.iter().all(|(id, slices)| {
                meshes.get(*id).is_some() && mesh_slices(allocator, id) == *slices
            })
        {
            Some(0)
        } else {
            None
        };
        self.geometry_epoch = geometry_epoch;
        if let Some(reason) = reason {
            // Diagnostic: DH2_TRACE_SHADOW_CACHE=1 counts which test missed.
            if std::env::var_os("DH2_TRACE_SHADOW_CACHE").is_some() {
                static MISSES: [std::sync::atomic::AtomicU64; 4] =
                    [const { std::sync::atomic::AtomicU64::new(0) }; 4];
                let count = MISSES[reason].fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if count % 300 == 0 {
                    eprintln!(
                        "DH2_SHADOW_CACHE miss [geometry epoch, ring, uniforms, descriptors] = {:?}",
                        MISSES.each_ref().map(|value| value.load(std::sync::atomic::Ordering::Relaxed))
                    );
                }
            }
            return false;
        }
        if self.resource_epoch != resource_epoch {
            if !self.buffers.iter().all(|(id, buffer, size)| {
                buffers
                    .get(*id)
                    .is_some_and(|gpu| gpu.buffer.id() == *buffer && gpu.buffer.size() == *size)
            }) || !self.images.iter().all(|(id, view)| {
                images
                    .get(*id)
                    .is_some_and(|gpu| gpu.texture_view.id() == *view)
            }) {
                return false;
            }
            self.resource_epoch = resource_epoch;
        }
        true
    }
}

/// CB bytes are uploaded on every frame independently of these descriptors.
/// Preserve the offsets/counts used by CPU bounds validation, and every field
/// which changes pipeline, resources, geometry, scissor or draw order.
fn same_descriptor(a: &ShadowInstance, b: &ShadowInstance) -> bool {
    let ShadowInstance {
        mesh,
        per_instance_cb,
        program,
        alpha_material,
        front_face,
        cull_mode,
        draw_state,
        stencil_reference,
        scissor,
    } = a;
    if mesh != &b.mesh
        || program != &b.program
        || alpha_material != &b.alpha_material
        || front_face != &b.front_face
        || cull_mode != &b.cull_mode
        || draw_state != &b.draw_state
        || stencil_reference != &b.stencil_reference
        || scissor != &b.scissor
    {
        return false;
    }
    use ShadowInstanceConstants::*;
    match (per_instance_cb, &b.per_instance_cb) {
        (Rigid(_), Rigid(_)) | (Vegetation(_), Vegetation(_)) => true,
        (Skinned { palette: a, .. }, Skinned { palette: b, .. }) => a == b,
        (
            World {
                constants: a,
                visible_indices: ai,
                matrices: am,
                instance_count: ac,
            },
            World {
                constants: b,
                visible_indices: bi,
                matrices: bm,
                instance_count: bc,
            },
        ) => ai == bi && am == bm && ac == bc && a[64..68] == b[64..68],
        (
            WorldVegetation {
                constants: a,
                visible_indices: ai,
                matrices: am,
                winds: aw,
                instance_count: ac,
            },
            WorldVegetation {
                constants: b,
                visible_indices: bi,
                matrices: bm,
                winds: bw,
                instance_count: bc,
            },
        ) => ai == bi && am == bm && aw == bw && ac == bc && a[200..208] == b[200..208],
        _ => false,
    }
}

pub(super) fn verify_records(a: &[PreparedShadowRecord], b: &[PreparedShadowRecord]) {
    assert_eq!(a.len(), b.len(), "prepared shadow record count changed");
    for (a, b) in a.iter().zip(b) {
        assert!(
            a.layer == b.layer
                && a.scissor == b.scissor
                && a.pipeline == b.pipeline
                && a.uniform_offset == b.uniform_offset
                && a.instances == b.instances
                && a.allocation.vertex.id() == b.allocation.vertex.id()
                && a.allocation.base_vertex == b.allocation.base_vertex
                && a.allocation.index.id() == b.allocation.index.id()
                && a.allocation.indices == b.allocation.indices
                && a.allocation.index_format == b.allocation.index_format
                && a.resources.as_ref().map(|v| v.id()) == b.resources.as_ref().map(|v| v.id()),
            "retained shadow descriptor differs from fresh preparation"
        );
    }
}

