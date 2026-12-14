//! Immutable, sorted DXIL library shared by every D3D12 device.
use std::sync::OnceLock;
type Id = [u8; 32];
const ROW: usize = 40;
static SHADERS: OnceLock<&'static [u8]> = OnceLock::new();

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
