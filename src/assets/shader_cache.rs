//! Read-only installed shader-cache data, not archived `.vbin` files.
//!
//! Evidence: Dishonored2.exe 1402ca9c0 (v14 indices), 1402cc070
//! (shared names), 1402c9f00 (variant payload), 1402ca440 (stage payload),
//! and 140143650 (ASCII-only case folding, NUL-terminated lookup).
//! This ports synchronous data access, NOT optional preload, GPU-object
//! creation, source/include validation, or render-program bank publication.

use crate::render_program::StageBytecode;
use flate2::read::DeflateDecoder;
use std::collections::HashMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, LazyLock, Mutex, Weak};

type Result<T> = std::result::Result<T, String>;
mod water;
mod boat;
mod parameters;
pub(crate) use parameters::Parameters as ParameterTables;

pub(crate) fn retire_indices() -> usize {
    let mut indices = INDICES.lock().unwrap_or_else(|error| error.into_inner());
    let before = indices.len();
    indices.retain(|_, entry| entry.current.strong_count() != 0);
    before - indices.len()
}
pub use water::{CachedWaterDepthClass, CachedWaterDepthSource};
const VERSION: u32 = 14;

/// Cache slots 0/1, NOT the render-program platform enum's PC/PC_D3D12 IDs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ShaderCacheBackend {
    Pc,
    D3d12Pc,
}

