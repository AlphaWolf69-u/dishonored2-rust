//! Packed constant-buffer updates used by 2af360. The backend owns mapping and
//! upload; this copies the same parameter bytes without interpreting floats.

pub fn copy_constant_buffer(
    target: &mut [u8],
    bindings: &[u32],
    parameter_block: &[u8],
    mut type_flags: impl FnMut(u16) -> Result<u32, String>,
) -> Result<(), String> {
    // The native zero-byte buffer does not map or resolve any parameters.
    if target.is_empty() {
        return Ok(());
    }
    for &binding in bindings {
        let index = (binding & 0xfff) as u16;
        let flags = type_flags(index)?;
        let size = ((flags >> 12 & 63) * (flags >> 9 & 7) * (flags >> 6 & 7) * 4) as usize;
        if size == 0 {
            continue;
        }
        let source = (usize::from(index) + 1) * 16;
        let destination = (binding >> 12 & 0x7ff) as usize;
        let bytes = parameter_block
            .get(source..source + size)
            .ok_or_else(|| format!("constant parameter {index} exceeds its source block"))?;
        let output = target
            .get_mut(destination..destination + size)
            .ok_or_else(|| format!("constant parameter {index} exceeds its target buffer"))?;
        output.copy_from_slice(bytes);
    }
    Ok(())
}

