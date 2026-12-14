//! Immutable, sorted DXIL library shared by every D3D12 device.
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    OnceLock,
};
type Id = [u8; 32];
const ROW: usize = 40;
static SHADERS: OnceLock<&'static [u8]> = OnceLock::new();

// Only accessed during PSO construction or session diagnostics, never on a draw.
static HITS: AtomicUsize = AtomicUsize::new(0);
static MISSES: AtomicUsize = AtomicUsize::new(0);

/// Embedded bytecode lookups, counted per stage across all devices.
pub fn shader_lookups() -> (usize, usize) {
    (HITS.load(Ordering::Relaxed), MISSES.load(Ordering::Relaxed))
}

pub fn shader_id(stage: &str, entry: &str, source: &str) -> Id {
    let mut hash = blake3::Hasher::new();
    for field in [stage, entry, source] {
        hash.update(field.as_bytes());
        hash.update(&[0]);
    }
    hash.finalize().into()
}

/// Register the executable's immutable library before creating an adapter.
pub fn install_shaders(bytes: &'static [u8]) -> usize {
    let bytes = SHADERS.get_or_init(|| bytes);
    count(bytes)
}
fn count(bytes: &[u8]) -> usize {
    u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize
}
pub(super) fn find(id: &Id) -> Option<&'static [u8]> {
    let result = lookup(id);
    if result.is_some() {
        HITS.fetch_add(1, Ordering::Relaxed);
    } else {
        MISSES.fetch_add(1, Ordering::Relaxed);
    }
    result
}
fn lookup(id: &Id) -> Option<&'static [u8]> {
    let bytes = *SHADERS.get()?;
    let mut range = 0..count(bytes);
    while !range.is_empty() {
        let mid = range.start + range.len() / 2;
        let at = 4 + mid * ROW;
        let row = bytes.get(at..at + ROW)?;
        match row[..32].cmp(id) {
            core::cmp::Ordering::Less => range.start = mid + 1,
            core::cmp::Ordering::Greater => range.end = mid,
            core::cmp::Ordering::Equal => {
                let read = |p| u32::from_le_bytes(row[p..p + 4].try_into().unwrap()) as usize;
                return bytes.get(read(32)..read(36));
            }
        }
    }
    None
}
