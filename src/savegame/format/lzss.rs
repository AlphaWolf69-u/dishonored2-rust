//! Native byte-aligned idCompressor_LZSS decoder.
// DH2's idCompressor_LZSS_ByteAligned::Init writes these fields in
// FUN_140159580: offsetBits=16, lengthBits=8, minMatchWords=4, and the
// decompression staging buffer is 0x20000 bytes (FUN_140159750).
const BLOCK: usize = 0x20000;
const OFFSET_BITS: usize = 16;
const LENGTH_BITS: usize = 8;
const MIN_MATCH: usize = 4;

pub fn decode(input: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut bits = Bits::new(input);
    let mut output = Vec::with_capacity(expected);
    while output.len() < expected {
        if bits.read(1)? != 0 {
            let offset = output.len() as isize - bits.read(OFFSET_BITS)? as isize;
            let length = bits.read(LENGTH_BITS)? as usize + MIN_MATCH;
            if offset < 0 {
                return Err("LZSS match precedes block start".into());
            }
            for index in 0..length {
                let value = *output
                    .get((offset as usize) + index)
                    .ok_or("LZSS match exceeds block")?;
                output.push(value);
                if output.len() >= expected {
                    break;
                }
            }
        } else {
            output.push(bits.read(8)? as u8);
        }
        if output.len() > expected || output.len() > BLOCK {
            return Err("LZSS output exceeds expected block".into());
        }
    }
    Ok(output)
}
struct Bits<'a> {
    bytes: &'a [u8],
    position: usize,
}
impl<'a> Bits<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, position: 0 }
    }
    fn read(&mut self, count: usize) -> Result<u32, String> {
        let mut result = 0;
        for bit in 0..count {
            let byte = *self
                .bytes
                .get(self.position / 8)
                .ok_or("LZSS stream truncated")?;
            result |= u32::from((byte >> (self.position % 8)) & 1) << bit;
            self.position += 1;
        }
        Ok(result)
    }
}
