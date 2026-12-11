//! Native idCompressor_Arithmetic decoder (16-bit adaptive model).
const SYMBOLS: usize = 256;
const BLOCK: usize = 1 << 14;

pub fn decode_available(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut bits = Bits::new(input);
    let mut output = Vec::new();
    loop {
        if !output.is_empty() {
            bits.align();
            loop {
                match bits.read(8) {
                    Ok(0) => continue,
                    Ok(_) => break,
                    Err(_) => return Ok(output),
                }
            }
        }
        let mut model = [1u32; SYMBOLS];
        let mut low = 0u32;
        let mut high = 0xffffu32;
        let mut code = match bits.read_shifted(16) {
            Ok(value) => value,
            Err(_) => return Ok(output),
        };
        for _ in 0..BLOCK {
            let total: u32 = model.iter().sum();
            let range = high - low + 1;
            let value = (((code - low + 1) as u64 * total as u64 - 1) / range as u64) as u32;
            let mut cumulative = 0u32;
            let mut symbol = 0usize;
            for (index, frequency) in model.iter().enumerate() {
                if value < cumulative + frequency {
                    symbol = index;
                    break;
                }
                cumulative += frequency;
            }
            high = low + range * (cumulative + model[symbol]) / total - 1;
            low += range * cumulative / total;
            loop {
                if (high & 0x8000) == (low & 0x8000) {
                } else if low & 0x4000 != 0 && high & 0x4000 == 0 {
                    code ^= 0x4000;
                    low &= 0x3fff;
                    high |= 0x4000;
                } else {
                    break;
                }
                low = (low << 1) & 0xffff;
                high = ((high << 1) | 1) & 0xffff;
                code = match bits.read(1) {
                    Ok(bit) => ((code << 1) | bit) & 0xffff,
                    Err(_) => return Ok(output),
                };
            }
            model[symbol] += 1;
            output.push(symbol as u8);
        }
    }
}

pub fn decode(input: &[u8], expected: usize) -> Result<Vec<u8>, String> {
    let mut bits = Bits::new(input);
    let mut output = Vec::with_capacity(expected);
    while output.len() < expected {
        if !output.is_empty() {
            bits.align();
            loop {
                if bits.read(8)? != 0 {
                    break;
                }
            }
        }
        let mut model = [1u32; SYMBOLS];
        let mut low = 0u32;
        let mut high = 0xffffu32;
        let mut code = bits.read_shifted(16)?;
        let count = (expected - output.len()).min(BLOCK);
        for _ in 0..count {
            let total: u32 = model.iter().sum();
            let range = high - low + 1;
            let value = (((code - low + 1) as u64 * total as u64 - 1) / range as u64) as u32;
            let mut cumulative = 0u32;
            let mut symbol = 0usize;
            for (index, frequency) in model.iter().enumerate() {
                if value < cumulative + frequency {
                    symbol = index;
                    break;
                }
                cumulative += frequency;
            }
            high = low + (range * (cumulative + model[symbol]) / total) - 1;
            low += range * cumulative / total;
            loop {
                if (high & 0x8000) == (low & 0x8000) {
                } else if (low & 0x4000) != 0 && (high & 0x4000) == 0 {
                    code ^= 0x4000;
                    low &= 0x3fff;
                    high |= 0x4000;
                } else {
                    break;
                }
                low = (low << 1) & 0xffff;
                high = ((high << 1) | 1) & 0xffff;
                code = ((code << 1) | bits.read(1)?) & 0xffff;
            }
            model[symbol] += 1;
            output.push(symbol as u8);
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
    fn align(&mut self) {
        self.position = (self.position + 7) / 8 * 8;
    }
    fn read(&mut self, count: usize) -> Result<u32, String> {
        let mut result = 0;
        for bit in 0..count {
            let byte = *self
                .bytes
                .get(self.position / 8)
                .ok_or("arithmetic stream truncated")?;
            result |= u32::from((byte >> (self.position % 8)) & 1) << bit;
            self.position += 1;
        }
        Ok(result)
    }
    fn read_shifted(&mut self, count: usize) -> Result<u32, String> {
        let mut result = 0;
        for _ in 0..count {
            result = (result << 1) | self.read(1)?;
        }
        Ok(result)
    }
}
