//! Host memoization of immutable, fully specified caster queries. Raw float
//! words are compared; no camera-motion threshold or elapsed-time assumption.
use crate::tome::shadow_caster::{
    CasterDirection, GlobalShadowCasterHit, GlobalShadowCasterInput,
    ReceiverDepthProjection, ShadowObjectDistanceQuery, ShadowReceiverState,
};
use std::sync::Arc;

pub(super) type CasterResults = Arc<Vec<Vec<GlobalShadowCasterHit>>>;

#[derive(PartialEq, Eq)]
struct ReceiverKey {
    bounds: [[u32; 3]; 2],
    planes: Vec<[u32; 4]>,
    active: Vec<usize>,
}
impl ReceiverKey {
    fn new(input: ShadowReceiverState<'_>) -> Self {
        let ShadowReceiverState {
            bounds,
            planes,
            active_planes,
        } = input;
        Self {
            bounds: bounds.map(|row| row.map(f32::to_bits)),
            planes: planes.iter().map(|row| row.map(f32::to_bits)).collect(),
            active: active_planes.to_vec(),
        }
    }
}
#[derive(PartialEq, Eq)]
struct DepthKey {
    rows: [[u32; 4]; 4],
    transposed: [[u32; 4]; 4],
    mask: Box<[u16; 128 * 128]>,
}
impl DepthKey {
    fn new(input: &ReceiverDepthProjection) -> Self {
        let ReceiverDepthProjection {
            receiver_rows,
            transposed_rows,
            mask,
        } = input;
        Self {
            rows: receiver_rows.map(|row| row.map(f32::to_bits)),
            transposed: transposed_rows.map(|row| row.map(f32::to_bits)),
            mask: mask.clone(),
        }
    }
}
#[derive(PartialEq, Eq)]
pub(super) struct CasterQueryKey {
    source_address: usize,
    source_length: usize,
    source_versions: (u32, u32),
    parsed_tome: usize,
    primary: ReceiverKey,
    cascades: Vec<ReceiverKey>,
    distance: ([u32; 3], [u32; 4]),
    direction: CasterDirection,
    depth: Option<DepthKey>,
    job: u32,
    jobs: u32,
    physical_cascades: Vec<usize>,
}
impl CasterQueryKey {
    /// Snapshot common inputs with job=0; results contain all aligned jobs.
    /// Immutable source/parsed-Tome owners are identified by address and their
    /// Bevy resource change versions, so an in-place source edit invalidates.
    pub(super) fn new(
        input: GlobalShadowCasterInput<'_>,
        source_versions: (u32, u32),
        parsed_tome: usize,
        physical: &[usize],
    ) -> Self {
        let GlobalShadowCasterInput {
            source,
            primary,
            cascades,
            distance,
            direction,
            depth,
            job,
            jobs,
        } = input;
        let ShadowObjectDistanceQuery {
            point,
            scale_squared,
        } = distance;
        Self {
            source_address: source.as_ptr() as usize,
            source_length: source.len(),
            source_versions,
            parsed_tome,
            primary: ReceiverKey::new(primary),
            cascades: cascades.iter().copied().map(ReceiverKey::new).collect(),
            distance: (point.map(f32::to_bits), scale_squared.map(f32::to_bits)),
            direction,
            depth: depth.map(DepthKey::new),
            job,
            jobs,
            physical_cascades: physical.to_vec(),
        }
    }
}
#[derive(Default)]
pub(super) struct CasterQueryCache {
    entry: Option<(CasterQueryKey, CasterResults)>,
    pub(super) hits: u64,
    pub(super) misses: u64,
}
impl CasterQueryCache {
    pub(super) fn get(&mut self, key: &CasterQueryKey) -> Option<CasterResults> {
        if let Some((old, value)) = &self.entry {
            if old == key {
                self.hits += 1;
                return Some(value.clone());
            }
        }
        self.misses += 1;
        None
    }
    // Only successfully gathered/published lists reach this boundary.
    pub(super) fn store(&mut self, key: CasterQueryKey, value: CasterResults) {
        self.entry = Some((key, value));
    }
}

#[derive(Default)]
pub(super) struct ProjectionMaskCache {
    entry: Option<([[u32; 4]; 4], u32, Arc<Vec<u8>>)>,
    pub(super) hits: u64,
    pub(super) misses: u64,
}
impl ProjectionMaskCache {
    pub(super) fn query(
        &mut self,
        rows: [[f32; 4]; 4],
        margin: f32,
        verify: bool,
        compute: impl FnOnce() -> Vec<u8>,
    ) -> Arc<Vec<u8>> {
        let key = rows.map(|row| row.map(f32::to_bits));
        if let Some((old, old_margin, value)) = &self.entry {
            if old == &key && *old_margin == margin.to_bits() {
                self.hits += 1;
                if verify {
                    assert_eq!(
                        value.as_slice(),
                        compute(),
                        "cached world projection mask differs from original query"
                    );
                }
                return value.clone();
            }
        }
        self.misses += 1;
        let value = Arc::new(compute());
        self.entry = Some((key, margin.to_bits(), value.clone()));
        value
    }
}