impl ShaderCacheBackend {
    fn stem(self) -> &'static str {
        match self {
            Self::Pc => "ShaderCache_PC",
            Self::D3d12Pc => "ShaderCache_D3D12_PC",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CacheSpan {
    pub offset: u32,
    pub length: u32,
}

#[derive(Debug)]
pub struct CachedProgramIndex {
    pub name: Vec<u8>,
    pub definition: CacheSpan,
    pub variants: HashMap<u32, CacheSpan>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CachedStageIndex {
    pub offset: u32,
    pub compressed_size: u32,
    /// Native record +7. Kept opaque; this is NOT a program/stage ID.
    pub flags: u8,
}

#[derive(Debug)]
pub struct CachedStageBytes {
    pub flags: u8,
    pub bytes: Vec<u8>,
}

#[derive(Debug)]
pub struct ShaderCache {
    index: Arc<ShaderIndex>,
    // Independent cursors per library; File::try_clone shares the underlying
    // seek position and cannot safely provide concurrent owner-local reads.
    definitions: File,
    variants: File,
    bytecode: File,
    admission: StageAdmission,
}

#[derive(Debug)]
struct StageAdmission {
    checksums: Option<HashMap<u32, [u8; 16]>>,
    trace: bool,
}

impl Default for StageAdmission {
    fn default() -> Self {
        let reuse = std::env::var_os("DH2_DEBUG_SEPARATE_SHADER_STAGES").is_none_or(|value| value != "1");
        Self {
            checksums: reuse.then(HashMap::new),
            trace: std::env::var_os("DH2_DEBUG_TRACE_SHADER_STAGES").is_some_and(|value| value == "1"),
        }
    }
}

fn dxbc_checksum(bytes: &[u8], errors: [&str; 2]) -> Result<[u8; 16]> {
    if bytes.len() < 32 || !bytes.starts_with(b"DXBC") {
        return Err(errors[0].into());
    }
    if u32::from_le_bytes(bytes[24..28].try_into().unwrap()) as usize != bytes.len() {
        return Err(errors[1].into());
    }
    Ok(bytes[4..20].try_into().unwrap())
}

#[derive(Debug)]
pub struct ShaderIndex {
    pub names: Vec<Vec<u8>>,
    pub programs: HashMap<Vec<u8>, CachedProgramIndex>,
    pub stages: Vec<CachedStageIndex>,
    pub stage_counts: [u32; 2],
}
impl Drop for ShaderIndex {
    fn drop(&mut self) {
        // A library may outlive its catalog. Its final release must also
        // retire this generation's weak lookup without removing a replacement.
        // Index eviction can already hold this mutex, hence the cold try_lock.
        if let Ok(mut indices) = INDICES.try_lock() {
            let identity = self as *const Self;
            indices.retain(|_, entry| entry.current.as_ptr() != identity
                || entry.current.strong_count() != 0);
        }
    }
}

impl std::ops::Deref for ShaderCache {
    type Target = ShaderIndex;
    fn deref(&self) -> &ShaderIndex { &self.index }
}

type IndexKey = (std::path::PathBuf, ShaderCacheBackend);
struct IndexEntry {
    current: Weak<ShaderIndex>,
    // Same-build observation of the former process-wide strong cache.
    _debug_resident: Option<Arc<ShaderIndex>>,
}
static INDICES: LazyLock<Mutex<HashMap<IndexKey, IndexEntry>>> = LazyLock::new(Default::default);

fn name_key(name: &[u8]) -> Vec<u8> {
    name.iter()
        .copied()
        .take_while(|&b| b != 0)
        .map(|b| b.to_ascii_lowercase())
        .collect()
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Cursor<'a> {
    fn new(bytes: &'a [u8]) -> Result<Self> {
        let mut cursor = Self { bytes, at: 0 };
        let version = cursor.u32()?;
        if version != VERSION {
            return Err(format!("unsupported shader-cache version {version}"));
        }
        Ok(cursor)
    }
    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let end = self
            .at
            .checked_add(length)
            .ok_or("shader-cache offset overflow")?;
        let bytes = self
            .bytes
            .get(self.at..end)
            .ok_or("truncated shader-cache index")?;
        self.at = end;
        Ok(bytes)
    }
    fn u16(&mut self) -> Result<u16> {
        Ok(u16::from_le_bytes(self.take(2)?.try_into().unwrap()))
    }
    fn u32(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn name(&mut self) -> Result<Vec<u8>> {
        let length = self.u32()? as usize;
        Ok(self.take(length)?.to_vec())
    }
    fn span(&mut self) -> Result<CacheSpan> {
        Ok(CacheSpan {
            offset: self.u32()?,
            length: self.u32()?,
        })
    }
}

impl ShaderCache {
    /// `base` is the installed game's `base/`, not `base/shaderCache/`.
    pub fn open(base: &Path, backend: ShaderCacheBackend) -> Result<Self> {
        let started = std::time::Instant::now();
        let directory = base.join("shaderCache");
        let path = |extension| directory.join(format!("{}.{}", backend.stem(), extension));
        let read = |extension| {
            let path = path(extension);
            std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()))
        };
        let open = |extension| {
            let path = path(extension);
            File::open(&path).map_err(|error| format!("{}: {error}", path.display()))
        };
        let key = (base.to_owned(), backend);
        let mut indices = INDICES.lock().unwrap_or_else(|error| error.into_inner());
        indices.retain(|_, entry| entry.current.strong_count() != 0);
        let shared = std::env::var("DH2_DEBUG_UNSHARED_SHADER_METADATA").as_deref() != Ok("1");
        if let Some(index) = indices.get(&key).filter(|_| shared).and_then(|entry| entry.current.upgrade()) {
            let cache = Self {
                index,
                definitions: open("rpd")?,
                variants: open("rpvd")?,
                bytecode: open("ucd")?,
                admission: StageAdmission::default(),
            };
            cache.report_index(true, 0, started);
            return Ok(cache);
        }
        let (rpi, rpvi, uci, strings) = (read("rpi")?, read("rpvi")?, read("uci")?, read("str")?);
        let bytes = rpi.len() + rpvi.len() + uci.len() + strings.len();
        let cache = Self::from_indices(
            &rpi,
            &rpvi,
            &uci,
            &strings,
            open("rpd")?,
            open("rpvd")?,
            open("ucd")?,
        )?;
        if shared {
            indices.insert(key, IndexEntry {
                current: Arc::downgrade(&cache.index),
                _debug_resident: (std::env::var("DH2_DEBUG_RETAIN_SHADER_INDEX").as_deref() == Ok("1"))
                    .then(|| cache.index.clone()),
            });
        }
        cache.report_index(false, bytes, started);
        Ok(cache)
    }

    fn report_index(&self, reused: bool, read_bytes: usize, started: std::time::Instant) {
        if std::env::var("DH2_DEBUG_LOAD_TIMING").as_deref() == Ok("1") {
            eprintln!("MEMORY shader index acquisition: reused={reused} read_bytes={read_bytes} programs={} stages={} identity={:p} acquire_ms={:.3}",
                self.programs.len(), self.stages.len(), Arc::as_ptr(&self.index), started.elapsed().as_secs_f64() * 1000.0);
        }
    }

    fn from_indices(
        rpi: &[u8],
        rpvi: &[u8],
        uci: &[u8],
        strings: &[u8],
        definitions: File,
        variants: File,
        bytecode: File,
    ) -> Result<Self> {
        let _tag = crate::platform::allocation_tags::tag("shader cache index");
        let mut strings = Cursor::new(strings)?;
        let mut names = Vec::new();
        for _ in 0..strings.u16()? {
            names.push(strings.name()?);
        }

        let mut stages = Cursor::new(uci)?;
        // Both counts precede entries. Native row ID is its ARRAY INDEX.
        let stage_counts = [stages.u32()?, stages.u32()?];
        let count = stage_counts[0]
            .checked_add(stage_counts[1])
            .ok_or("shader stage count overflow")?;
        let mut stage_index = Vec::new();
        for _ in 0..count {
            let offset = stages.u32()?;
            let packed = stages.u32()?;
            stage_index.push(CachedStageIndex {
                offset,
                compressed_size: packed >> 8,
                flags: packed as u8,
            });
        }

        let mut programs = HashMap::new();
        let mut program_index = Cursor::new(rpi)?;
        let mut variant_index = Cursor::new(rpvi)?;
        for _ in 0..program_index.u32()? {
            let name = program_index.name()?;
            let definition = program_index.span()?;
            // The original consumes but does not compare this second name.
            let _variant_group_name = variant_index.name()?;
            let mut variants = HashMap::new();
            for _ in 0..variant_index.u32()? {
                variants.insert(variant_index.u32()?, variant_index.span()?);
            }
            // Native insertion reuses an existing case-insensitive name entry.
            let program = programs
                .entry(name_key(&name))
                .or_insert_with(|| CachedProgramIndex {
                    name,
                    definition,
                    variants: HashMap::new(),
                });
            program.definition = definition;
            program.variants.extend(variants);
        }
        Ok(Self {
            index: Arc::new(ShaderIndex { names, programs, stages: stage_index, stage_counts }),
            definitions,
            variants,
            bytecode,
            admission: StageAdmission::default(),
        })
    }

    pub fn program(&self, name: &[u8]) -> Option<&CachedProgramIndex> {
        self.programs.get(&name_key(name))
    }

    /// RPD program-definition data; its own format is not a D3D variant.
    pub fn raw_definition(&mut self, name: &[u8]) -> Result<Option<Vec<u8>>> {
        let Some(span) = self
            .program(name)
            .map(|p| p.definition)
            .filter(|s| s.length != 0)
        else {
            return Ok(None);
        };
        read_span(
            &mut self.definitions,
            u64::from(span.offset),
            span.length as usize,
        )
        .map(Some)
    }

    /// Exact variant-hash lookup; absent/zero-length entries stay unresolved.
    pub fn variant(&mut self, name: &[u8], hash: u32) -> Result<Option<Vec<u8>>> {
        let Some(span) = self
            .program(name)
            .and_then(|p| p.variants.get(&hash))
            .copied()
            .filter(|s| s.length != 0)
        else {
            return Ok(None);
        };
        let header = read_span(&mut self.variants, u64::from(span.offset), 8)?;
        let compressed = u32::from_le_bytes(header[..4].try_into().unwrap());
        let unpacked = u32::from_le_bytes(header[4..].try_into().unwrap());
        let bytes = read_span(
            &mut self.variants,
            u64::from(span.offset) + 8,
            compressed as usize,
        )?;
        inflate(&bytes, unpacked).map(Some)
    }

    /// 1402ca440: UCI supplies compressed size/flags; UCD supplies unpacked size.
    pub fn stage(&mut self, id: usize) -> Result<CachedStageBytes> {
        let entry = *self
            .stages
            .get(id)
            .ok_or_else(|| format!("shader stage ID {id} out of range"))?;
        let header = read_span(&mut self.bytecode, u64::from(entry.offset), 4)?;
        let unpacked = u32::from_le_bytes(header[..].try_into().unwrap());
        let bytes = read_span(
            &mut self.bytecode,
            u64::from(entry.offset) + 4,
            entry.compressed_size as usize,
        )?;
        Ok(CachedStageBytes {
            flags: entry.flags,
            bytes: inflate(&bytes, unpacked)?,
        })
    }

    /// Backend admission needs the validated checksum, not the stage payload.
    /// 1402ca440 likewise identifies resident stages by the UCD index.
    fn stage_checksum(&mut self, stage: &StageBytecode, errors: [&str; 2])
        -> Result<Option<[u8; 16]>>
    {
        let id = match stage {
            StageBytecode::Absent => return Ok(None),
            StageBytecode::Inline(bytes) => return dxbc_checksum(bytes, errors).map(Some),
            StageBytecode::Cached(id) => *id,
        };
        let start = self.admission.trace.then(crate::loading::thread_cycles).flatten();
        let resident = self.admission.checksums.as_ref()
            .and_then(|checksums| checksums.get(&id)).copied();
        let (checksum, decoded_bytes) = if let Some(checksum) = resident {
            (checksum, 0)
        } else {
            let stage = self.stage(id as usize)?;
            let checksum = dxbc_checksum(&stage.bytes, errors)?;
            if let Some(checksums) = &mut self.admission.checksums {
                checksums.insert(id, checksum);
            }
            (checksum, stage.bytes.len())
        };
        if self.admission.trace {
            let cycles = start.zip(crate::loading::thread_cycles())
                .map_or(0, |(start, end)| end.saturating_sub(start));
            eprintln!("SHADER_STAGE_ADMISSION id={id} decoded_bytes={decoded_bytes} cycles={cycles} checksum={checksum:02x?}");
        }
        Ok(Some(checksum))
    }
}

/// Bytecode-identified shadow source (legacy type name), not an engine pointer
/// or fully bound native program. Material draw-state overrides and frame ownership
/// are still required; source/include identity validation is not implied.
#[derive(Clone, Debug)]
pub struct CachedRigidShadowSource {
    /// Identified shader class, never a substitute opaque fallback.
    pub class: CachedRigidShadowClass,
    /// Deformation is independent of the fragment class; never use a rigid
    /// pipeline merely because both fragments are opaque.
    pub skin_influences: u8,
    pub alpha_dither: bool,
    pub program: Vec<u8>,
    pub variant_hash: u32,
    pub definition_render_state: [u32; 9],
    pub variant: crate::render_program::D3dVariantData,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CachedRigidShadowClass {
    Opaque,
    AlphaTested,
    VistaAlpha,
    Vegetation,
}

/// Instanced static-world programs are not the rigid-model CB/input class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CachedWorldShadowClass {
    Opaque,
    AlphaTested,
    VistaAlpha,
    Vegetation,
    VegetationFixed,
}

impl CachedWorldShadowClass {
    /// Material UV/wind variables are shared by the installed rigid/world
    /// banks; their transform/wind GPU ABIs are deliberately NOT shared.
    pub fn material_parameter_class(self) -> CachedRigidShadowClass {
        match self {
            Self::Opaque => CachedRigidShadowClass::Opaque,
            Self::AlphaTested | Self::VistaAlpha => CachedRigidShadowClass::AlphaTested,
            Self::Vegetation | Self::VegetationFixed => CachedRigidShadowClass::Vegetation,
        }
    }
}

#[derive(Clone, Debug)]
pub struct CachedWorldShadowSource {
    pub class: CachedWorldShadowClass,
    pub program: Vec<u8>,
    pub variant_hash: u32,
    pub definition_render_state: [u32; 9],
    pub variant: crate::render_program::D3dVariantData,
}

fn captured_rigid_opaque_checksum(checksum: [u8; 16]) -> bool {
    // The liquid-container VS has extra unused varyings and a different CB
    // layout, but its only rasterized output is exactly the same rigid MVP
    // and depth multiplier. 768 installed stream-output positions verify the
    // canonical transport shared with Vista (no liquid pixel stage exists).
    checksum == [
        0x17, 0xfa, 0x7d, 0x8c, 0x1d, 0x94, 0x16, 0xae, 0xb8, 0x75, 0x94, 0x3a, 0x6c,
        0x9e, 0xe7, 0x9a,
    ] || checksum == [
        0x78, 0x6c, 0x59, 0xbe, 0xb2, 0xf0, 0x23, 0x7b, 0x2f, 0xf5, 0x1a, 0x92, 0x02,
        0xe6, 0xb1, 0x29,
    ]
}


/// Resident declaration metadata plus lazy decoded definitions. These are
/// original serialized programs, NOT validated GPU objects or a shadow bank.
/// Lookups do no archive scans after startup; definitions decode once.
#[derive(Debug)]
pub struct ProgramLibrary {
    pub cache: ShaderCache,
    pub parameter_kinds: Arc<HashMap<Vec<u8>, crate::render_program::RenderParameterKind>>,
    parameter_metadata: HashMap<Vec<u8>, crate::render_program::ParameterMetadata>,
    catalog_identity: u64,
    option_defaults: Arc<HashMap<Vec<u8>, i32>>,
    float_vector_defaults: HashMap<Vec<u8>, Result<[u32; 4]>>,
    definitions: HashMap<Vec<u8>, crate::render_program::RenderProgramDefinition>,
    rigid_shadow_sources:
        HashMap<(Vec<u8>, u32), Result<Option<std::sync::Arc<CachedRigidShadowSource>>>>,
    world_shadow_sources:
        HashMap<(Vec<u8>, u32), Result<Option<std::sync::Arc<CachedWorldShadowSource>>>>,
    water_depth_sources:
        HashMap<(Vec<u8>, u32), Result<Option<std::sync::Arc<CachedWaterDepthSource>>>>,
}

/// Observe interleaved installed program libraries and their session leases.
#[cfg(feature = "game")]
pub(crate) fn observe_session_scopes(base: &Path) -> Result<()> {
    use crate::assets::archive::Catalog;
    let directory = base.file_name().ok_or("shader base has no directory name")?;
    // Distinct archive spelling exercises the weak index key without a copy
    // of the installed shader files.
    let alternate = base.join("..").join(directory);
    let a = Catalog::open(base).map_err(|error| error.to_string())?;
    let b = Catalog::open(&alternate).map_err(|error| error.to_string())?;
    let mut first = ProgramLibrary::open(base, ShaderCacheBackend::Pc, &a)?;
    let mut other = ProgramLibrary::open(&alternate, ShaderCacheBackend::Pc, &b)?;
    let mut again = ProgramLibrary::open(base, ShaderCacheBackend::Pc, &a)?;
    if !Arc::ptr_eq(&first.parameter_kinds, &again.parameter_kinds)
        || !Arc::ptr_eq(&first.option_defaults, &again.option_defaults)
        || !Arc::ptr_eq(&first.cache.index, &again.cache.index)
        || Arc::ptr_eq(&first.parameter_kinds, &other.parameter_kinds)
        || first.parameter_kinds != other.parameter_kinds || first.option_defaults != other.option_defaults
        || first.cache.index.names != other.cache.index.names
        || first.cache.index.stage_counts != other.cache.index.stage_counts {
        return Err("interleaved shader libraries changed or lost their session metadata".into());
    }
    let program = b"postfx_dof_combine";
    let definition = first.cache.raw_definition(program)?.ok_or("installed DOF program is absent")?;
    if other.cache.raw_definition(program)?.as_ref() != Some(&definition)
        || again.cache.raw_definition(program)?.as_ref() != Some(&definition) {
        return Err("shader library cursor read different installed program bytes".into());
    }
    let first_tables = Arc::downgrade(&first.parameter_kinds);
    let first_index = Arc::downgrade(&first.cache.index);
    let other_tables = Arc::downgrade(&other.parameter_kinds);
    let other_index = Arc::downgrade(&other.cache.index);
    let counts = (first.parameter_kinds.len(), first.option_defaults.len(),
        first.cache.index.programs.len(), first.cache.index.stages.len());
    drop(a);
    if first_tables.strong_count() == 0 || first_index.strong_count() == 0 {
        return Err("closing the catalog released its live program libraries".into());
    }
    drop((first, again));
    if first_tables.strong_count() != 0 || first_index.strong_count() != 0
        || other_tables.strong_count() == 0 || other_index.strong_count() == 0 {
        return Err("shader metadata did not retire independently".into());
    }
    drop((other, b));
    if other_tables.strong_count() != 0 || other_index.strong_count() != 0 {
        return Err("shader metadata survived the final session".into());
    }
    eprintln!("SHADER_SESSION_SCOPES kinds={} options={} programs={} stages={} program_bytes={} independent=true reused=true retired=true",
        counts.0, counts.1, counts.2, counts.3, definition.len());
    Ok(())
}

impl ProgramLibrary {
    pub fn open(
        base: &Path,
        backend: ShaderCacheBackend,
        catalog: &crate::archive::Catalog,
    ) -> Result<Self> {
        let cache = ShaderCache::open(base, backend)?;
        let parameters = parameters::acquire(catalog)?;
        if std::env::var("DH2_DEBUG_UNSHARED_SHADER_METADATA").as_deref() != Ok("1") {
            // Host lifetime for the original engine-global cache (140064e00,
            // 1402c8d50): reusable between maps, retired with this session.
            catalog.shader_indices.get_or_init(Default::default).lock()
                .map_err(|_| "shader-index session owner is poisoned")?
                .entry(backend).or_insert_with(|| cache.index.clone());
        }
        Ok(Self {
            cache,
            parameter_kinds: parameters.kinds,
            parameter_metadata: HashMap::new(),
            catalog_identity: catalog.identity(),
            option_defaults: parameters.options,
            float_vector_defaults: HashMap::new(),
            definitions: HashMap::new(),
            rigid_shadow_sources: HashMap::new(),
            world_shadow_sources: HashMap::new(),
            water_depth_sources: HashMap::new(),
        })
    }

