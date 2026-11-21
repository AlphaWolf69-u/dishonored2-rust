//! Triangle index over the level's static collision decoded from the game's
//! authored Havok physics world, with owner activation for collected pickups.
//! Coordinates are Bevy Y-up metres; the player queries it through
//! `player::character_proxy::PlayerWorld`.
use super::collision_filter::{filter_info, layer, QueryFilter};
use crate::entities::physics_material::PhysicsMaterial;
use bevy_math::Vec3;
use std::{collections::HashMap, sync::{Arc, OnceLock, atomic::{AtomicU64, Ordering::Relaxed}}};

/// `material` value of a triangle whose physics material is not resolved.
pub const NO_MATERIAL: u32 = u32::MAX;

const CELL: f32 = 4.0;

#[derive(Clone, Copy)]
struct Triangle {
    a: Vec3,
    b: Vec3,
    c: Vec3,
    min: Vec3,
    max: Vec3,
    owner: u32,
    material: u32,
    /// The arkCollisionFilterInfo word of the triangle's body and shape key.
    filter: u32,
    /// The other half of the compressed-mesh quad this triangle belongs
    /// to, or u32::MAX.
    partner: u32,
}

/// The immutable level map: triangles, their broad phase and materials.
/// Shared (`CollisionWorld::map`) with readers on other threads, such as the
/// renderer's Havok particle collisions.
#[derive(Clone)]
pub struct CollisionMap {
    triangles: Vec<Triangle>,
    index: TriangleIndex,
    materials: Vec<PhysicsMaterial>,
}

type TriangleCells = [(i32, i32, i32); 2];

/// A transient key union for particle broadphase cells. The FX pool
/// reuses it across its sequential static passes.
#[derive(Default)]
pub(crate) struct TriangleOrder {
    words: Vec<u64>,
    populated: Vec<u64>,
}

impl TriangleOrder {
    fn try_order(&mut self, limit: usize, keys: &mut Vec<usize>) -> bool {
        let words = limit.div_ceil(64);
        let groups = words.div_ceil(64);
        // Walking every summary word would cost more than sorting a short
        // candidate list. Both paths emit the same ascending unique keys.
        if keys.len() < groups {
            return false;
        }
        self.words.resize(words, 0);
        self.populated.resize(groups, 0);
        for &key in keys.iter() {
            let word = key / 64;
            let entry = &mut self.words[word];
            if *entry == 0 {
                self.populated[word / 64] |= 1 << (word % 64);
            }
            *entry |= 1 << (key % 64);
        }

        keys.clear();
        for (group, bits) in self.populated.iter_mut().enumerate() {
            let mut occupied = std::mem::take(bits);
            while occupied != 0 {
                let word = group * 64 + occupied.trailing_zeros() as usize;
                occupied &= occupied - 1;
                let mut packed = std::mem::take(&mut self.words[word]);
                while packed != 0 {
                    keys.push(word * 64 + packed.trailing_zeros() as usize);
                    packed &= packed - 1;
                }
            }
        }
        true
    }

    fn capacity_bytes(&self) -> usize {
        (self.words.capacity() + self.populated.capacity()) * std::mem::size_of::<u64>()
    }
}


/// A batch borrows one immutable map. Consecutive particle queries can share
/// its sorted coarse candidates while retaining their own precise overlap.
pub(crate) struct TriangleBatch<'a, 's> {
    map: &'a CollisionMap,
    found: &'s mut Vec<usize>,
    order: &'s mut TriangleOrder,
    last_cells: Option<TriangleCells>,
    observation: Option<&'static TriangleObservation>,
    verification: Vec<usize>,
    queries: u64,
    adjacent: u64,
    gathers: u64,
    cycles: u64,
    raw_keys: u64,
    sorted_keys: u64,
    bitmap_gathers: u64,
    pass_started: Option<u64>,
    compared: u64,
    mismatches: u64,
}

#[derive(Copy, Clone, PartialEq, Eq)]
enum TriangleMode {
    Legacy,
    Current,
    Verify,
    Bitmap,
    VerifyBitmap,
}

struct TriangleObservation {
    mode: TriangleMode,
    queries: AtomicU64,
    adjacent: AtomicU64,
    gathers: AtomicU64,
    cycles: AtomicU64,
    raw_keys: AtomicU64,
    sorted_keys: AtomicU64,
    bitmap_gathers: AtomicU64,
    peak_scratch_bytes: AtomicU64,
    pass_cycles: AtomicU64,
    compared: AtomicU64,
    mismatches: AtomicU64,
}

fn triangle_observation() -> Option<&'static TriangleObservation> {
    static OBSERVATION: OnceLock<Option<TriangleObservation>> = OnceLock::new();
    OBSERVATION.get_or_init(|| {
        let mode = match std::env::var("DH2_DEBUG_PARTICLE_TRIANGLE_BATCH").as_deref() {
            Ok("legacy") => TriangleMode::Legacy,
            Ok("current") => TriangleMode::Current,
            Ok("verify") => TriangleMode::Verify,
            Ok("bitmap") => TriangleMode::Bitmap,
            Ok("verify-bitmap") => TriangleMode::VerifyBitmap,
            _ => return None,
        };
        Some(TriangleObservation {
            mode, queries: AtomicU64::new(0), adjacent: AtomicU64::new(0),
            gathers: AtomicU64::new(0), cycles: AtomicU64::new(0), compared: AtomicU64::new(0),
            raw_keys: AtomicU64::new(0), sorted_keys: AtomicU64::new(0), pass_cycles: AtomicU64::new(0),
            bitmap_gathers: AtomicU64::new(0), peak_scratch_bytes: AtomicU64::new(0),
            mismatches: AtomicU64::new(0),
        })
    }).as_ref()
}

