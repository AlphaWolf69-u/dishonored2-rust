//! Original render-program variant naming and compiled D3D data.
//! Installed resident-cache access is in `shader_cache.rs`; archived `.vbin`
//! lookup is a distinct optional source, not the installed shader bank.
//!
//! FUN_1402dbb10 preserves its RDX parameter dictionary when calling
//! 1402be900. That function walks the program's ordered parameter handles
//! (+0x2b6..+0x2b8, table +0x2c0), resolves values via 140342830 and hashes
//! `+name[value]` with 1401431a0. Callers must supply that actual order/names
//! and resolved integer values; a sorted material dictionary is NOT equivalent.
//! This is not the compiler/lifecycle in 1402dbb90/1402db460. Those also try
//! an in-memory program, use the installed binary, then validate/bind compiled
//! stages. Parsing that program and publishing the shadow banks remain separate.
//! Verified loader boundary: 1402db460 tries view vtable +0x10 (resident), then
//! +0x08 (generated .vbin name from 1402bf9c0), resets via +0x20 on failure,
//! and calls 1402db390 only after success. 1402dbb90 returns/caches the owned
//! program even when loading fails in shipping mode; only editor/development
//! flags throw "Unknow error while compiling render program for PC".
//! Consequently a missing resident permutation is NOT evidence for noShadow
//! or permission to pick another permutation. Still blocked: view +8/+0x10
//! loader/bind lifecycle and native program-bank publication/selection.

mod constants;
pub use constants::copy_constant_buffer;

/// FUN_1402c0ab0 (arkProgViewDataD3d virtual +0x38).
pub const D3D_VARIANT_MAGIC: u32 = 0x8000_004a;

/// The prefix consumed by FUN_1402bfc10, before include identity validation.
/// All words are big-endian; flag bits are retained, not reinterpreted as a
/// shadow program class. A valid prefix alone does NOT make a usable program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct D3dVariantHeader {
    pub source_crc: u32,
    pub flags: u32,
    pub shared_names: bool,
    pub include_count: u32,
}

pub fn parse_d3d_variant_header(bytes: &[u8]) -> Result<(D3dVariantHeader, &[u8]), String> {
    let prefix = bytes.get(..17).ok_or("truncated D3D program header")?;
    let word = |at| {
        let mut bytes = [0; 4];
        bytes.copy_from_slice(&prefix[at..at + 4]);
        u32::from_be_bytes(bytes)
    };
    if word(0) != D3D_VARIANT_MAGIC {
        return Err(format!("unsupported D3D program magic {:08x}", word(0)));
    }
    Ok((
        D3dVariantHeader {
            source_crc: word(4),
            flags: word(8),
            shared_names: prefix[12] != 0,
            include_count: word(13),
        },
        &bytes[17..],
    ))
}