    /// Lazy subtype metadata shares the program owner's catalog scope. A
    /// mutable declaration is reacquired; errors are never cached.
    pub(crate) fn parameter_value_metadata(&mut self, catalog: &crate::archive::Catalog, name: &str)
        -> Result<crate::render_program::ParameterMetadata>
    {
        let key = name_key(name.as_bytes());
        let shared = catalog.identity() == self.catalog_identity
            && (!catalog.has_overlays()
                || !catalog.has_overlay_file(&format!("generated/decls/renderparm/{name}.decl")));
        if shared {
            if let Some(value) = self.parameter_metadata.get(&key) { return Ok(*value); }
        }
        let metadata = parameters::value_metadata(catalog, name)?;
        if shared { self.parameter_metadata.insert(key, metadata); }
        Ok(metadata)
    }

    pub fn definition(
        &mut self,
        name: &[u8],
    ) -> Result<Option<&crate::render_program::RenderProgramDefinition>> {
        let key = name_key(name);
        if !self.definitions.contains_key(&key) {
            let Some(bytes) = self.cache.raw_definition(name)? else {
                return Ok(None);
            };
            let (definition, tail) =
                crate::render_program::parse_program_definition(&bytes, |name| {
                    self.parameter_kinds
                        .get(&name_key(name))
                        .copied()
                        .ok_or_else(|| {
                            format!(
                                "unresolved parameter type {}",
                                String::from_utf8_lossy(name)
                            )
                        })
                })?;
            if !tail.is_empty() {
                return Err("trailing program-definition data".into());
            }
            self.definitions.insert(key.clone(), definition);
        }
        Ok(self.definitions.get(&key))
    }

