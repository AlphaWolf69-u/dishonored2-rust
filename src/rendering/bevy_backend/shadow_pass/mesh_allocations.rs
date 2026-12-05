//! Reuse immutable GPU allocation metadata only across unchanged asset epochs.
use super::*;

struct EntryAllocation {
    allocation: Arc<ShadowMeshAllocation>,
    used_frame: u64,
}

#[derive(Default)]
pub(super) struct MeshAllocationCache {
    /// (slab buffer replacements, free generation) of the allocator when the
    /// entries were last valid. Between consecutive free generations only the
    /// freed meshes can change, so only they are dropped; anything else
    /// (a moved slab, a skipped generation) drops every entry.
    epoch: Option<(u64, u64)>,
    entries: HashMap<AssetId<Mesh>, EntryAllocation>,
    frame: u64,
}

impl MeshAllocationCache {
    pub fn begin_frame(&mut self, allocator: &MeshAllocator) {
        let (generation, freed) = allocator.freed_meshes();
        let epoch = (allocator.slab_buffer_replacements(), generation);
        match self.epoch {
            Some(previous) if previous == epoch => {}
            Some((replacements, previous))
                if replacements == epoch.0 && previous + 1 == generation =>
            {
                for id in freed {
                    self.entries.remove(id);
                }
            }
            _ => self.entries.clear(),
        }
        self.frame = self.frame.wrapping_add(1);
        if self.frame == 0 {
            self.entries.clear();
            self.frame = 1;
        }
        self.epoch = Some(epoch);
    }

    pub fn finish_frame(&mut self, complete: bool) {
        if !complete || self.epoch.is_none() {
            self.entries.clear();
            self.epoch = None;
        } else {
            // Keep exactly this submission's meshes without moving every
            // unchanged allocation between two hash tables each frame.
            self.entries
                .retain(|_, entry| entry.used_frame == self.frame);
        }
    }

    pub fn get(
        &mut self,
        id: AssetId<Mesh>,
        allocator: &MeshAllocator,
        meshes: &RenderAssets<RenderMesh>,
    ) -> Result<&Arc<ShadowMeshAllocation>, String> {
        use bevy::platform::collections::hash_map::Entry;
        match self.entries.entry(id) {
            Entry::Occupied(entry) => {
                let cached = entry.into_mut();
                cached.used_frame = self.frame;
                Ok(&cached.allocation)
            }
            Entry::Vacant(entry) => {
                let allocation = Arc::new(Self::fresh(id, allocator, meshes)?);
                Ok(&entry
                    .insert(EntryAllocation {
                        allocation,
                        used_frame: self.frame,
                    })
                    .allocation)
            }
        }
    }

    fn fresh(
        id: AssetId<Mesh>,
        allocator: &MeshAllocator,
        meshes: &RenderAssets<RenderMesh>,
    ) -> Result<ShadowMeshAllocation, String> {
        let render_mesh = meshes.get(id).ok_or_else(|| {
            format!(
                "native shadow owner Mesh {id:?} has no RenderMesh; refusing an incomplete layer"
            )
        })?;
        let (Some(vertex), Some(index), Some(index_format)) = (
            allocator.mesh_vertex_slice(&id),
            allocator.mesh_index_slice(&id),
            render_mesh.index_format(),
        ) else {
            return Err(format!(
                "native shadow owner Mesh {id:?} has no indexed GPU allocation"
            ));
        };
        Ok(ShadowMeshAllocation {
            layout: render_mesh.layout.clone(),
            layout_key: hash_layout(&render_mesh.layout),
            vertex: vertex.buffer.clone(),
            base_vertex: vertex.range.start as i32,
            index: index.buffer.clone(),
            indices: index.range.clone(),
            index_format,
        })
    }
}