#[cfg(feature = "game")]
pub(crate) fn report_triangle_batches(phase: &str) {
    let Some(o) = triangle_observation() else { return; };
    let mode = match o.mode {
        TriangleMode::Legacy => "legacy",
        TriangleMode::Current => "current",
        TriangleMode::Verify => "verify",
        TriangleMode::Bitmap => "bitmap",
        TriangleMode::VerifyBitmap => "verify-bitmap",
    };
    eprintln!(
        "PARTICLE_TRIANGLE_BATCH phase={phase} mode={mode} queries={} adjacent={} gathers={} cycles={} raw_keys={} sorted_keys={} pass_cycles={} bitmap_gathers={} peak_scratch_bytes={} compared={} mismatches={}",
        o.queries.load(Relaxed), o.adjacent.load(Relaxed), o.gathers.load(Relaxed),
        o.cycles.load(Relaxed), o.raw_keys.load(Relaxed), o.sorted_keys.load(Relaxed),
        o.pass_cycles.load(Relaxed), o.bitmap_gathers.load(Relaxed), o.peak_scratch_bytes.load(Relaxed),
        o.compared.load(Relaxed), o.mismatches.load(Relaxed),
    );
}

impl Drop for TriangleBatch<'_, '_> {
    fn drop(&mut self) {
        if let Some(o) = self.observation {
            if let Some(start) = self.pass_started {
                let end = crate::loading::thread_cycles().unwrap_or(start);
                o.pass_cycles.fetch_add(end.saturating_sub(start), Relaxed);
            }
            o.queries.fetch_add(self.queries, Relaxed);
            o.adjacent.fetch_add(self.adjacent, Relaxed);
            o.gathers.fetch_add(self.gathers, Relaxed);
            o.cycles.fetch_add(self.cycles, Relaxed);
            o.raw_keys.fetch_add(self.raw_keys, Relaxed);
            o.sorted_keys.fetch_add(self.sorted_keys, Relaxed);
            o.bitmap_gathers.fetch_add(self.bitmap_gathers, Relaxed);
            let scratch_bytes = self.found.capacity() * std::mem::size_of::<usize>()
                + self.order.capacity_bytes();
            o.peak_scratch_bytes.fetch_max(scratch_bytes as u64, Relaxed);
            o.compared.fetch_add(self.compared, Relaxed);
            o.mismatches.fetch_add(self.mismatches, Relaxed);
        }
    }
}

pub struct CollisionWorld {
    map: Arc<CollisionMap>,
    /// Component-owned collision, updated independently of the immutable map.
    component_triangles: Vec<Option<Triangle>>,
    component_generations: Vec<u32>,
    component_owners: Vec<Option<u32>>,
    component_index: ExpandedIndex,
    free_component_boxes: Vec<(usize, u32)>,
    owner_ids: HashMap<Arc<str>, Vec<u32>>,
    owner_names: Vec<Option<Arc<str>>>,
    owner_active: Vec<bool>,
    placed_owner_snapshot: std::sync::OnceLock<Arc<[bool]>>,
    ///Host compatibility: actual native rigid admission permanently replaces
    ///the corresponding immutable placed snapshot. Death never resurrects it.
    placed_owner_count: usize,
    physics_owned: Box<[u64]>,
    /// Placed bodies normally occupy one contiguous triangle run. Keep one
    /// compact locator per owner; arbitrary interleaved inputs retain a scan.
    owner_spans: Vec<OwnerSpan>,
}

#[derive(Clone, Copy, Default)]
enum OwnerSpan {
    #[default]
    Empty,
    Contiguous { start: u32, end: u32 },
    Scattered,
}

/// Host broad phase replacing Havok's compressed-mesh tree. Once built, its
/// lists are immutable: pack them without changing triangle/query order.
#[derive(Clone)]
enum TriangleIndex {
    Packed {
        cells: hashbrown::HashMap<(i32, i32, i32), std::ops::Range<usize>>,
        indices: Box<[u32]>,
        large: Box<[u32]>,
    },
    /// Same-build memory/CPU comparison; never selected during normal play.
    Expanded(ExpandedIndex),
}

/// A component-owned fake interaction body. Handles are valid until removal.
#[derive(Clone, Copy, Debug)]
pub struct ComponentBox { first: usize, owner: u32, generation: u32 }

#[derive(Clone, Default)]
struct ExpandedIndex {
    /// foldhash (hashbrown's default): looked up per cell of every query.
    cells: hashbrown::HashMap<(i32, i32, i32), Vec<usize>>,
    large: Vec<usize>,
}

impl CollisionWorld {
    fn triangle(&self, index: usize) -> Option<Triangle> {
        if index < self.map.triangles.len() { self.map.triangles.get(index).copied() }
        else { self.component_triangles.get(index - self.map.triangles.len()).copied().flatten() }
    }

    /// 14077af40 creates the fake interaction box; 14077be20 publishes its
    /// transformed pose and 14077b610 removes it on component stop.
    pub fn add_interaction_box(&mut self, entity: &str, corners: [Vec3; 8]) -> ComponentBox {
        let (first, owner) = self.free_component_boxes.pop().unwrap_or_else(|| {
            let first = self.component_triangles.len();
            self.component_triangles.resize(first + 12, None);
            self.component_generations.push(0);
            self.component_owners.push(None);
            let owner = self.owner_active.len() as u32;
            self.owner_active.push(false);
            self.owner_names.push(None);
            (first, owner)
        });
        self.owner_active[owner as usize] = true;
        self.component_owners[first / 12] = Some(owner);
        let name = self.owner_ids.get_key_value(entity).map(|(name, _)| name.clone())
            .unwrap_or_else(|| Arc::<str>::from(entity));
        self.owner_names[owner as usize] = Some(name.clone());
        self.owner_ids.entry(name).or_default().push(owner);
        let handle = ComponentBox { first, owner, generation: self.component_generations[first / 12] };
        self.update_interaction_box(handle, corners);
        handle
    }