    fn option_default(&self, name: &[u8]) -> Result<i32> {
        let key = name_key(name);
        if self.parameter_kinds.get(&key)
            != Some(&crate::render_program::RenderParameterKind::Option)
        {
            return Err(format!(
                "not a registered Option: {}",
                String::from_utf8_lossy(name)
            ));
        }
        self.option_defaults
            .get(&key)
            .copied()
            .ok_or("missing registered Option default".into())
    }

    /// Actual floating declaration initializer, decoded once. Integer/bool,
    /// expression, and named-reference initializers remain explicit errors.
    /// No default is guessed from the parameter's spelling or forward material.
    pub fn registered_float_vector(
        &mut self,
        catalog: &crate::archive::Catalog,
        overrides: &crate::render_program::SerializedParameterBlock,
        name: &[u8],
        fallback: Option<&crate::render_program::SerializedParameterBlock>,
    ) -> Result<[u32; 4]> {
        let key = name_key(name);
        if self.parameter_kinds.get(&key)
            != Some(&crate::render_program::RenderParameterKind::Uniform)
        {
            return Err(format!(
                "not a registered floating Uniform: {}",
                String::from_utf8_lossy(name)
            ));
        }
        // Code resources can be rebound after a declaration changes
        // (1400606f0). Only the owning immutable namespace may reuse a value.
        // The common no-overlay hit creates no path and performs no file IO.
        let shared = catalog.identity() == self.catalog_identity
            && (!catalog.has_overlays() || std::str::from_utf8(&key).ok().is_some_and(|name|
                !catalog.has_overlay_file(&format!("generated/decls/renderparm/{name}.decl"))));
        let read_default = || {
            let name = std::str::from_utf8(&key).map_err(|error| error.to_string())?;
            crate::assets::render_parameter::acquire(catalog, name)?.floating_words()
        };
        let default = if shared {
            if let Some(value) = self.float_vector_defaults.get(&key) { value.clone()? }
            else {
                let value = read_default();
                self.float_vector_defaults.insert(key.clone(), value.clone());
                value?
            }
        } else { read_default()? };
        // The parsed header above proves native kind Uniform/subtype float.
        overrides.vector_words(
            &key,
            0x30,
            default,
            fallback,
        )
    }