/// Serialized name, before interning/identity/checksum validation. Shared IDs
/// are big-endian u16; inline string lengths are LITTLE-endian u32.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VariantName {
    Shared(u16),
    Inline(Vec<u8>),
}
impl VariantName {
    pub fn bytes<'a>(&'a self, names: &'a [Vec<u8>]) -> Result<&'a [u8], String> {
        match self {
            Self::Shared(id) => names
                .get(usize::from(*id))
                .map(Vec::as_slice)
                .ok_or_else(|| format!("D3D shared name ID {id} out of range")),
            Self::Inline(bytes) => Ok(bytes),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantIdentity {
    pub name: VariantName,
    pub checksum: u32,
}

/// 1402be020: its sharing flag is present only when count > 0, and is
/// independent of the variant header's include/parameter sharing flag.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VariantBindings {
    pub shared_names: Option<bool>,
    pub parameters: Vec<VariantIdentity>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StageBytecode {
    Absent,
    Cached(u32),
    Inline(Vec<u8>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct D3dStage {
    pub kind: u32,
    pub bindings: VariantBindings,
    /// 1402bddc0: nine big-endian u16s. No inferred vertex format/class.
    pub layout: [u16; 9],
    pub bytecode: StageBytecode,
}

/// Complete serialized data consumed by 1402bfc10, NOT a validated/bound
/// executable program. That function also checks current source CRC, ordered
/// include identities/CRCs, and every current render-parameter checksum.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct D3dVariantData {
    pub header: D3dVariantHeader,
    pub includes: Vec<VariantIdentity>,
    pub parameters: Vec<VariantName>,
    pub stages: Vec<D3dStage>,
    pub bindings: VariantBindings,
    pub layout: [u16; 9],
}

struct VariantReader<'a> {
    bytes: &'a [u8],
}
impl<'a> VariantReader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], String> {
        let bytes = self
            .bytes
            .get(..count)
            .ok_or("truncated render-program data")?;
        self.bytes = &self.bytes[count..];
        Ok(bytes)
    }
    fn byte(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let bytes = self.take(N)?;
        let mut array = [0; N];
        array.copy_from_slice(bytes);
        Ok(array)
    }
    fn u16(&mut self) -> Result<u16, String> {
        Ok(u16::from_be_bytes(self.array()?))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_be_bytes(self.array()?))
    }
    fn name(&mut self, shared: bool) -> Result<VariantName, String> {
        if shared {
            return Ok(VariantName::Shared(self.u16()?));
        }
        Ok(VariantName::Inline(self.string()?))
    }
    // 140003580 and the inline-name loops clear strings for signed lengths <= 0.
    fn string(&mut self) -> Result<Vec<u8>, String> {
        let length = i32::from_le_bytes(self.array()?);
        Ok(if length <= 0 {
            Vec::new()
        } else {
            self.take(length as usize)?.to_vec()
        })
    }
    fn bindings(&mut self) -> Result<VariantBindings, String> {
        let count = self.u32()?;
        let (shared_names, use_shared_names) = if count == 0 {
            (None, false)
        } else {
            let shared = self.byte()? != 0;
            (Some(shared), shared)
        };
        let mut parameters = Vec::new();
        for _ in 0..count {
            let checksum = self.u32()?;
            let name = self.name(use_shared_names)?;
            parameters.push(VariantIdentity { name, checksum });
        }
        Ok(VariantBindings {
            shared_names,
            parameters,
        })
    }
    fn layout(&mut self) -> Result<[u16; 9], String> {
        let mut layout = [0; 9];
        for value in &mut layout {
            *value = self.u16()?;
        }
        Ok(layout)
    }
}

pub fn parse_d3d_variant(bytes: &[u8]) -> Result<(D3dVariantData, &[u8]), String> {
    let (header, bytes) = parse_d3d_variant_header(bytes)?;
    let mut reader = VariantReader { bytes };
    let mut includes = Vec::new();
    for _ in 0..header.include_count {
        let name = reader.name(header.shared_names)?;
        includes.push(VariantIdentity {
            name,
            checksum: reader.u32()?,
        });
    }
    let mut parameters = Vec::new();
    for _ in 0..reader.u32()? {
        parameters.push(reader.name(header.shared_names)?);
    }
    let mut stages = Vec::new();
    for _ in 0..reader.u32()? {
        let kind = reader.u32()?;
        // Native local arrays have exactly six stage slots.
        if kind >= 6 {
            return Err(format!("D3D shader stage kind {kind} out of range"));
        }
        let bindings = reader.bindings()?;
        let layout = reader.layout()?;
        let word = reader.u32()?;
        let bytecode = if word == 0x8000_0000 {
            StageBytecode::Absent
        } else if word & 0x8000_0000 != 0 {
            StageBytecode::Cached(!word)
        } else {
            StageBytecode::Inline(reader.take(word as usize)?.to_vec())
        };
        stages.push(D3dStage {
            kind,
            bindings,
            layout,
            bytecode,
        });
    }
    let bindings = reader.bindings()?;
    let layout = reader.layout()?;
    Ok((
        D3dVariantData {
            header,
            includes,
            parameters,
            stages,
            bindings,
            layout,
        },
        reader.bytes,
    ))
}