    pub fn update_interaction_box(&mut self, handle: ComponentBox, corners: [Vec3; 8]) {
        if self.component_generations.get(handle.first / 12).copied() != Some(handle.generation)
            || self.component_owners.get(handle.first / 12).copied().flatten() != Some(handle.owner) { return; }
        const FACES: [[usize; 3]; 12] = [
            [0, 3, 1], [0, 2, 3], [4, 5, 7], [4, 7, 6],
            [0, 1, 5], [0, 5, 4], [2, 6, 7], [2, 7, 3],
            [0, 4, 6], [0, 6, 2], [1, 3, 7], [1, 7, 5],
        ];
        for (face, points) in FACES.into_iter().enumerate() {
            let local = handle.first + face;
            let index = self.map.triangles.len() + local;
            if let Some(old) = self.component_triangles[local] {
                unindex_component(&mut self.component_index, index, old.min, old.max);
            }
            let [a, b, c] = points.map(|i| corners[i]);
            let triangle = Triangle {
                a, b, c, min: a.min(b).min(c), max: a.max(b).max(c), owner: handle.owner,
                material: NO_MATERIAL,
                filter: crate::gameplay::collision_filter::filter_info(crate::gameplay::collision_filter::layer::INTERACTABLE) & !0x800,
                partner: u32::MAX,
            };
            self.component_triangles[local] = Some(triangle);
            index_component(&mut self.component_index, index, triangle.min, triangle.max);
        }
    }

    pub fn remove_interaction_box(&mut self, handle: ComponentBox) {
        if self.component_generations.get(handle.first / 12).copied() != Some(handle.generation)
            || self.component_owners.get(handle.first / 12).copied().flatten() != Some(handle.owner) { return; }
        for local in handle.first..handle.first + 12 {
            if let Some(old) = self.component_triangles[local].take() {
                unindex_component(&mut self.component_index, self.map.triangles.len() + local, old.min, old.max);
            }
        }
        self.owner_active[handle.owner as usize] = false;
        self.component_owners[handle.first / 12] = None;
        self.component_generations[handle.first / 12] = handle.generation.wrapping_add(1);
        if let Some(name) = self.owner_names[handle.owner as usize].take() {
            if let Some(indices) = self.owner_ids.get_mut(name.as_ref()) {
                indices.retain(|&owner| owner != handle.owner);
                if indices.is_empty() { self.owner_ids.remove(name.as_ref()); }
            }
        }
        self.free_component_boxes.push((handle.first, handle.owner));
    }
    pub fn new(source: impl IntoIterator<Item = [Vec3; 3]>) -> Self {
        Self::with_owned(
            source.into_iter().map(|triangle| (triangle, u32::MAX)),
            Vec::new(),
        )
    }

    /// Synthetic geometry (probes, tests) takes the WORLD_LOW layer's word.
    pub fn with_owned(
        source: impl IntoIterator<Item = ([Vec3; 3], u32)>,
        owners: Vec<String>,
    ) -> Self {
        Self::with_materials(
            source
                .into_iter()
                .map(|(triangle, owner)| (triangle, owner, NO_MATERIAL, filter_info(layer::WORLD_LOW))),
            owners,
            Vec::new(),
        )
    }

    /// Triangles carry an owner, an index into `materials` (or
    /// `NO_MATERIAL`; see `physics_material`) and their filter word.
    pub fn with_materials(
        source: impl IntoIterator<Item = ([Vec3; 3], u32, u32, u32)>,
        owners: Vec<String>,
        materials: Vec<PhysicsMaterial>,
    ) -> Self {
        Self::with_materials_until(source, owners, materials, || false)
            .expect("uncancelled collision construction")
    }

    pub(crate) fn with_materials_until(
        source: impl IntoIterator<Item = ([Vec3; 3], u32, u32, u32)>,
        owners: Vec<String>,
        materials: Vec<PhysicsMaterial>,
        cancelled: impl Fn() -> bool,
    ) -> std::io::Result<Self> {
        Self::with_quads_until(
            source.into_iter().map(|(triangle, owner, material, filter)| (triangle, owner, material, filter, false)),
            owners,
            materials,
            cancelled,
        )
    }

    /// As `with_materials`; the last flag marks the (a, c, d) half of a
    /// quad whose (a, b, c) half is the previous item.
    pub fn with_quads(
        source: impl IntoIterator<Item = ([Vec3; 3], u32, u32, u32, bool)>,
        owners: Vec<String>,
        materials: Vec<PhysicsMaterial>,
    ) -> Self {
        Self::with_quads_until(source, owners, materials, || false)
            .expect("uncancelled collision construction")
    }