    /// 2d5210 first merges MAIN-program parms, then authored material parms,
    /// and stores stageSort/Adjust separately at material+2c0/+2c4. Named
    /// stageSort constants resolve through the actual render-parameter registry.
    pub fn material_stage_sort_parameters(
        &mut self,
        catalog: &crate::archive::Catalog,
        main_program: &[u8],
        source: &str,
    ) -> Result<[u32; 2]> {
        let fallback = self
            .definition(main_program)?
            .ok_or("stage sort has no MAIN program definition")?
            .defaults
            .clone();
        let empty = crate::render_program::SerializedParameterBlock {
            flags: 0,
            parameters: Vec::new(),
        };
        let values = crate::entities::material_float_parameters_with_stage_sort(
            source,
            |name| matches!(name, "stagesort" | "stagesortadjust"),
            |name| self.registered_float_vector(catalog, &empty, name.as_bytes(), None),
        )?;
        let overrides = crate::render_program::SerializedParameterBlock {
            flags: 0,
            parameters: values
                .into_iter()
                .map(|(name, words)| crate::render_program::SerializedParameter {
                    name: name.into_bytes(),
                    kind: crate::render_program::RenderParameterKind::Uniform,
                    value: crate::render_program::SerializedParameterValue::Words(words),
                })
                .collect(),
        };
        let value =
            self.registered_float_vector(catalog, &overrides, b"stagesort", Some(&fallback))?[0];
        let adjust =
            self.registered_float_vector(catalog, &overrides, b"stagesortadjust", Some(&fallback))?
                [0];
        Ok([value, adjust])
    }

    pub fn material_stage_sort(
        &mut self,
        catalog: &crate::archive::Catalog,
        main_program: &[u8],
        source: &str,
    ) -> Result<[u32; 2]> {
        let mut result = self.material_stage_sort_parameters(catalog, main_program, source)?;
        // 2d6f39: MAIN==arkWater sets +48 bit5 and forces the final sort
        // to sortWater, after authored overrides. The adjustment is retained.
        if main_program.eq_ignore_ascii_case(b"arkWater") {
            let empty = crate::render_program::SerializedParameterBlock {
                flags: 0,
                parameters: Vec::new(),
            };
            result[0] = self.registered_float_vector(catalog, &empty, b"sortwater", None)?[0];
        }
        Ok(result)
    }

    /// Runtime list boundaries copied by 140351210 to renderer+5fa318.
    /// The final sentinel is the executable's 0x7149f2ca float constant.
    pub fn material_sort_thresholds(
        &mut self,
        catalog: &crate::archive::Catalog,
    ) -> Result<[f32; 10]> {
        let empty = crate::render_program::SerializedParameterBlock {
            flags: 0,
            parameters: Vec::new(),
        };
        let mut values = [0.; 10];
        for (index, name) in [
            "sortboatvolume",
            "sortemit",
            "sortemitonly",
            "sortshadowwalk",
            "sortdecal",
            "sortwater",
            "sortdarkvision",
            "sorthud",
            "sortperturber",
        ]
        .into_iter()
        .enumerate()
        {
            values[index] = f32::from_bits(
                self.registered_float_vector(catalog, &empty, name.as_bytes(), None)?[0],
            );
        }
        values[9] = f32::from_bits(0x7149f2ca);
        Ok(values)
    }

    /// 140342a50 with a null fallback: material overrides then the registered
    /// declaration default. In particular, decalType does NOT use the RPD.
    pub fn registered_option_value(
        &self,
        overrides: &crate::render_program::SerializedParameterBlock,
        name: &[u8],
    ) -> Result<i32> {
        overrides.integer_value(name, 12, self.option_default(name)? as u32, None)
    }

    /// 140342a50's valid Option branch is the same last-wins raw-word lookup
    /// as integer_value(kind=12), including the selected main-program fallback.
    /// The non-Option diagnostic path is not a supported value conversion.
    pub fn option_value(
        &mut self,
        program: &[u8],
        overrides: &crate::render_program::SerializedParameterBlock,
        name: &[u8],
    ) -> Result<i32> {
        let default = self.option_default(name)?;
        if self.definition(program)?.is_none() {
            return Err("missing main-program definition".into());
        }
        overrides.integer_value(
            name,
            12,
            default as u32,
            Some(&self.definitions[&name_key(program)].specialization_defaults),
        )
    }

