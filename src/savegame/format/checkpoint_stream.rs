//! ARKS in-memory checkpoint stream framing.
//!
//! FUN_14065ef30 writes the 0x4c header; FUN_140660e30 then writes two u32
//! values, three length-prefixed byte blocks, and a count of length-prefixed
//! serializer sections. Component payloads remain opaque records here.
use super::checkpoint_header::Header;

#[derive(Debug)]
pub struct Stream {
    pub header: Header,
    pub values: [u32; 2],
    pub fixed_blocks: [Vec<u8>; 3],
    pub sections: Vec<Vec<u8>>,
}

impl Stream {
    pub fn parse_opaque(bytes: &[u8]) -> Result<Header, String> {
        Header::parse(bytes)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, String> {
        let header = Header::parse(bytes)?;
        let mut reader = Reader {
            bytes,
            cursor: Header::SIZE,
        };
        let values = [reader.u32()?, reader.u32()?];
        let fixed_blocks = [reader.blob()?, reader.blob()?, reader.blob()?];
        let count = reader.u32()? as usize;
        if count > 1_000_000 {
            return Err("checkpoint section count is unreasonable".into());
        }
        let mut sections = Vec::with_capacity(count);
        for _ in 0..count {
            sections.push(reader.blob()?);
        }
        Ok(Self {
            header,
            values,
            fixed_blocks,
            sections,
        })
    }

    pub fn encode(&self) -> Result<Vec<u8>, String> {
        let mut out = self.header.encode_prefix().to_vec();
        out.extend(self.values.iter().flat_map(|value| value.to_be_bytes()));
        for block in &self.fixed_blocks {
            write_blob(&mut out, block)?;
        }
        let count =
            u32::try_from(self.sections.len()).map_err(|_| "too many checkpoint sections")?;
        out.extend(count.to_be_bytes());
        for section in &self.sections {
            write_blob(&mut out, section)?;
        }
        Ok(out)
    }
}

fn write_blob(out: &mut Vec<u8>, blob: &[u8]) -> Result<(), String> {
    let length = u32::try_from(blob.len()).map_err(|_| "checkpoint blob is too large")?;
    out.extend(length.to_be_bytes());
    out.extend(blob);
    Ok(())
}
struct Reader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}
impl<'a> Reader<'a> {
    fn u32(&mut self) -> Result<u32, String> {
        let end = self
            .cursor
            .checked_add(4)
            .ok_or("checkpoint cursor overflow")?;
        let value = u32::from_be_bytes(
            self.bytes
                .get(self.cursor..end)
                .ok_or("checkpoint framing truncated")?
                .try_into()
                .unwrap(),
        );
        self.cursor = end;
        Ok(value)
    }
    fn blob(&mut self) -> Result<Vec<u8>, String> {
        let length = self.u32()? as usize;
        let end = self
            .cursor
            .checked_add(length)
            .ok_or("checkpoint blob overflow")?;
        let value = self
            .bytes
            .get(self.cursor..end)
            .ok_or("checkpoint blob truncated")?
            .to_vec();
        self.cursor = end;
        Ok(value)
    }
}