    pub(crate) fn with_quads_until(
        source: impl IntoIterator<Item = ([Vec3; 3], u32, u32, u32, bool)>,
        owners: Vec<String>,
        materials: Vec<PhysicsMaterial>,
        cancelled: impl Fn() -> bool,
    ) -> std::io::Result<Self> {
        let check_cancelled = || {
            if cancelled() {
                Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "collision index construction cancelled"))
            } else {
                Ok(())
            }
        };
        check_cancelled()?;
        let mut owner_ids = HashMap::<Arc<str>, Vec<u32>>::new();
        let mut owner_names = Vec::with_capacity(owners.len());
        for (index, id) in owners.into_iter().enumerate() {
            let name = owner_ids.get_key_value(id.as_str()).map(|(name, _)| name.clone())
                .unwrap_or_else(|| Arc::<str>::from(id));
            owner_ids.entry(name.clone()).or_default().push(index as u32);
            owner_names.push(Some(name));
        }
        let owner_count = owner_names.len();
        let mut build_index = ExpandedIndex::default();
        let mut world = CollisionMap {
            triangles: Vec::new(),
            index: TriangleIndex::Expanded(ExpandedIndex::default()),
            materials,
        };
        let mut owner_spans = vec![OwnerSpan::Empty; owner_count];
        let mut previous = None;
        for (source_index, ([a, b, c], owner, material, filter, quad_second)) in source.into_iter().enumerate() {
            if source_index % 4096 == 0 { check_cancelled()?; }
            let first: Option<u32> = previous.take();
            if owner != u32::MAX && owner as usize >= owner_count {
                continue;
            }
            if (b - a).cross(c - a).length_squared() < 1e-10 {
                continue;
            }
            let partner = match first {
                Some(first) if quad_second => {
                    world.triangles[first as usize].partner = world.triangles.len() as u32;
                    first
                }
                _ => u32::MAX,
            };
            previous = Some(world.triangles.len() as u32);
            let min = a.min(b).min(c);
            let max = a.max(b).max(c);
            let index = world.triangles.len();
            if let Some(span) = owner_spans.get_mut(owner as usize) {
                let index = u32::try_from(index).map_err(|_| std::io::Error::other("collision shape key exceeds u32"))?;
                let end = index.checked_add(1).ok_or_else(|| std::io::Error::other("collision shape key exceeds u32"))?;
                *span = match *span {
                    OwnerSpan::Empty => OwnerSpan::Contiguous { start: index, end },
                    OwnerSpan::Contiguous { start, end: previous } if previous == index => OwnerSpan::Contiguous { start, end },
                    _ => OwnerSpan::Scattered,
                };
            }
            world.triangles.push(Triangle {
                a,
                b,
                c,
                min,
                max,
                owner,
                material: if (material as usize) < world.materials.len() {
                    material
                } else {
                    NO_MATERIAL
                },
                filter,
                partner,
            });
            let low = cell(min);
            let high = cell(max);
            let cells = (high.0 - low.0 + 1) as i64
                * (high.1 - low.1 + 1) as i64
                * (high.2 - low.2 + 1) as i64;
            if cells > 4096 {
                // Triangle IDs are also the public u32 physics shape keys.
                build_index.large.push(index);
                continue;
            }
            for x in low.0..=high.0 {
                for y in low.1..=high.1 {
                    for z in low.2..=high.2 {
                        build_index.cells.entry((x, y, z)).or_default().push(index);
                    }
                }
            }
        }
        check_cancelled()?;
        let expanded_bytes = world.triangles.capacity() * std::mem::size_of::<Triangle>()
            + build_index.large.capacity() * std::mem::size_of::<usize>()
            + build_index.cells.values().map(|v| v.capacity() * std::mem::size_of::<usize>()).sum::<usize>()
            + build_index.cells.capacity() * std::mem::size_of::<((i32, i32, i32), Vec<usize>)>();
        if std::env::var("DH2_DEBUG_COLLISION_EXPANDED").as_deref() == Ok("1") {
            world.index = TriangleIndex::Expanded(build_index);
        } else {
            let count: usize = build_index.cells.values().map(Vec::len).sum();
            let mut indices = Vec::with_capacity(count);
            let mut cells = hashbrown::HashMap::with_capacity(build_index.cells.len());
            for (cell_index, (cell, list)) in build_index.cells.into_iter().enumerate() {
                if cell_index % 4096 == 0 { check_cancelled()?; }
                let start = indices.len();
                indices.extend(list.into_iter().map(|id| u32::try_from(id).expect("collision shape key exceeds u32")));
                cells.insert(cell, start..indices.len());
            }
            let large = build_index.large.into_iter().map(|id| u32::try_from(id).expect("collision shape key exceeds u32")).collect();
            world.triangles.shrink_to_fit();
            world.index = TriangleIndex::Packed { cells, indices: indices.into_boxed_slice(), large };
        }
        if std::env::var("DH2_DEBUG_LOAD_TIMING").as_deref() == Ok("1") {
            let bytes = match &world.index {
                TriangleIndex::Expanded(_) => expanded_bytes,
                TriangleIndex::Packed { cells, indices, large } => {
                    world.triangles.capacity() * std::mem::size_of::<Triangle>()
                        + (indices.len() + large.len()) * std::mem::size_of::<u32>()
                        + cells.capacity() * std::mem::size_of::<((i32, i32, i32), std::ops::Range<usize>)>()
                }
            };
            println!("MEMORY collision index: bytes={bytes} expanded_bytes={expanded_bytes} triangles={} cells={}", world.triangles.len(), match &world.index {
                TriangleIndex::Packed { cells, .. } => cells.len(), TriangleIndex::Expanded(index) => index.cells.len(),
            });
        }
        Ok(Self {
            map: Arc::new(world),
            component_triangles: Vec::new(),
            component_generations: Vec::new(),
            component_owners: Vec::new(),
            component_index: ExpandedIndex::default(),
            free_component_boxes: Vec::new(),
            owner_ids,
            owner_names,
            owner_active: vec![true; owner_count],
            placed_owner_snapshot: Default::default(),
            placed_owner_count: owner_count,
            physics_owned: vec![0;owner_count.div_ceil(64)].into_boxed_slice(),
            owner_spans,
        })
    }

    /// The shared level map and the owners currently active.
    pub fn map(&self) -> (Arc<CollisionMap>, Arc<[bool]>) {
        let active = self.placed_owner_snapshot
            .get_or_init(|| Arc::from(&self.owner_active[..self.placed_owner_count]));
        (self.map.clone(), active.clone())
    }

    pub fn set_owner_active(&mut self, id: &str, active: bool) -> bool {
        let Some(indices) = self.owner_ids.get(id) else {
            return false;
        };
        for &index in indices {
            let index = index as usize;
            if self.owner_active[index] == active {
                continue;
            }
            self.owner_active[index] = active;
            if index < self.placed_owner_count {
                self.placed_owner_snapshot.take();
            }
        }
        true
    }

    /// Project the canonical body's c87640 AND-mask into its existing static
    /// navigation geometry. 81a5f0 material overrides only clear bits, so the
    /// same mask commutes with the already-decoded primary/ExtraHD leaf filters.
    /// This retains geometry, materials and owner identity; it does not create
    /// another collider or disable unrelated component-owned interaction boxes.
    pub(crate) fn mask_placed_owner_filter(&mut self, id: &str, mask: u32) -> bool {
        let Some(owners) = self.owner_ids.get(id) else { return false; };
        // Level preparation masks before the map is shared; a later call
        // copies it rather than changing what readers already hold.
        let map = Arc::make_mut(&mut self.map);
        for &owner in owners {
            match self.owner_spans.get(owner as usize).copied().unwrap_or_default() {
                OwnerSpan::Empty => {},
                OwnerSpan::Contiguous { start, end } => {
                    for triangle in &mut map.triangles[start as usize..end as usize] { triangle.filter &= mask; }
                },
                OwnerSpan::Scattered => {
                    for triangle in &mut map.triangles {
                        if triangle.owner == owner { triangle.filter &= mask; }
                    }
                },
            }
        }
        true
    }

    pub fn triangle_count(&self) -> usize {
        self.map.triangles.len()
    }

    #[cfg(feature = "game")]
    pub(crate) fn preparation_signature(&self) -> u32 {
        let mut crc = flate2::Crc::new();
        for triangle in &self.map.triangles {
            let mut bytes = [0; 72];
            let words = [triangle.a, triangle.b, triangle.c, triangle.min, triangle.max]
                .into_iter()
                .flat_map(|point| point.to_array().map(f32::to_bits))
                .chain([triangle.owner, triangle.material, triangle.filter]);
            for (target, word) in bytes.chunks_exact_mut(4).zip(words) {
                target.copy_from_slice(&word.to_le_bytes());
            }
            crc.update(&bytes);
        }
        crc.sum()
    }

    pub fn large_triangle_count(&self) -> usize {
        match &self.map.index {
            TriangleIndex::Packed { large, .. } => large.len(),
            TriangleIndex::Expanded(index) => index.large.len(),
        }
    }

    pub fn nearby_triangle_count(&self, point: Vec3, radius: f32) -> usize {
        self.candidates(point - Vec3::splat(radius), point + Vec3::splat(radius), QueryFilter::ALL)
            .len()
    }

    /// First hit distance along a finite segment, testing both triangle sides
    /// of every layer.
    pub fn first_hit(&self, start: Vec3, end: Vec3) -> Option<f32> {
        self.first_hit_details(start, end, QueryFilter::ALL).map(|hit| hit.0)
    }

    /// A triangle's filter word (the key `triangles_in` reports).
    pub fn collision_filter(&self, triangle: u32) -> Option<u32> {
        self.triangle(triangle as usize).map(|t| t.filter)
    }

    /// The arkPhysicsMaterial the game resolves for a triangle (FUN_1400922d0
    /// + FUN_140092c10), keyed by the index `triangles_in` and
    /// `first_hit_details` report. `None` where the material is not decoded
    /// (placed-model colliders, unresolved codec paths).
    pub fn physics_material(&self, triangle: u32) -> Option<&PhysicsMaterial> {
        let material = self.triangle(triangle as usize)?.material;
        self.map.materials.get(material as usize)
    }

    /// 77af40 keeps ca65f0's body material ID 0 on interaction boxes.
    /// Map triangles use their decoded material slot instead.
    pub(crate) fn interaction_box_material_id(&self, triangle: u32) -> Option<u16> {
        let slot = (triangle as usize).checked_sub(self.map.triangles.len())?;
        self.component_triangles.get(slot)?.as_ref().map(|_| 0)
    }

    /// Nearest hit used by first_hit: (distance, triangle index, owner,
    /// vertices). The index is the key `triangles_in` reports.
    pub fn first_hit_details(&self, start: Vec3, end: Vec3, filter: QueryFilter) -> Option<(f32, u32, u32, [Vec3; 3])> {
        self.first_hit_details_where(start, end, filter, |_| true)
    }

    /// Keep the verified triangle ray while excluding owners replaced by
    /// their actual movable bodies in the canonical physics world.
    pub(crate) fn first_hit_details_where(&self, start: Vec3, end: Vec3, filter: QueryFilter,
        mut accepts_owner: impl FnMut(u32) -> bool) -> Option<(f32, u32, u32, [Vec3; 3])> {
        let segment = end - start;
        let length = segment.length();
        if length <= 1e-5 {
            return None;
        }
        let direction = segment / length;
        self.candidates(start.min(end), start.max(end), filter)
            .into_iter()
            .filter_map(|index| {
                let triangle = self.triangle(index)?;
                if !accepts_owner(triangle.owner) { return None; }
                let distance = segment_triangle_hit(start, direction, triangle)?;
                (distance > 0.001 && distance < length).then_some((
                    distance,
                    index as u32,
                    triangle.owner,
                    [triangle.a, triangle.b, triangle.c],
                ))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    ///Mark only existing immutable placed-owner indices. Runtime interaction
    ///box slots have their own generations and are outside this admission map.
    pub(crate) fn mark_physics_owned(&mut self,entity:&str){
        if let Some(owners)=self.owner_ids.get(entity){
            for &owner in owners{
                if (owner as usize)<self.placed_owner_count{
                    self.physics_owned[owner as usize/64]|=1u64<<(owner&63);
                }
            }
        }
    }
    pub(crate) fn physics_owns_placed_owner(&self,owner:u32)->bool{
        (owner as usize)<self.placed_owner_count
            &&self.physics_owned[owner as usize/64]>>(owner&63)&1!=0
    }

    pub fn owner_name(&self, owner: u32) -> Option<&str> {
        self.owner_names.get(owner as usize).and_then(Option::as_deref)
    }

    /// Active triangles `filter` accepts whose bounds overlap `min..max`:
    /// (index, vertices, owner), owner `u32::MAX` for level geometry.
    pub fn triangles_in(&self, min: Vec3, max: Vec3, filter: QueryFilter) -> Vec<(u32, [Vec3; 3], u32)> {
        self.candidates(min, max, filter)
            .into_iter()
            .map(|index| {
                let t = self.triangle(index).expect("indexed collision triangle");
                (index as u32, [t.a, t.b, t.c], t.owner)
            })
            .collect()
    }

    /// Reuse the broad-phase and triangle buffers across repeated sensor casts.
    pub fn triangles_in_reuse(&self, min: Vec3, max: Vec3, filter: QueryFilter,
        candidates: &mut Vec<usize>, triangles: &mut Vec<(u32, [Vec3; 3], u32)>) {
        self.candidates_into(min, max, filter, candidates);
        triangles.clear();
        triangles.extend(candidates.iter().map(|&index| {
            let t = self.triangle(index).expect("indexed collision triangle");
            (index as u32, [t.a, t.b, t.c], t.owner)
        }));
    }

    /// Matching triangle indices in ascending order, so results never depend
    /// on hash order (first_hit_details keeps the first of equal distances).
    fn candidates(&self, min: Vec3, max: Vec3, filter: QueryFilter) -> Vec<usize> {
        let mut found = Vec::new();
        self.candidates_into(min, max, filter, &mut found);
        found
    }

    fn candidates_into(&self, min: Vec3, max: Vec3, filter: QueryFilter, found: &mut Vec<usize>) {
        static TIMING: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
        let started = (*TIMING.get_or_init(|| std::env::var("DH2_DEBUG_COLLISION_TIMING").as_deref() == Ok("1")))
            .then(std::time::Instant::now);
        let low = cell(min);
        let high = cell(max);
        found.clear();
        self.map.cells_into(low, high, found);
        // Fake interactable bodies have their own mutable broad phase. Most
        // player/world queries reject this layer and avoid touching it.
        if filter.accepts(crate::gameplay::collision_filter::filter_info(crate::gameplay::collision_filter::layer::INTERACTABLE) & !0x800) {
            found.extend(self.component_index.large.iter().copied());
            for x in low.0..=high.0 {
                for y in low.1..=high.1 {
                    for z in low.2..=high.2 {
                        if let Some(indices) = self.component_index.cells.get(&(x, y, z)) {
                            found.extend(indices.iter().copied());
                        }
                    }
                }
            }
        }
        found.retain(|&index| {
            let Some(triangle) = self.triangle(index) else { return false };
            (triangle.owner == u32::MAX || self.owner_active[triangle.owner as usize])
                && filter.accepts(triangle.filter)
                && (0..3).all(|axis| {
                    triangle.min[axis] <= max[axis] && triangle.max[axis] >= min[axis]
                })
        });
        found.sort_unstable();
        found.dedup();
        if let Some(started) = started {
            thread_local! {
                static COST: std::cell::Cell<(u64, u128, u64)> = const { std::cell::Cell::new((0, 0, 0)) };
            }
            let elapsed = started.elapsed().as_nanos();
            COST.with(|cost| {
                let (calls, ns, hits) = cost.get();
                let next = (calls + 1, ns + elapsed, hits + found.len() as u64);
                cost.set(next);
                if next.0 % 512 == 0 {
                    println!("PERF collision candidates: calls={} ns={} candidates={}", next.0, next.1, next.2);
                }
            });
        }
    }

    /// Highest walkable surface below/within one step above the proposed feet.
    pub fn floor_at(&self, feet: Vec3, step_up: f32, down: f32) -> Option<f32> {
        let min = feet + Vec3::new(-0.02, -down, -0.02);
        let max = feet + Vec3::new(0.02, step_up, 0.02);
        let mut best: Option<f32> = None;
        for index in self.candidates(min, max, QueryFilter::ALL) {
            let triangle = self.triangle(index).expect("indexed collision triangle");
            let normal = (triangle.b - triangle.a)
                .cross(triangle.c - triangle.a)
                .normalize_or_zero();
            if normal.y.abs() < 65.0_f32.to_radians().cos() {
                continue;
            }
            let Some(height) = vertical_intersection(feet.x, feet.z, triangle) else {
                continue;
            };
            if height < feet.y - down || height > feet.y + step_up {
                continue;
            }
            best = Some(best.map_or(height, |previous| previous.max(height)));
        }
        best
    }
}

fn index_component(index: &mut ExpandedIndex, id: usize, min: Vec3, max: Vec3) {
    let low = cell(min);
    let high = cell(max);
    let count = (high.0 - low.0 + 1) as i64 * (high.1 - low.1 + 1) as i64 * (high.2 - low.2 + 1) as i64;
    if count > 4096 { index.large.push(id); return; }
    for x in low.0..=high.0 {
        for y in low.1..=high.1 {
            for z in low.2..=high.2 { index.cells.entry((x, y, z)).or_default().push(id); }
        }
    }
}

fn unindex_component(index: &mut ExpandedIndex, id: usize, min: Vec3, max: Vec3) {
    let low = cell(min);
    let high = cell(max);
    let count = (high.0 - low.0 + 1) as i64 * (high.1 - low.1 + 1) as i64 * (high.2 - low.2 + 1) as i64;
    if count > 4096 { index.large.retain(|&v| v != id); return; }
    for x in low.0..=high.0 {
        for y in low.1..=high.1 {
            for z in low.2..=high.2 {
                let key = (x, y, z);
                if let Some(values) = index.cells.get_mut(&key) {
                    values.retain(|&v| v != id);
                    if values.is_empty() { index.cells.remove(&key); }
                }
            }
        }
    }
}

fn cell(point: Vec3) -> (i32, i32, i32) {
    (
        (point.x / CELL).floor() as i32,
        (point.y / CELL).floor() as i32,
        (point.z / CELL).floor() as i32,
    )
}

fn segment_triangle_hit(origin: Vec3, direction: Vec3, triangle: Triangle) -> Option<f32> {
    let ab = triangle.b - triangle.a;
    let ac = triangle.c - triangle.a;
    let p = direction.cross(ac);
    let determinant = ab.dot(p);
    if determinant.abs() < 1e-7 {
        return None;
    }
    let inverse = 1.0 / determinant;
    let offset = origin - triangle.a;
    let u = offset.dot(p) * inverse;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = offset.cross(ab);
    let v = direction.dot(q) * inverse;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    Some(ac.dot(q) * inverse)
}

fn vertical_intersection(x: f32, z: f32, triangle: Triangle) -> Option<f32> {
    let v0 = triangle.b - triangle.a;
    let v1 = triangle.c - triangle.a;
    let det = v0.x * v1.z - v1.x * v0.z;
    if det.abs() < 1e-7 {
        return None;
    }
    let dx = x - triangle.a.x;
    let dz = z - triangle.a.z;
    let u = (dx * v1.z - v1.x * dz) / det;
    let v = (v0.x * dz - dx * v0.z) / det;
    if u < -1e-5 || v < -1e-5 || u + v > 1.00001 {
        return None;
    }
    Some(triangle.a.y + u * v0.y + v * v1.y)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn segment_hit_finds_nearest_wall_from_either_side() {
        let world = CollisionWorld::new([
            [
                Vec3::new(0.0, 0.0, -1.0),
                Vec3::new(0.0, 2.0, -1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
            [
                Vec3::new(0.0, 2.0, -1.0),
                Vec3::new(0.0, 2.0, 1.0),
                Vec3::new(0.0, 0.0, 1.0),
            ],
        ]);
        assert_eq!(
            world.first_hit(Vec3::new(-1.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 0.0)),
            Some(1.0)
        );
        assert_eq!(
            world.first_hit(Vec3::new(1.0, 1.0, 0.0), Vec3::new(-1.0, 1.0, 0.0)),
            Some(1.0)
        );
        assert_eq!(
            world.first_hit(Vec3::new(-1.0, 3.0, 0.0), Vec3::new(1.0, 3.0, 0.0)),
            None
        );
    }
    #[test]
    fn hit_index_maps_to_the_triangle_physics_material() {
        let wall = |x: f32| {
            [
                Vec3::new(x, 0.0, -1.0),
                Vec3::new(x, 2.0, -1.0),
                Vec3::new(x, 0.0, 1.0),
            ]
        };
        let mut grid =
            PhysicsMaterial::constructor_default("contactsystem/env.metal.grid.mantleoff");
        grid.flags = 0;
        let world = CollisionWorld::with_materials(
            [
                (wall(1.0), u32::MAX, 1, 0),
                (wall(2.0), u32::MAX, 0, 0),
                (wall(3.0), u32::MAX, NO_MATERIAL, 0),
                (wall(4.0), u32::MAX, 7, 0),
            ],
            Vec::new(),
            vec![
                PhysicsMaterial::constructor_default("contactsystem/env.stone"),
                grid,
            ],
        );
        let (distance, index, _, _) = world
            .first_hit_details(Vec3::new(0.0, 0.5, 0.0), Vec3::new(5.0, 0.5, 0.0), QueryFilter::ALL)
            .unwrap();
        assert_eq!((distance, index), (1.0, 0));
        let first = world.physics_material(index).unwrap();
        assert!(!first.allow_mantle() && !first.allow_vault());
        let keys: Vec<u32> = world
            .triangles_in(Vec3::new(1.5, 0.0, -1.0), Vec3::new(2.5, 2.0, 1.0), QueryFilter::ALL)
            .into_iter()
            .map(|(key, _, _)| key)
            .collect();
        assert_eq!(keys, [1]);
        assert!(world.physics_material(1).unwrap().allow_mantle());
        assert_eq!(world.physics_material(2), None);
        // Out-of-table material indices are stored as unresolved.
        assert_eq!(world.physics_material(3), None);
        assert_eq!(world.physics_material(99), None);
    }
    #[test]
    fn queries_see_only_the_triangles_their_filter_accepts() {
        let wall = |x: f32| [Vec3::new(x, 0.0, -1.0), Vec3::new(x, 2.0, -1.0), Vec3::new(x, 0.0, 1.0)];
        // eotw_p words: WORLD_HIGH detail (projectiles only) in front of
        // WORLD_LOW_HIGH collision that includes PLAYER.
        let world = CollisionWorld::with_materials(
            [(wall(1.0), u32::MAX, NO_MATERIAL, 0x2010002), (wall(2.0), u32::MAX, NO_MATERIAL, 0x1802c01)],
            Vec::new(),
            Vec::new(),
        );
        let (from, to) = (Vec3::new(0.0, 0.5, 0.0), Vec3::new(5.0, 0.5, 0.0));
        let player = QueryFilter::World(filter_info(layer::PLAYER) & 0xfbffffff);
        assert_eq!(world.first_hit_details(from, to, player).map(|h| h.1), Some(1));
        assert_eq!(world.first_hit_details(from, to, QueryFilter::ALL).map(|h| h.1), Some(0));
        let ground = QueryFilter::layers(0x802b, 1 << layer::PLAYER);
        assert_eq!(world.triangles_in(Vec3::new(0.0, 0.0, -1.0), Vec3::new(3.0, 2.0, 1.0), ground).len(), 1);
        assert_eq!(world.collision_filter(0), Some(0x2010002));
    }
    #[test]
    fn collected_entity_can_disable_its_authored_collider() {
        let wall = [
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 2.0, -1.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        let mut world = CollisionWorld::with_owned([(wall, 0)], vec!["pickup_1".into()]);
        let from = Vec3::new(-1.0, 0.5, 0.0);
        let to = Vec3::new(1.0, 0.5, 0.0);
        assert_eq!(world.first_hit(from, to), Some(1.0));
        let (distance, _, owner, vertices) = world.first_hit_details(from, to, QueryFilter::ALL).unwrap();
        assert_eq!(distance, 1.0);
        assert_eq!(world.owner_name(owner), Some("pickup_1"));
        assert_eq!(vertices, wall);
        assert!(world.set_owner_active("pickup_1", false));
        assert_eq!(world.first_hit(from, to), None);
        assert_eq!(world.first_hit_details(from, to, QueryFilter::ALL), None);
        assert!(world.set_owner_active("pickup_1", true));
        assert_eq!(world.first_hit(from, to), Some(1.0));
    }
    #[test]
    fn one_entity_id_can_own_multiple_placed_colliders() {
        let a = [
            Vec3::new(0.0, 0.0, -1.0),
            Vec3::new(0.0, 2.0, -1.0),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        let b = [
            Vec3::new(1.0, 0.0, -1.0),
            Vec3::new(1.0, 2.0, -1.0),
            Vec3::new(1.0, 0.0, 1.0),
        ];
        let mut world = CollisionWorld::with_owned(
            [(a, 0), (b, 1)],
            vec!["assembly".into(), "assembly".into()],
        );
        assert_eq!(
            world.nearby_triangle_count(Vec3::new(0.5, 1.0, 0.0), 2.0),
            2
        );
        assert!(world.set_owner_active("assembly", false));
        assert_eq!(
            world.nearby_triangle_count(Vec3::new(0.5, 1.0, 0.0), 2.0),
            0
        );
    }
}

impl CollisionMap {
    pub(crate) fn placed_owner(&self, key: u32) -> Option<u32> {
        let owner = self.triangles[key as usize].owner;
        (owner != u32::MAX).then_some(owner)
    }
    /// The indexed triangles of the cells from `low` to `high`, unfiltered.
    fn cells_into(&self, low: (i32, i32, i32), high: (i32, i32, i32), found: &mut Vec<usize>) {
        match &self.index {
            TriangleIndex::Packed { cells, indices, large } => {
                found.extend(large.iter().map(|&id| id as usize));
                for x in low.0..=high.0 {
                    for y in low.1..=high.1 {
                        for z in low.2..=high.2 {
                            if let Some(range) = cells.get(&(x, y, z)) {
                                found.extend(indices[range.clone()].iter().map(|&id| id as usize));
                            }
                        }
                    }
                }
            }
            TriangleIndex::Expanded(index) => {
                found.extend(index.large.iter().copied());
                for x in low.0..=high.0 {
                    for y in low.1..=high.1 {
                        for z in low.2..=high.2 {
                            if let Some(indices) = index.cells.get(&(x, y, z)) {
                                found.extend(indices.iter().copied());
                            }
                        }
                    }
                }
            }
        }
    }

    /// The physics material at `index`, if any.
    pub fn material(&self, index: u32) -> Option<&PhysicsMaterial> {
        self.materials.get(index as usize)
    }

    /// Map triangle `key`'s material index (NO_MATERIAL without one).
    pub fn material_index(&self, key: u32) -> u32 {
        self.triangles[key as usize].material
    }

    /// The two triangles of a compressed quad are adjacent in insertion order.
    pub(crate) fn quad_partner(&self, key: u32) -> Option<u32> {
        let partner = self.triangles[key as usize].partner;
        (partner != u32::MAX).then_some(partner)
    }

    /// The hknp leaf primitive of map triangle `key`: the key of its first
    /// triangle and its corners in hknp order (a, b, c, d for a quad split
    /// into (a, b, c) and (a, c, d)); the flag says whether it is a quad.
    pub fn primitive(&self, key: u32) -> (u32, [Vec3; 4], bool) {
        let t = &self.triangles[key as usize];
        if t.partner == u32::MAX {
            return (key, [t.a, t.b, t.c, t.c], false);
        }
        let other = &self.triangles[t.partner as usize];
        if t.partner > key {
            (key, [t.a, t.b, t.c, other.c], true)
        } else {
            (t.partner, [other.a, other.b, other.c, t.c], true)
        }
    }

    /// The map triangles overlapping [min, max] whose owner is active and
    /// whose filter word `filter` accepts, as (key, vertices, material).
    pub fn triangles_in<'a>(
        &'a self,
        min: Vec3,
        max: Vec3,
        filter: QueryFilter,
        owner_active: &[bool],
        found: &mut Vec<usize>,
        output: &mut Vec<(u32, [Vec3; 3], Option<&'a PhysicsMaterial>)>,
    ) {
        output.clear();
        self.gather_triangle_cells([cell(min), cell(max)], found);
        output.extend(found.iter().filter_map(|&key| {
            self.triangles[key].overlaps(min, max, filter, owner_active).then(|| self.triangle_hit(key))
        }));
    }

    pub(crate) fn triangle_batch<'a, 's>(
        &'a self,
        found: &'s mut Vec<usize>,
        order: &'s mut TriangleOrder,
    ) -> TriangleBatch<'a, 's> {
        let observation = triangle_observation();
        TriangleBatch {
            map: self, found, order, last_cells: None, observation,
            verification: Vec::new(), queries: 0, adjacent: 0, gathers: 0, cycles: 0, compared: 0,
            raw_keys: 0, sorted_keys: 0, bitmap_gathers: 0,
            pass_started: observation.and_then(|_| crate::loading::thread_cycles()),
            mismatches: 0,
        }
    }

    fn gather_triangle_cells(&self, [low, high]: TriangleCells, found: &mut Vec<usize>) {
        found.clear();
        self.cells_into(low, high, found);
        found.sort_unstable();
        found.dedup();
    }

    fn triangle_hit(&self, key: usize) -> (u32, [Vec3; 3], Option<&PhysicsMaterial>) {
        let triangle = &self.triangles[key];
        (key as u32, [triangle.a, triangle.b, triangle.c], self.materials.get(triangle.material as usize))
    }
}

impl Triangle {
    fn overlaps(&self, min: Vec3, max: Vec3, filter: QueryFilter, owners: &[bool]) -> bool {
        (self.owner == u32::MAX || owners.get(self.owner as usize).copied().unwrap_or(false))
            && filter.accepts(self.filter)
            && (0..3).all(|axis| self.min[axis] <= max[axis] && self.max[axis] >= min[axis])
    }
}

impl<'a> TriangleBatch<'a, '_> {
    pub(crate) fn hits<'q>(
        &'q mut self,
        min: Vec3,
        max: Vec3,
        filter: QueryFilter,
        owner_active: &'q [bool],
    ) -> impl Iterator<Item = (u32, [Vec3; 3], Option<&'a PhysicsMaterial>)> + 'q
    where
        'a: 'q,
    {
        let [low, high] = [cell(min), cell(max)];
        let cells = [low, high];
        let same_cells = self.last_cells == Some(cells);
        let mode = self.observation.map(|o| o.mode);
        let bitmap = matches!(mode, None | Some(TriangleMode::Bitmap | TriangleMode::VerifyBitmap));
        let map = self.map;
        let eligible = move |key: usize| map.triangles[key].overlaps(min, max, filter, owner_active);
        let verify = matches!(mode, Some(TriangleMode::Verify | TriangleMode::VerifyBitmap));
        if self.observation.is_some() {
            self.queries += 1;
            self.adjacent += u64::from(same_cells);
            if verify {
                self.map.gather_triangle_cells(cells, &mut self.verification);
            }
        }
        let start = self.observation.and_then(|_| crate::loading::thread_cycles());
        if !same_cells || mode == Some(TriangleMode::Legacy) {
            self.found.clear();
            map.cells_into(low, high, self.found);
            let raw_keys = self.found.len();
            let used_bitmap = bitmap && self.order.try_order(map.triangles.len(), self.found);
            if !used_bitmap {
                self.found.sort_unstable();
                self.found.dedup();
            }
            if self.observation.is_some() {
                self.raw_keys += raw_keys as u64;
                self.bitmap_gathers += u64::from(used_bitmap);
                if !used_bitmap {
                    self.sorted_keys += raw_keys as u64;
                }
                self.gathers += 1;
            }
            self.last_cells = Some(cells);
        }
        if let Some(start) = start {
            self.cycles += crate::loading::thread_cycles().unwrap_or(start).saturating_sub(start);
        }
        if verify {
            self.compared += 1;
            if self.found.as_slice() != self.verification {
                self.mismatches += 1;
                std::mem::swap(self.found, &mut self.verification);
            }
        }
        self.found.iter().filter_map(move |&index| {
            eligible(index).then(|| map.triangle_hit(index))
        })
    }
}