    /// 1402be900: actual ordered bindings, registry defaults, definition's
    /// fallback block, then the caller's overrides. Unsupported defaults are
    /// reported, not replaced with zero or a nearby cached shader variant.
    pub fn specialization_hash(
        &mut self,
        name: &[u8],
        overrides: &crate::render_program::SerializedParameterBlock,
    ) -> Result<Option<u32>> {
        if self.definition(name)?.is_none() {
            return Ok(None);
        }
        let definition = &self.definitions[&name_key(name)];
        let names = definition.specialization_names(&self.cache.names)?;
        let mut parameters = Vec::with_capacity(names.len());
        for name in names {
            let default = self.option_defaults.get(&name_key(name)).ok_or_else(|| {
                format!(
                    "unresolved registered specialization default {}",
                    String::from_utf8_lossy(name)
                )
            })?;
            let value = overrides.integer_value(
                name,
                12,
                *default as u32,
                Some(&definition.specialization_defaults),
            )?;
            parameters.push((name, value));
        }
        crate::render_program::shader_variant_hash(&parameters).map(Some)
    }

    /// Resolve actual caller overrides and require exact already-ported bytecode
    /// pairs: rigid opaque/cutout or verified vegetation VS14200/PS14201. Class
    /// membership never comes from a program name. Other wind, skin, vista or
    /// paraboloid programs are not replaced with a superficially similar pair.
    /// Both successful and unsupported results are memoized by native signature.
    pub fn rigid_shadow_source(
        &mut self,
        name: &[u8],
        overrides: &crate::render_program::SerializedParameterBlock,
    ) -> Result<Option<std::sync::Arc<CachedRigidShadowSource>>> {
        let Some(hash) = self.specialization_hash(name, overrides)? else {
            return Ok(None);
        };
        let key = (name_key(name), hash);
        if let Some(result) = self.rigid_shadow_sources.get(&key) {
            return result.clone();
        }
        let result = (|| {
            let Some(variant) = self.serialized_variant(name, overrides)? else {
                return Ok(None);
            };
            let mut vertex = None;
            let mut pixel = None;
            let mut opaque_vertex = false;
            for stage in &variant.stages {
                let Some(checksum) = self.cache.stage_checksum(&stage.bytecode, [
                    "invalid rigid shadow DXBC container",
                    "rigid shadow DXBC extent differs from resident payload",
                ])? else { continue; };
                match stage.kind {
                    0 if vertex.is_none() => {
                        opaque_vertex = captured_rigid_opaque_checksum(checksum);
                        vertex = Some(checksum);
                    }
                    1 if pixel.is_none() => pixel = Some(checksum),
                    _ => {
                        return Err(format!(
                            "unsupported/duplicate rigid shadow stage {}",
                            stage.kind
                        ))
                    }
                }
            }
            // Resident alpha-test sources were resolved with alphaTest=1,
            // forcePixelShader=1 and disassembled offline. This exact pair
            // passes raw UV in VS, applies layer0 scale/bias in PS, samples
            // bilinearly and rejects alpha strictly below 0.5.
            let alpha_vertex = [
                0x31, 0x18, 0xdb, 0x42, 0xc4, 0x80, 0x60, 0x43, 0x41, 0x8e, 0x19, 0x98, 0x13, 0x5f,
                0x22, 0xaf,
            ];
            let alpha_pixel = [
                0x8b, 0xeb, 0x07, 0x0d, 0x4c, 0x4f, 0xbf, 0x16, 0x4d, 0x48, 0x86, 0x38, 0x16, 0x4f,
                0xd4, 0x6a,
            ];
            // The actual vegetation pair has a different 208-byte model CB,
            // raw color/normal inputs and native wind deformation. Its port is
            // checked against installed VS stream output, then indexed D16 draws.
            let vegetation_vertex = [
                0xf7, 0xdc, 0x89, 0xe4, 0xf8, 0xfb, 0xd6, 0xcd, 0x18, 0xa2, 0x2d, 0xdf, 0xb5, 0x2b,
                0x5d, 0xd0,
            ];
            let vegetation_pixel = [
                0xee, 0xd2, 0xfa, 0x0b, 0x2d, 0xfe, 0xbc, 0x1a, 0xf1, 0xc1, 0x87, 0xe5, 0xdd, 0x8b,
                0x45, 0xb6,
            ];
            let skin4 = [
                0x00, 0x05, 0x02, 0x61, 0xd3, 0xfb, 0x45, 0x65, 0xe6, 0xbc, 0x40, 0xbe, 0xa9, 0x40,
                0xec, 0xe7,
            ];
            let skin8 = [
                0x65, 0xc7, 0xb3, 0xa3, 0xd4, 0x2d, 0x7f, 0x48, 0x7f, 0x11, 0x05, 0xf2, 0x25, 0x03,
                0xf3, 0x09,
            ];
            let skin4_uv = [
                0x3a, 0xd6, 0x27, 0x69, 0xe0, 0x1a, 0xf2, 0xa2, 0x22, 0x71, 0x77, 0x74, 0x2d, 0xaa,
                0xbf, 0xb1,
            ];
            let skin8_uv = [
                0x4b, 0x77, 0x87, 0xe3, 0x75, 0x83, 0xb6, 0x2a, 0xcd, 0x71, 0x1d, 0x88, 0x2c, 0xfd,
                0x01, 0x37,
            ];
            let skin4_extended = [
                0xf8, 0x96, 0x70, 0xf6, 0xf1, 0xa0, 0x54, 0xe6, 0xb7, 0x41, 0x0d, 0xb8, 0x3a, 0x7f,
                0x04, 0x2e,
            ];
            let skin8_extended = [
                0xe6, 0xf3, 0xc8, 0x28, 0x02, 0x41, 0xeb, 0xe5, 0x8e, 0xd7, 0xc1, 0xe8, 0x17, 0x71,
                0xf0, 0x87,
            ];
            let skin8_dual_uv = [
                0xfb, 0x88, 0x0d, 0x5d, 0x5d, 0x1c, 0x1e, 0xd6, 0x1e, 0xf9, 0xda, 0xf3, 0xeb, 0x4a,
                0x4c, 0x43,
            ];
            let skin4_world_outputs = [
                0xbc, 0x2c, 0x56, 0x91, 0x7a, 0x73, 0xd5, 0xe0, 0x97, 0xd6, 0x9a, 0x90, 0x49, 0x6a,
                0xe5, 0xbe,
            ];
            let skin_alpha = [
                0x07, 0x9f, 0x7d, 0x69, 0x5d, 0x3a, 0x52, 0x8d, 0x2e, 0x22, 0xd1, 0x33, 0xdb, 0x3f,
                0x29, 0x92,
            ];
            let skin_dither = [
                0x67, 0x63, 0xe0, 0x76, 0xad, 0x91, 0x20, 0xa3, 0x1a, 0xc3, 0xe4, 0x30, 0x4c, 0x99,
                0x18, 0x3b,
            ];
            let skin_influences = if [skin4, skin4_uv, skin4_extended, skin4_world_outputs]
                .into_iter()
                .any(|hash| vertex == Some(hash))
            {
                4
            } else if [skin8, skin8_uv, skin8_extended, skin8_dual_uv]
                .into_iter()
                .any(|hash| vertex == Some(hash))
            {
                8
            } else {
                0
            };
            let alpha_dither = pixel == Some(skin_dither);
            let class = if skin_influences != 0 && pixel.is_none() {
                CachedRigidShadowClass::Opaque
            } else if skin_influences != 0
                && (pixel == Some(skin_alpha) || alpha_dither)
                && [
                    skin4_uv,
                    skin8_uv,
                    skin4_extended,
                    skin8_extended,
                    skin8_dual_uv,
                ]
                .into_iter()
                .any(|hash| vertex == Some(hash))
            {
                CachedRigidShadowClass::AlphaTested
            } else if opaque_vertex && pixel.is_none() {
                CachedRigidShadowClass::Opaque
            } else if vertex == Some(alpha_vertex) && pixel == Some(alpha_pixel) {
                CachedRigidShadowClass::AlphaTested
            } else if vertex
                == Some([
                    0x8f, 0xb0, 0xe7, 0xab, 0xaf, 0x5b, 0x64, 0xb6, 0xcb, 0x28, 0xd3, 0xbd, 0x14,
                    0x4e, 0x5a, 0x99,
                ])
                && pixel
                    == Some([
                        0x1a, 0x8e, 0xaf, 0x20, 0x45, 0xc7, 0x0c, 0x56, 0x8c, 0x1e, 0xdb, 0x69,
                        0x7b, 0x3d, 0xd2, 0x1b,
                    ])
            {
                CachedRigidShadowClass::VistaAlpha
            } else if vertex == Some(vegetation_vertex) && pixel == Some(vegetation_pixel) {
                CachedRigidShadowClass::Vegetation
            } else {
                if let Some(directory) = std::env::var_os("DH2_EXPORT_UNSUPPORTED_SHADOWS") {
                    let directory = Path::new(&directory);
                    std::fs::create_dir_all(directory).map_err(|e| e.to_string())?;
                    for stage in &variant.stages {
                        let bytes = match &stage.bytecode {
                            crate::render_program::StageBytecode::Absent => continue,
                            crate::render_program::StageBytecode::Inline(bytes) => bytes.clone(),
                            crate::render_program::StageBytecode::Cached(id) => {
                                self.cache.stage(*id as usize)?.bytes
                            }
                        };
                        let stem = String::from_utf8_lossy(name).replace(['/', '\\'], "_");
                        std::fs::write(
                            directory.join(format!("{stem}-{hash:08x}-{}.dxbc", stage.kind)),
                            bytes,
                        )
                        .map_err(|e| e.to_string())?;
                    }
                }
                return Err(format!(
                    "unsupported shadow bytecode pair for {} signature={hash:08x} VS={vertex:02x?} PS={pixel:02x?}",
                    String::from_utf8_lossy(name),
                ));
            };
            let definition = &self.definitions[&name_key(name)];
            if variant.header.source_crc != definition.source_crc {
                return Err(
                    "compiled shadow source CRC differs from its resident definition".into(),
                );
            }
            let state = definition.render_state();
            Ok(Some(std::sync::Arc::new(CachedRigidShadowSource {
                class,
                skin_influences,
                alpha_dither,
                program: name.to_vec(),
                variant_hash: hash,
                definition_render_state: state,
                variant,
            })))
        })();
        self.rigid_shadow_sources.insert(key, result.clone());
        result
    }

