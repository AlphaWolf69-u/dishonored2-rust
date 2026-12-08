//! Native idCompressor_LZW primitive used by save-thread blocks.
use std::collections::HashMap;
const DICT_SIZE: u16 = 4096;
const FIRST_CODE: u16 = 256;
const START_BITS: u8 = 9;
const MAX_BITS: u8 = 12;
const STAGING_SIZE: usize = 32767;

pub fn compress(input: &[u8]) -> Vec<u8> {
    let mut writer = BitWriter::default();
    let mut dictionary = HashMap::<(u16, u8), u16>::new();
    let mut next = FIRST_CODE;
    let mut width = START_BITS;
    let mut phrase = None;
    for &byte in input {
        let Some(prefix) = phrase else {
            phrase = Some(byte as u16);
            continue;
        };
        if let Some(&code) = dictionary.get(&(prefix, byte)) {
            phrase = Some(code);
            continue;
        }
        writer.write(prefix, width);
        if next == (1 << width) {
            width += 1;
            if width > MAX_BITS {
                dictionary.clear();
                next = FIRST_CODE;
                width = START_BITS;
            } else {
                dictionary.insert((prefix, byte), next);
                next += 1;
            }
        } else {
            dictionary.insert((prefix, byte), next);
            next += 1;
        }
        phrase = Some(byte as u16);
    }
    if let Some(phrase) = phrase {
        writer.write(phrase, width);
    }
    writer.finish()
}

pub fn decompress(input: &[u8]) -> Result<Vec<u8>, String> {
    let mut reader = BitReader::new(input);
    let mut dictionary: Vec<Option<(u16, u8)>> = vec![None; DICT_SIZE as usize];
    let mut next = FIRST_CODE;
    let mut width = START_BITS;
    let mut old = None;
    let mut output = Vec::new();
    while reader.remaining() >= width as usize {
        let code = reader.read(width)? as u16;
        if old.is_none() {
            if code >= 256 {
                return Err("LZW first code is not literal".into());
            }
            output.push(code as u8);
            old = Some(code);
            continue;
        }
        let old_code = old.unwrap();
        let first = if code < next {
            write_phrase(code, &dictionary, &mut output)?
        } else if code == next {
            let f = write_phrase(old_code, &dictionary, &mut output)?;
            output.push(f);
            f
        } else {
            return Err("LZW code exceeds dictionary".into());
        };
        if next < DICT_SIZE {
            dictionary[next as usize] = Some((old_code, first));
            next += 1;
        }
        if next == (1 << width) {
            width += 1;
            if width > MAX_BITS {
                dictionary.fill(None);
                next = FIRST_CODE;
                width = START_BITS;
                old = None;
                continue;
            }
        }
        old = Some(code);
        if output.len() > STAGING_SIZE && input.len() < STAGING_SIZE {
            break;
        }
    }
    Ok(output)
}

fn write_phrase(
    code: u16,
    dictionary: &[Option<(u16, u8)>],
    output: &mut Vec<u8>,
) -> Result<u8, String> {
    let mut chain = [0u8; DICT_SIZE as usize];
    let mut length = 0usize;
    let mut current = code;
    loop {
        if length == chain.len() {
            return Err("LZW phrase exceeds dictionary".into());
        }
        if current < 256 {
            chain[length] = current as u8;
            length += 1;
            break;
        }
        let Some((previous, byte)) = dictionary[current as usize] else {
            return Err("LZW empty dictionary entry".into());
        };
        chain[length] = byte;
        length += 1;
        current = previous;
    }
    for byte in chain[..length].iter().rev() {
        output.push(*byte);
    }
    chain[..length]
        .last()
        .copied()
        .ok_or_else(|| "LZW phrase empty".into())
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
    fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.cursor) * 8 + self.bits as usize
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
        let value = self.buffer & ((1u32 << width) - 1);
        self.buffer >>= width;
        self.bits -= width;
        Ok(value)
    }
}
