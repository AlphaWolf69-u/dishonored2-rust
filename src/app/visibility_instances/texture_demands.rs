//! Immutable Tome/BWM/material/image associations prepared with the scene.
use super::*;

#[derive(Debug)]
struct Group {
    images: std::ops::Range<usize>,
    error: Option<&'static str>,
}

#[derive(Debug, Default)]
pub(crate) struct PreparedTextureDemands {
    groups: Vec<Group>,
    images: Vec<(usize, bool)>,
    /// No group carries an association error; with `slot_bound`, the fold
    /// below cannot fail and takes the unchecked path.
    clean: bool,
    /// One past the largest image slot any group references.
    slot_bound: usize,
}

#[derive(Debug, Default)]
pub(crate) struct TextureDemandScratch {
    maximum: Vec<f32>,
    marks: Vec<u32>,
    touched: Vec<usize>,
    epoch: u32,
    active_count: usize,
    /// bevy_backend: per-chunk scratches of the parallel fold.
    parts: Vec<TextureDemandScratch>,
}

impl TextureDemandScratch {
    pub(crate) fn begin(&mut self, demand_count: usize) {
        self.touched.clear();
        self.active_count = demand_count;
        if self.maximum.len() < demand_count {
            self.maximum.resize(demand_count, f32::NEG_INFINITY);
            self.marks.resize(demand_count, 0);
        }
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.marks.fill(0);
            self.epoch = 1;
        }
    }

    pub(super) fn update(&mut self, slot: usize, area: f32) -> Result<(), String> {
        // `maximum`/`marks` retain their largest level capacity.  Validate
        // against this fold's active image domain, just like the old fresh
        // vector did, so a retired slot still reports the authored error.
        if slot >= self.active_count || slot >= self.maximum.len() || slot >= self.marks.len() {
            return Err("render instance references an unknown material image".into());
        }
        self.update_known(slot, area);
        Ok(())
    }

    /// `update` for a slot already known to be in range.
    #[inline]
    fn update_known(&mut self, slot: usize, area: f32) {
        if self.marks[slot] != self.epoch {
            if area > f32::NEG_INFINITY {
                self.marks[slot] = self.epoch;
                self.maximum[slot] = area;
                self.touched.push(slot);
            }
        } else if area > self.maximum[slot] {
            self.maximum[slot] = area;
        }
    }

    pub(crate) fn flush(&mut self, demands: &[texture::ProjectedAreaDemand]) {
        // The previous dense fold flushed in image-slot order.  Retain that
        // order while publishing only slots whose maximum changed.
        self.touched.sort_unstable();
        for index in 0..self.touched.len() {
            let slot = self.touched[index];
            let area = self.maximum[slot];
            if area >= 0.0 {
                demands[slot].submit(area);
            }
        }
    }
}

impl PreparedTextureDemands {
    pub(crate) fn new(
        mapping: &TomeRenderInstanceMap,
        instances: &[RenderInstance],
        bindings: &HashMap<MaterialHandle, Vec<usize>>,
    ) -> Self {
        let mut result = Self::default();
        for range in &mapping.ranges {
            let start = result.images.len();
            let mut error = None;
            for &index in &mapping.indices[range.clone()] {
                let Some(instance) = instances.get(index) else {
                    error = Some("Tome render-instance mapping exceeds scene render queue");
                    break;
                };
                let slots = bindings
                    .get(&instance.material)
                    .map(Vec::as_slice)
                    .unwrap_or_else(|| instance.diffuse_image_slot.as_slice());
                let zero = mapping.zero_metric_instances.contains(&index);
                result.images.extend(slots.iter().map(|&slot| (slot, zero)));
            }
            result.groups.push(Group {
                images: start..result.images.len(),
                error,
            });
        }
        result.clean = result.groups.iter().all(|group| group.error.is_none());
        result.slot_bound = result.images.iter().map(|&(slot, _)| slot + 1).max().unwrap_or(0);
        result
    }

    pub(crate) fn submit(
        &self,
        indices: &[u32],
        metrics: &[Option<f32>],
        demands: &[texture::ProjectedAreaDemand],
    ) -> Result<usize, String> {
        let mut scratch = TextureDemandScratch::default();
        self.submit_with_scratch(indices, metrics, demands, &mut scratch)
    }

