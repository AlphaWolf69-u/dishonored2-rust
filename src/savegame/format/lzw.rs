//! Native save-thread block compressor primitive.
//!
//! Ghidra identifies idLZWCompressor in the save thread and shows 0x10000-byte
//! block tasks. The file wrapper/header is a separate processor layer; this
//! module only owns the proven dictionary/block transform.
const BLOCK_SIZE: usize = 0x10000;
const CLEAR: u16 = 256;
const END: u16 = 257;
const FIRST: u16 = 258;
const MAX: u16 = 4096;

pub fn compress_blocks(input: &[u8]) -> Vec<u8> {
    let mut output = Vec::new();
    for block in input.chunks(BLOCK_SIZE) {
        let compressed = compress_block(block);
        output.extend_from_slice(&(block.len() as u32).to_le_bytes());
        output.extend_from_slice(&(compressed.len() as u32).to_le_bytes());
        output.extend_from_slice(&compressed);
    }
    output
}

pub fn decompress_blocks(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut cursor = 0usize;
    let mut output = Vec::new();
    while cursor < input.len() {
        let original = read_u32(input, &mut cursor)? as usize;
        let compressed = read_u32(input, &mut cursor)? as usize;
        let end = cursor.checked_add(compressed).ok_or("LZW block overflow")?;
        let bytes = input.get(cursor..end).ok_or("LZW block truncated")?;
        let block = decompress_block(bytes)?;
        if block.len() != original {
            return Err("LZW block length mismatch".into());
        }
        output.extend_from_slice(&block);
        cursor = end;
    }
    Ok(output)
}

fn compress_block(input: &[u8]) -> Vec<u8> {
    use std::collections::HashMap;
    let mut dictionary = HashMap::<(u16, u8), u16>::new();
    let mut next = FIRST;
    let mut width = 9u8;
    let mut writer = BitWriter::default();
    writer.write(CLEAR, width);
    let Some((&first, rest)) = input.split_first() else {
        writer.write(END, width);
        return writer.finish();
    };
    let mut prefix = first as u16;
    for &byte in rest {
        if let Some(&code) = dictionary.get(&(prefix, byte)) {
            prefix = code;
            continue;
        }
        writer.write(prefix, width);
        if next < MAX {
            dictionary.insert((prefix, byte), next);
            next += 1;
            if next == (1 << width) && width < 12 {
                width += 1;
            }
        } else {
            writer.write(CLEAR, width);
            dictionary.clear();
            next = FIRST;
            width = 9;
        }
        prefix = byte as u16;
    }
    writer.write(prefix, width);
    writer.write(END, width);
    writer.finish()
}

fn decompress_block(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = BitReader::new(input);
    let mut dictionary: Vec<Vec<u8>> = (0..256).map(|value| vec![value as u8]).collect();
    let mut width = 9u8;
    let mut next = FIRST as usize;
    let mut previous: Option<Vec<u8>> = None;
    let mut output = Vec::new();
    loop {
        let code = reader.read(width)?;
        if code == CLEAR as u32 {
            dictionary.truncate(256);
            width = 9;
            next = FIRST as usize;
            previous = None;
            continue;
        }
        if code == END as u32 {
            return Ok(output);
        }
        let entry = if let Some(value) = dictionary.get(code as usize) {
            value.clone()
        } else if code as usize == next {
            let mut value = previous.clone().ok_or("LZW missing previous code")?;
            let first = *value.first().ok_or("LZW empty previous code")?;
            value.push(first);
            value
        } else {
            return Err("LZW dictionary code out of range".into());
        };
        output.extend_from_slice(&entry);
        if let Some(previous) = previous {
            if next < MAX as usize {
                let mut value = previous;
                value.push(entry[0]);
                dictionary.push(value);
                next += 1;
                if next == (1usize << width) && width < 12 {
                    width += 1;
                }
            }
        }
        previous = Some(entry);
    }
}

#[derive(Default)]
struct BitWriter {
    bytes: Vec<u8>,
    buffer: u32,
    bits: u8,
}
impl BitWriter {
    fn write(&mut self, value: u16, width: u8) {
        self.buffer |= u32::from(value) << self.bits;
        self.bits += width;
        while self.bits >= 8 {
            self.bytes.push(self.buffer as u8);
            self.buffer >>= 8;
            self.bits -= 8;
        }
    }
    fn finish(mut self) -> Vec<u8> {
        if self.bits != 0 {
            self.bytes.push(self.buffer as u8);
        }
        self.bytes
    }
}

struct BitReader<'a> {
    bytes: &'a [u8],
    cursor: usize,
    buffer: u32,
    bits: u8,
}
impl<'a> BitReader<'a> {
    fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            cursor: 0,
            buffer: 0,
            bits: 0,
        }
    }
    fn read(&mut self, width: u8) -> Result<u32, String> {
        while self.bits < width {
            let byte = *self
                .bytes
                .get(self.cursor)
                .ok_or("LZW bitstream truncated")?;
            self.cursor += 1;
            self.buffer |= u32::from(byte) << self.bits;
            self.bits += 8;
        }
        let mask = (1u32 << width) - 1;
        let value = self.buffer & mask;
        self.buffer >>= width;
        self.bits -= width;
        Ok(value)
    }
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> Result<u32, String> {
    let end = cursor.checked_add(4).ok_or("LZW header overflow")?;
    let value = u32::from_le_bytes(
        bytes
            .get(*cursor..end)
            .ok_or("LZW header truncated")?
            .try_into()
            .unwrap(),
    );
    *cursor = end;
    Ok(value)
}