    /// Resolve actual world caller overrides. Only the installed, disassembled
    /// opaque and cutout pairs with their original instance-buffer ABI qualify.
    /// None remains a resident-cache MISS, never a no-shadow decision.
    pub fn world_shadow_source(
        &mut self,
        name: &[u8],
        overrides: &crate::render_program::SerializedParameterBlock,
    ) -> Result<Option<std::sync::Arc<CachedWorldShadowSource>>> {
        let Some(hash) = self.specialization_hash(name, overrides)? else {
            return Ok(None);
        };
        let key = (name_key(name), hash);
        if let Some(result) = self.world_shadow_sources.get(&key) {
            return result.clone();
        }
        let result = (|| {
            let Some(variant) = self.serialized_variant(name, overrides)? else {
                return Ok(None);
            };
            let mut vertex = None;
            let mut pixel = None;
            for stage in &variant.stages {
                let error = "invalid world shadow DXBC extent/container";
                let Some(checksum) = self.cache.stage_checksum(&stage.bytecode, [error; 2])?
                    else { continue; };
                // Explicit offline test capture only; never writes game data
                // from production. Capture unsupported pairs before rejection
                // so the next class is ported from its real installed shader.
                match stage.kind {
                    0 if vertex.is_none() => vertex = Some(checksum),
                    1 if pixel.is_none() => pixel = Some(checksum),
                    _ => {
                        return Err(format!(
                            "unsupported/duplicate world shadow stage {}",
                            stage.kind
                        ))
                    }
                }
            }
            let class = match (vertex, pixel) {
                // The UV-exporting VS has the identical position instructions
                // (CB1[2..5], instance remap and 48-byte model rows). With no PS
                // its extra UV varying is dead: transport the same opaque depth
                // function through our position-only backend ABI. Its original
                // CB2 instance offset is at word4 rather than word0; neither
                // original CB is rebound directly to this rewrite-authored ABI.
                (Some([0x63,0xab,0xa4,0xea,0xd9,0xc2,0xc3,0xaa,0xb2,0x63,0xa3,0x6a,0xe8,0xed,0x36,0x2c]), None) |
                (Some([0x65,0x82,0x5b,0x7d,0xdd,0x6c,0x6e,0xc0,0xba,0x7a,0x54,0x34,0x47,0x18,0xc7,0xce]), None) =>
                    CachedWorldShadowClass::Opaque,
                (Some([0x63,0xab,0xa4,0xea,0xd9,0xc2,0xc3,0xaa,0xb2,0x63,0xa3,0x6a,0xe8,0xed,0x36,0x2c]),
                 Some([0x2c,0xdc,0xb1,0x21,0x51,0x4d,0xf8,0x98,0x80,0x79,0x97,0xea,0x08,0xc1,0xd6,0x94])) =>
                    CachedWorldShadowClass::AlphaTested,
                // Native arkvista's raw-UV cutout and explicitly declared
                // anisotropicsampler; not the Layer0/bilinear alpha program.
                (Some([0xdf,0xf3,0xe1,0xd3,0xec,0xb4,0xd9,0x6f,0x7c,0xe6,0x76,0xa3,0x52,0x63,0x1c,0x44]),
                 Some([0x1a,0x8e,0xaf,0x20,0x45,0xc7,0x0c,0x56,0x8c,0x1e,0xdb,0x69,0x7b,0x3d,0xd2,0x1b])) =>
                    CachedWorldShadowClass::VistaAlpha,
                // Actual installed world-wind VS/PS, not rigid VS14200.
                // Stream-output verified in world_shadow_wind_cases.
                (Some([0xe5,0xee,0xdb,0x97,0x8c,0xbe,0x4c,0xee,0x3d,0x57,0xcf,0x15,0xf8,0x61,0x9f,0x90]),
                 Some([0x75,0x42,0x36,0x0b,0x4a,0x74,0xed,0x4a,0x15,0xbf,0x8d,0xf5,0x2e,0xb3,0xd4,0x4b])) =>
                    CachedWorldShadowClass::Vegetation,
                // Separately captured 51-slot variant: real fixed local wind,
                // no wind-buffer reads. Never substituted for the pair above.
                (Some([0x11,0xd8,0xd0,0xa6,0x07,0x10,0x97,0x61,0xd3,0x2b,0x13,0x47,0x53,0x5c,0xf8,0x3f]),
                 Some([0x76,0xbf,0x50,0x91,0x0b,0x56,0xd0,0xe0,0xe7,0xd3,0xa9,0xd4,0x35,0x9e,0x6e,0x1c])) |
                // Same fixed-wind family with hasBumpMap enabled. BOTH stages
                // have byte-identical SHEX, ISGN, OSGN and STAT to the pair
                // above; only non-executed RDEF reflection differs. This is
                // shader-family coverage, never a material-name exception.
                (Some([0x81,0x04,0x6a,0xaa,0xd8,0x79,0xf0,0x17,0xd1,0x6d,0x2e,0xef,0x4a,0xfc,0xb1,0x67]),
                 Some([0x75,0x42,0x36,0x0b,0x4a,0x74,0xed,0x4a,0x15,0xbf,0x8d,0xf5,0x2e,0xb3,0xd4,0x4b])) =>
                    CachedWorldShadowClass::VegetationFixed,
                _ => return Err(format!("unsupported world shadow bytecode pair for {}: VS={vertex:02x?} PS={pixel:02x?}",String::from_utf8_lossy(name))),
            };
            let definition = &self.definitions[&name_key(name)];
            if variant.header.source_crc != definition.source_crc {
                return Err("compiled world shadow CRC differs from resident definition".into());
            }
            Ok(Some(std::sync::Arc::new(CachedWorldShadowSource {
                class,
                program: name.to_vec(),
                variant_hash: hash,
                definition_render_state: definition.render_state(),
                variant,
            })))
        })();
        self.world_shadow_sources.insert(key, result.clone());
        result
    }