/// Low four bits of idDeclRenderParm +0x4c. Literal type dispatch in
/// 1402d8820; 1401435f0 compares ASCII case-insensitively. This identifies the
/// serialized value shape, NOT the full declaration/default/annotation parser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RenderParameterKind {
    Uniform = 0,
    Texture = 1,
    MultisampleTexture = 2,
    ReadOnlyBuffer = 3,
    ReadWriteBuffer = 4,
    ConstantBuffer = 5,
    Struct = 6,
    StructuredBuffer = 7,
    StructuredConstantBuffer = 8,
    Sampler = 9,
    Program = 10,
    String = 11,
    Option = 12,
    Semantic = 13,
    Material = 14,
    ParameterBlock = 15,
}

/// Numeric storage selected by the registered renderParm (1402d8820).
#[derive(Clone, Copy, Debug)]
pub(crate) enum NumericStorage {
    Float,
    Signed,
    Unsigned,
    Color,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct ParameterMetadata {
    pub kind: RenderParameterKind,
    pub numeric: Option<NumericStorage>,
    /// Registered vector width; 14098cdd0 reads only this many union lanes.
    pub lanes: u8,
}

pub fn render_parameter_kind(source: &str) -> Result<RenderParameterKind, String> {
    use RenderParameterKind::*;
    let token = crate::entities::declaration_type_name(source)?;
    Ok(match token.to_ascii_lowercase().as_str() {
        "vec" | "uniform" => Uniform,
        "tex" | "tex2d" | "texture2d" | "texture2darray" | "tex3d" | "texture3d" | "texcube"
        | "texturecube" | "texturecubearray" | "texshadow2d" | "texshadow3d" | "texshadowcube" => {
            Texture
        }
        "texture2dms" | "texmultisample2d" => MultisampleTexture,
        "robuffer" => ReadOnlyBuffer,
        "rwbuffer" => ReadWriteBuffer,
        "constantbuffer" => ConstantBuffer,
        "struct" => Struct,
        "structuredbuffer" => StructuredBuffer,
        "structuredbufferascbuffer" => StructuredConstantBuffer,
        "sampler" | "samplercmp" => Sampler,
        "program" => Program,
        "string" => String,
        "option" => Option,
        "semantic" | "semanticarray" => Semantic,
        "material" => Material,
        "pblock" => ParameterBlock,
        _ => {
            return Err(format!(
                "unresolved render-parameter declaration type {token:?}"
            ))
        }
    })
}

/// Actual declaration types, loaded once from the installed assets. Names are
/// declaration paths, never guessed from a parameter's spelling/checksum.
pub fn render_parameter_schema(
    catalog: &crate::archive::Catalog,
) -> Result<hashbrown::HashMap<Vec<u8>, RenderParameterKind>, String> {
    let mut schema = hashbrown::HashMap::new();
    visit_render_parameters(catalog, |name, kind, _| {
        schema.insert(name.to_vec(), kind);
        Ok(())
    })?;
    Ok(schema)
}

/// Typed metadata consumers share one declaration read per pass; collecting
/// option defaults must not reopen declarations already read for their kind.
pub(crate) fn visit_render_parameters(
    catalog: &crate::archive::Catalog,
    mut visit: impl FnMut(&[u8], RenderParameterKind, &str) -> Result<(), String>,
) -> Result<(), String> {
    for path in catalog.paths_containing("generated/decls/renderparm/") {
        let Some(name) = path
            .strip_prefix("generated/decls/renderparm/")
            .and_then(|name| name.strip_suffix(".decl"))
        else {
            continue;
        };
        let resource = crate::assets::render_parameter::acquire(catalog, name)?;
        // Native type names are ASCII. Legacy byte comments/body text must not
        // reject an otherwise valid header; no body/value is decoded here.
        let source = String::from_utf8_lossy(resource.bytes());
        let kind = render_parameter_kind(&source).map_err(|error| format!("{path}: {error}"))?;
        visit(name.as_bytes(), kind, &source).map_err(|error| format!("{path}: {error}"))?;
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SerializedParameterValue {
    /// 140678110 swaps each of four words; preserve integer/float/NaN bits.
    Words([u32; 4]),
    Name(Vec<u8>),
    /// Native sampler case really falls through to the program read at
    /// 140343377 (JMP from 140343321); retain BOTH serialized references.
    SamplerThenProgram {
        sampler: Vec<u8>,
        program: Vec<u8>,
    },
    /// This kind has no value payload in 140343090.
    NoPayload,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SerializedParameter {
    pub name: Vec<u8>,
    pub kind: RenderParameterKind,
    pub value: SerializedParameterValue,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SerializedParameterBlock {
    /// Original first byte, retained even though the loader does not use it.
    pub flags: u8,
    pub parameters: Vec<SerializedParameter>,
}

impl SerializedParameterBlock {
    /// FUN_140342c30: seed from the registered declaration, then fallback,
    /// then this block. Entries are visited in storage order, so the last
    /// matching interned name wins. Preserve all four words, including NaNs.
    /// Numeric callers cannot reinterpret a serialized resource reference.
    fn numeric_words(
        &self,
        name: &[u8],
        declared_default: [u32; 4],
        fallback: Option<&Self>,
    ) -> Result<[u32; 4], String> {
        let mut value = declared_default;
        for block in fallback.into_iter().chain(std::iter::once(self)) {
            for parameter in &block.parameters {
                if parameter
                    .name
                    .split(|&b| b == 0)
                    .next()
                    .unwrap_or_default()
                    .eq_ignore_ascii_case(name.split(|&b| b == 0).next().unwrap_or_default())
                {
                    let SerializedParameterValue::Words(words) = &parameter.value else {
                        return Err("numeric render parameter has a nonnumeric payload".into());
                    };
                    value = *words;
                }
            }
        }
        Ok(value)
    }

    /// FUN_140342e70: actual +0x4c declaration flags, not an inferred type.
    /// GetVector copies four raw words; it does not splat, clamp or convert.
    pub fn vector_words(
        &self,
        name: &[u8],
        declaration_flags: u32,
        declared_default: [u32; 4],
        fallback: Option<&Self>,
    ) -> Result<[u32; 4], String> {
        if declaration_flags & 15 != 0 && declaration_flags & 0x30 != 0x30 {
            return Err("not a vector render parameter".into());
        }
        self.numeric_words(name, declared_default, fallback)
    }

    /// FUN_140342830: EAX/MOV or CVTTSS2SI, not Ghidra's float return.
    /// `declaration_flags` is the actual native +0x4c.
    pub fn integer_value(
        &self,
        name: &[u8],
        declaration_flags: u32,
        declared_default: u32,
        fallback: Option<&Self>,
    ) -> Result<i32, String> {
        let kind = declaration_flags & 15;
        if kind != 0 && kind != 12 && declaration_flags & 0x30 != 0x10 {
            return Err("not an integer render parameter".into());
        }
        let word = self.numeric_words(name, [declared_default, 0, 0, 0], fallback)?[0];
        Ok(integer_word(word, declaration_flags) as i32)
    }

    /// FUN_140342ce0: the unsigned getter validates subtype 0x20 but still
    /// uses SIGNED CVTTSS2SI EAX (140342ddc), then returns those 32 bits.
    /// In particular, float 3e9 is not converted with Rust's `as u32`.
    pub fn unsigned_integer_value(
        &self,
        name: &[u8],
        declaration_flags: u32,
        declared_default: u32,
        fallback: Option<&Self>,
    ) -> Result<u32, String> {
        let kind = declaration_flags & 15;
        if kind != 0 && kind != 12 && declaration_flags & 0x30 != 0x20 {
            return Err("not an unsigned integer render parameter".into());
        }
        let word = self.numeric_words(name, [declared_default, 0, 0, 0], fallback)?[0];
        Ok(integer_word(word, declaration_flags))
    }
}

// Reuse the exact token/parameter conversion without making the standalone
// entities/archive tools depend on the renderer's wire-format module.
pub(crate) use crate::entities::integer_word;

/// Full wire data in 1402beb30. Parsing is NOT registry/checksum validation or
/// GPU bank publication. Render/annotation state and category bytes stay raw
/// until their own consumers interpret them.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RenderProgramDefinition {
    pub source_crc: u32,
    pub shared_names: bool,
    pub includes: Vec<VariantIdentity>,
    pub render_state: [u8; 36],
    pub defaults: SerializedParameterBlock,
    pub specialization_defaults: SerializedParameterBlock,
    pub feature_flags: u8,
    pub bindings: VariantBindings,
    pub layout: [u16; 9],
    pub stage_bindings: VariantBindings,
    pub stage_layout: [u8; 45],
    /// Native record order; wire stores fields [2], [0], [1].
    pub records: Vec<[u32; 3]>,
    pub source_name: Vec<u8>,
}

impl RenderProgramDefinition {
    /// 1402be900 uses [layout[7], layout[8]), NOT a count or a sorted map.
    pub fn specialization_names<'a>(
        &'a self,
        names: &'a [Vec<u8>],
    ) -> Result<Vec<&'a [u8]>, String> {
        let range = usize::from(self.layout[7])..usize::from(self.layout[8]);
        self.bindings
            .parameters
            .get(range)
            .ok_or("invalid specialization binding range")?
            .iter()
            .map(|binding| binding.name.bytes(names))
            .collect()
    }
}

impl VariantReader<'_> {
    fn parameter_block(
        &mut self,
        kind: &mut impl FnMut(&[u8]) -> Result<RenderParameterKind, String>,
    ) -> Result<SerializedParameterBlock, String> {
        use RenderParameterKind::*;
        let flags = self.byte()?;
        let count = self.u32()?;
        let mut parameters = Vec::new();
        for _ in 0..count {
            let name = self.string()?;
            let kind = kind(&name)?;
            let value = match kind {
                Uniform | Option => SerializedParameterValue::Words([
                    self.u32()?,
                    self.u32()?,
                    self.u32()?,
                    self.u32()?,
                ]),
                Texture | MultisampleTexture | Program | String | Material | ParameterBlock => {
                    SerializedParameterValue::Name(self.string()?)
                }
                Sampler => SerializedParameterValue::SamplerThenProgram {
                    sampler: self.string()?,
                    program: self.string()?,
                },
                ReadOnlyBuffer
                | ReadWriteBuffer
                | ConstantBuffer
                | Struct
                | StructuredBuffer
                | StructuredConstantBuffer
                | Semantic => SerializedParameterValue::NoPayload,
            };
            parameters.push(SerializedParameter { name, kind, value });
        }
        Ok(SerializedParameterBlock { flags, parameters })
    }
}

impl RenderProgramDefinition {
    /// 1402beb30 reads these 0x24 bytes straight into the native state at +8;
    /// unlike surrounding serialized words, there is NO byte swap. The x64
    /// state factories therefore consume nine little-endian memory words.
    pub fn render_state(&self) -> [u32; 9] {
        std::array::from_fn(|i| {
            let mut word = [0; 4];
            word.copy_from_slice(&self.render_state[i * 4..i * 4 + 4]);
            u32::from_le_bytes(word)
        })
    }
}

pub fn parse_program_definition(
    bytes: &[u8],
    mut kind: impl FnMut(&[u8]) -> Result<RenderParameterKind, String>,
) -> Result<(RenderProgramDefinition, &[u8]), String> {
    let mut reader = VariantReader { bytes };
    let magic = reader.u32()?;
    if magic != 0x8000_003f {
        return Err(format!("unsupported program-definition magic {magic:08x}"));
    }
    let source_crc = reader.u32()?;
    let shared_names = reader.byte()? != 0;
    let mut includes = Vec::new();
    for _ in 0..reader.u32()? {
        let name = reader.name(shared_names)?;
        includes.push(VariantIdentity {
            name,
            checksum: reader.u32()?,
        });
    }
    let render_state = reader.array()?;
    let defaults = reader.parameter_block(&mut kind)?;
    let specialization_defaults = reader.parameter_block(&mut kind)?;
    let mut feature_flags = 0;
    for bit in 1..8 {
        feature_flags |= (reader.byte()? & 1) << bit;
    }
    let bindings = reader.bindings()?;
    let layout = reader.layout()?;
    let stage_bindings = reader.bindings()?;
    let stage_layout = reader.array()?;
    let mut records = Vec::new();
    for _ in 0..reader.u32()? {
        let third = reader.u32()?;
        records.push([reader.u32()?, reader.u32()?, third]);
    }
    let source_name = reader.string()?;
    Ok((
        RenderProgramDefinition {
            source_crc,
            shared_names,
            includes,
            render_state,
            defaults,
            specialization_defaults,
            feature_flags,
            bindings,
            layout,
            stage_bindings,
            stage_layout,
            records,
            source_name,
        },
        reader.bytes,
    ))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum RenderProgramPlatform {
    Pc = 0,
    Durango = 1,
    Orbis = 2,
    Mantle = 3,
    PcD3d12 = 4,
}

impl RenderProgramPlatform {
    /// FUN_1402bf210, pointer table 14229bbd0. No unsupported index fallback.
    pub fn name(self) -> &'static str {
        match self {
            Self::Pc => "PC",
            Self::Durango => "DURANGO",
            Self::Orbis => "ORBIS",
            Self::Mantle => "MANTLE",
            Self::PcD3d12 => "PC_D3D12",
        }
    }
}

/// The native formatter negates signed values then uses IDIV and an alphabet
/// lookup. Overflow indexes before that alphabet; do not invent a cache key
/// for that unresolved/invalid formatter input.
pub fn shader_variant_key(parameters: &[(&[u8], i32)]) -> Result<Vec<u8>, String> {
    let mut key = Vec::new();
    for &(name, value) in parameters {
        key.push(b'+');
        key.extend_from_slice(name.split(|&byte| byte == 0).next().unwrap_or_default());
        key.push(b'[');
        value
            .checked_abs()
            .ok_or("shader parameter decimal formatting overflows")?;
        key.extend_from_slice(value.to_string().as_bytes());
        key.push(b']');
    }
    Ok(key)
}

pub fn shader_variant_hash(parameters: &[(&[u8], i32)]) -> Result<u32, String> {
    Ok(crate::entities::declaration_name_hash(&shader_variant_key(
        parameters,
    )?))
}

/// FUN_1402bf9c0: machine code masks AL to four bits per hex digit; the
/// decompiler's full-word 0xffffff0f is not the emitted character value.
pub fn shader_binary_path(platform: RenderProgramPlatform, program: &str, variant: u32) -> String {
    let program = program.split('\0').next().unwrap_or_default();
    format!(
        "generated/renderprogs2/{}/{program}.{variant:08x}.release.vbin",
        platform.name()
    )
}

/// Optional archive entry only: NOT the resident cache, virtual filesystem or
/// D3D program-data parser used by 1402db460. The installed archives can contain
/// no `.vbin` entries; missing data remains unresolved, never an opaque program.
pub fn read_archived_shader_variant(
    catalog: &crate::archive::Catalog,
    platform: RenderProgramPlatform,
    program: &str,
    parameters: &[(&[u8], i32)],
) -> Result<Option<Vec<u8>>, String> {
    let path = shader_binary_path(platform, program, shader_variant_hash(parameters)?);
    catalog
        .read(&path)
        .map_err(|error| format!("{path}: {error}"))
}

#[path = "render_program/parameters.rs"]
pub mod parameters;