    pub(crate) fn submit_with_scratch(
        &self,
        indices: &[u32],
        metrics: &[Option<f32>],
        demands: &[texture::ProjectedAreaDemand],
        scratch: &mut TextureDemandScratch,
    ) -> Result<usize, String> {
        if indices.len() != metrics.len() {
            return Err("Tome visibility indices and area outputs have different lengths".into());
        }
        scratch.begin(demands.len());
        // bevy_backend: the fold keeps each slot's maximum area, which does
        // not depend on visit order, so large valid folds run as chunks on the
        // compute pool and merge by the same maximum rule. Flush order is
        // still sorted by slot. An out-of-range index keeps the serial fold,
        // whose partial-contribution error behaviour is order dependent.
        const PARALLEL_FOLD: usize = 2048;
        if self.clean
            && self.slot_bound <= scratch.active_count
            && indices.len() >= PARALLEL_FOLD
            && indices.iter().all(|&index| (index as usize) < self.groups.len())
        {
            let chunks = 4;
            let chunk = indices.len().div_ceil(chunks);
            let demand_count = scratch.active_count;
            scratch.parts.resize_with(chunks, Default::default);
            let mut parts = std::mem::take(&mut scratch.parts);
            let counts = bevy::tasks::ComputeTaskPool::get().scope_with_executor(false, None, |scope| {
                for ((indices, metrics), part) in
                    indices.chunks(chunk).zip(metrics.chunks(chunk)).zip(parts.iter_mut())
                {
                    scope.spawn(async move {
                        part.begin(demand_count);
                        let mut submitted = 0usize;
                        for (&index, metric) in indices.iter().zip(metrics) {
                            let Some(metric) = *metric else { continue };
                            let images = &self.images[self.groups[index as usize].images.clone()];
                            for &(slot, zero) in images {
                                part.update_known(slot, if zero { 0.0 } else { metric });
                            }
                            submitted += images.len();
                        }
                        submitted
                    });
                }
            });
            for part in &parts {
                for &slot in &part.touched {
                    scratch.update_known(slot, part.maximum[slot]);
                }
            }
            scratch.parts = parts;
            let total: usize = counts.into_iter().sum();
            scratch.flush(demands);
            return Ok(total);
        }
        if self.clean && self.slot_bound <= scratch.active_count {
            // Same fold as below without per-image Result checks: every slot
            // is inside this fold's active image domain (begin sized the
            // scratch to at least it) and no group carries an error.
            let mut submitted = 0;
            let result = (|| {
                for (&index, metric) in indices.iter().zip(metrics) {
                    let group = self
                        .groups
                        .get(index as usize)
                        .ok_or("visible Tome index exceeds render-instance mapping")?;
                    let Some(metric) = *metric else {
                        continue;
                    };
                    let images = &self.images[group.images.clone()];
                    for &(slot, zero) in images {
                        scratch.update_known(slot, if zero { 0.0 } else { metric });
                    }
                    submitted += images.len();
                }
                Ok(submitted)
            })();
            scratch.flush(demands);
            return result;
        }
        let result = (|| {
            let mut submitted = 0;
            for (&index, metric) in indices.iter().zip(metrics) {
                let group = self
                    .groups
                    .get(index as usize)
                    .ok_or("visible Tome index exceeds render-instance mapping")?;
                let Some(metric) = metric else {
                    continue;
                };
                for &(slot, zero) in &self.images[group.images.clone()] {
                    let area = if zero { 0.0 } else { *metric };
                    scratch.update(slot, area)?;
                    submitted += 1;
                }
                if let Some(error) = group.error {
                    return Err(error.into());
                }
            }
            Ok(submitted)
        })();
        // As in the reference consumer, an invalid later association retains
        // all contributions made before it, including a partial material list.
        scratch.flush(demands);
        result
    }

    pub(crate) fn verify(
        &self,
        mapping: &TomeRenderInstanceMap,
        indices: &[u32],
        metrics: &[Option<f32>],
        instances: &[RenderInstance],
        bindings: &HashMap<MaterialHandle, Vec<usize>>,
        image_count: usize,
    ) {
        let actual: Vec<_> = (0..image_count)
            .map(|_| texture::ProjectedAreaDemand::default())
            .collect();
        let expected: Vec<_> = (0..image_count)
            .map(|_| texture::ProjectedAreaDemand::default())
            .collect();
        assert_eq!(
            self.submit(indices, metrics, &actual),
            mapping
                .submit_material_texture_demands(indices, metrics, instances, &expected, bindings),
            "prepared image associations changed submission count or error"
        );
        for (slot, (actual, expected)) in actual.iter().zip(&expected).enumerate() {
            assert_eq!(
                actual.area().to_bits(),
                expected.area().to_bits(),
                "prepared image association changed area at image {slot}"
            );
        }
    }
}