    pub fn serialized_variant(
        &mut self,
        name: &[u8],
        overrides: &crate::render_program::SerializedParameterBlock,
    ) -> Result<Option<crate::render_program::D3dVariantData>> {
        let Some(hash) = self.specialization_hash(name, overrides)? else {
            return Ok(None);
        };
        let Some(bytes) = self.cache.variant(name, hash)? else {
            return Ok(None);
        };
        let (variant, tail) = crate::render_program::parse_d3d_variant(&bytes)?;
        if !tail.is_empty() {
            return Err("trailing D3D program data".into());
        }
        Ok(Some(variant))
    }
}

fn read_span(file: &mut File, offset: u64, length: usize) -> Result<Vec<u8>> {
    let end = offset
        .checked_add(length as u64)
        .ok_or("shader-cache data offset overflow")?;
    let size = file.metadata().map_err(|error| error.to_string())?.len();
    if end > size {
        return Err(format!(
            "shader-cache data span {offset}..{end} exceeds file size {size}"
        ));
    }
    file.seek(SeekFrom::Start(offset))
        .map_err(|error| error.to_string())?;
    let mut bytes = vec![0; length];
    file.read_exact(&mut bytes)
        .map_err(|error| error.to_string())?;
    Ok(bytes)
}

fn inflate(bytes: &[u8], unpacked: u32) -> Result<Vec<u8>> {
    let mut result = Vec::new();
    DeflateDecoder::new(bytes)
        .take(u64::from(unpacked) + 1)
        .read_to_end(&mut result)
        .map_err(|error| format!("shader-cache raw DEFLATE: {error}"))?;
    if result.len() != unpacked as usize {
        return Err(format!(
            "shader-cache unpacked size {} != {unpacked}",
            result.len()
        ));
    }
    Ok(result)
}

