//! Structural reader for compiled MD6 models (`MM6B`). Retains original
//! bind positions, UINT8 joints, UNORM8 weights and per-surface matrix offsets.
//! Rest skeleton evaluation lives in edge_skeleton; animation is separate.
//! Field order follows the installed game's idMD6Model loader and BTRI v2
//! reader (Ghidra functions 0x14025aa00, 0x140259960, 0x14025a040).

pub(crate) mod cloth;

// Host equivalent of the resource registry's scoped purge (140060180).
static HISTORY_SCOPES: crate::loading::CatalogHistoryScopes =
    crate::loading::CatalogHistoryScopes::new();

pub(crate) struct HistoryLease(u64);

impl HistoryLease {
    pub(crate) fn acquire(catalog: u64) -> Self {
        HISTORY_SCOPES.acquire(catalog);
        Self(catalog)
    }
}

impl Drop for HistoryLease {
    fn drop(&mut self) {
        HISTORY_SCOPES.release(self.0, || {
            let (count, bytes, slots) = crate::loading::forget_catalog_kind(self.0, "baseModel").unwrap_or_default();
            if std::env::var_os("DH2_DEBUG_LOAD_TIMING").is_some_and(|value| value == "1") {
                eprintln!("MEMORY baseModel history release: entries={count} path_capacity_bytes={bytes} slots={slots} catalog={}", self.0);
            }
        });
    }
}

#[derive(Debug)]
pub struct ModelInfo {
    pub surfaces: Vec<SurfaceInfo>,
    pub bytes_after_surfaces: usize,
    /// None identifies a surface-only structural inspection. Installed
    /// acquisition requires the complete 25aa00 tail, including end magic.
    pub tail: Option<ModelTail>,
    pub has_skeleton: bool,
    pub skeleton_name: String,
    pub skeleton_reference: Option<u16>,
    pub has_decoded_geometry: bool,
    pub authored_bounds: [[f32; 3]; 2],
}

#[derive(Debug)]
pub struct MaterialBinding {
    pub material_path: String,
    /// The three serialized words copied unchanged by 25aa00.
    pub words: [u32; 3],
}
#[derive(Debug)]
pub struct ModelTail {
    pub material_bindings: Vec<MaterialBinding>,
    /// 25aa00 retains only bit zero of the serialized load flag.
    pub load_flags: u8,
}

#[derive(Debug)]
pub struct SurfaceInfo {
    pub name: String,
    pub material_path: String,
    pub cpu_vertex_declaration: u32,
    pub gpu_vertex_declaration: u32,
    pub vertex_count: u32,
    pub index_count: u32,
    pub attachment_count: u32,
    pub positions: Vec<[f32; 3]>,
    pub uvs: Vec<[half::f16; 2]>,
    /// UV1 half2, normal/tangent SNORM8x4; declarations 9/10 have no COLOR0.
    pub packed_channels: Vec<[u8; 12]>,
    pub skin_influences: u8,
    /// Retain original UNORM8 weights and UINT8 indices; no skinning guess.
    pub skin_weights: Vec<[u8; 8]>,
    pub skin_indices: Vec<[u8; 8]>,
    pub matrix_offset: u32,
    pub indices: Vec<u16>,
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

/// Resolve the LOD0 mesh named by a Void `.md6` declaration. The entity's
/// declaration name and compiled mesh name are not always the same.
pub fn compiled_mesh_path(declaration: &str) -> Option<String> {
    compiled_mesh_resource(compiled_mesh_name(declaration)?)
}

pub(crate) fn compiled_mesh_name(declaration: &str) -> Option<&str> {
    let lod = declaration
        .split_once("lod 0")?
        .1
        .split_once('{')?
        .1
        .split_once('}')?
        .0;
    let after = lod.split_once("mesh \"")?.1;
    Some(after.split_once('"')?.0)
}

pub(crate) fn compiled_mesh_resource(name: &str) -> Option<String> {
    let stem = name.strip_suffix(".md6mesh")?;
    Some(format!("generated/basemodel/{stem}.bmd6model"))
}

/// MD6 declarations can put the parent at the root or inside init.
/// Posing declarations in menu_p use the latter with empty LOD blocks.
/// Mesh, skeleton and animation readers must follow the same chain.
pub(crate) fn parent_token(tokens: &[impl AsRef<str>]) -> Result<Option<usize>, String> {
    let mut depth = 0usize;
    let mut init = false;
    for (i, token) in tokens.iter().enumerate() {
        match token.as_ref() {
            "{" => {
                if depth == 1 {
                    init = tokens[i - 1].as_ref() == "init";
                }
                depth += 1;
            }
            "}" => depth = depth.checked_sub(1).ok_or("unbalanced MD6 declaration")?,
            "inherit" if depth == 1 || (depth == 2 && init) => {
                let name = tokens.get(i + 1).ok_or("missing MD6 inherit name")?.as_ref();
                if !name.get(name.len().saturating_sub(4)..)
                    .is_some_and(|suffix| suffix.eq_ignore_ascii_case(".md6"))
                {
                    return Err("invalid MD6 inherit path".into());
                }
                return Ok(Some(i + 1));
            }
            _ => {}
        }
    }
    Ok(None)
}

pub fn resolve_compiled_mesh(
    compiled_guess: &str,
    read_declaration: impl FnMut(&str) -> Option<String>,
) -> Result<String, String> {
    resolve_mesh_with(compiled_guess, read_declaration, |_, _, mesh| Ok(mesh))
}

fn resolve_mesh_with(
    compiled_guess: &str,
    mut read_declaration: impl FnMut(&str) -> Option<String>,
    mut select: impl FnMut(&str, &str, String) -> Result<String, String>,
) -> Result<String, String> {
    let mut declaration =
        declaration_path(compiled_guess).ok_or("not a compiled MD6 model path")?;
    let mut visited = hashbrown::HashSet::new();
    // 1c9630 admits the actual inherited declaration; cycle rejection below
    // protects the host traversal without truncating a valid parent chain.
    loop {
        if !visited.insert(declaration.clone()) {
            return Err("MD6 inheritance cycle".into());
        }
        let Some(text) = read_declaration(&declaration) else {
            return Ok(compiled_guess.into());
        };
        if let Some(mesh) = compiled_mesh_path(&text) {
            return select(&declaration, &text, mesh);
        }
        let tokens = crate::entities::declaration_lexemes(&text)?;
        let Some(parent) = parent_token(&tokens)? else {
            return Ok(compiled_guess.into());
        };
        declaration = format!("generated/decls/md6def/{}.decl", tokens[parent]);
    }
}

pub fn declaration_path(compiled_guess: &str) -> Option<String> {
    let stem = compiled_guess
        .strip_prefix("generated/basemodel/")?
        .strip_suffix(".bmd6model")?;
    Some(format!("generated/decls/md6def/{stem}.md6.decl"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct SkeletonBinding {
    /// A declaration can retain an offset or ragdoll without a skeleton.
    pub name: Option<String>,
    pub offset: Option<[f32; 3]>,
    /// Inherited idDeclMD6 `calcRefBoundsFromJoints`, absent means ctor false.
    pub calc_ref_bounds_from_joints: Option<bool>,
    /// init `ragdoll`: the physics-system resource (arkPhysicsSystemResource).
    pub ragdoll: Option<String>,
    /// Joint declarations may override the body userdata's default hit region.
    pub has_joint_info: bool,
}

/// Resolve independently inherited MD6 init skeleton/offset. A child can
/// replace its LOD0 mesh while continuing to use the parent's skeleton.
/// Offset-only and ragdoll-only declarations retain their own fields.
pub fn resolve_skeleton_binding(
    compiled_guess: &str,
    mut read: impl FnMut(&str) -> Option<String>,
) -> Result<Option<SkeletonBinding>, String> {
    resolve_skeleton_binding_tokens(compiled_guess, |path| {
        let Some(source) = read(path) else {
            return Ok(None);
        };
        let tokens = crate::entities::declaration_lexemes(&source)?
            .into_iter()
            .map(str::to_owned)
            .collect::<Vec<_>>();
        Ok(Some(tokens.into()))
    })
}

/// The same resolver over an existing immutable declaration-token owner.
pub(crate) fn resolve_skeleton_binding_tokens(
    compiled_guess: &str,
    mut read: impl FnMut(&str) -> Result<Option<std::sync::Arc<[String]>>, String>,
) -> Result<Option<SkeletonBinding>, String> {
    let mut path = declaration_path(compiled_guess).ok_or("not a compiled MD6 model path")?;
    let mut visited = hashbrown::HashSet::new();
    let mut skeleton = None;
    let mut offset = None;
    let mut ragdoll = None;
    let mut calc_ref_bounds_from_joints = None;
    let mut has_joint_info = false;
    // The MD6 parent chain is not truncated at a host-chosen depth (1c8cc0).
    // The visited identities below still reject an actual inheritance cycle.
    loop {
        if !visited.insert(path.clone()) {
            return Err("MD6 inheritance cycle".into());
        }
        let Some(tokens) = read(&path)? else {
            break;
        };
        let mut depth = 0usize;
        let mut init = None;
        let parent = parent_token(&tokens)?;
        for (i, token) in tokens.iter().map(String::as_str).enumerate() {
            if token == "{" {
                depth += 1;
                continue;
            }
            if token == "}" {
                if init == Some(depth) {
                    init = None;
                }
                depth = depth.checked_sub(1).ok_or("unbalanced MD6 declaration")?;
                continue;
            }
            if depth == 1 && token == "init" && tokens.get(i + 1).map(String::as_str) == Some("{") {
                init = Some(depth + 1);
            }
            if depth == 1
                && token == "jointInfos"
                && tokens.get(i + 1).map(String::as_str) == Some("{")
            {
                has_joint_info |= tokens.get(i + 2).is_some_and(|token| token != "}");
            }
            if (depth == 1 || init == Some(depth))
                && token == "calcRefBoundsFromJoints"
                && calc_ref_bounds_from_joints.is_none()
            {
                let value = tokens
                    .get(i + 1)
                    .map(String::as_str)
                    .ok_or("missing MD6 calcRefBoundsFromJoints")?;
                calc_ref_bounds_from_joints = Some(match value {
                    "true" => true,
                    "false" => false,
                    _ => value
                        .parse::<i32>()
                        .map(|integer| integer != 0)
                        .map_err(|_| "invalid MD6 calcRefBoundsFromJoints")?,
                });
            }
            if init != Some(depth) {
                continue;
            }
            if token == "skeleton" && skeleton.is_none() {
                skeleton = Some(
                    tokens
                        .get(i + 1)
                        .ok_or("missing MD6 skeleton name")?
                        .to_string(),
                );
            }
            if token == "ragdoll" && ragdoll.is_none() {
                ragdoll = tokens.get(i + 1).map(|name| name.to_string());
            }
            if token == "offset" && offset.is_none() {
                let mut values = Vec::new();
                let mut closed = false;
                for text in tokens.iter().skip(i + 1) {
                    for number in text.split(['(', ')', ',']).filter(|part| !part.is_empty()) {
                        values.push(
                            number
                                .parse::<f32>()
                                .map_err(|_| "invalid MD6 init offset")?,
                        );
                    }
                    if text.contains(')') {
                        closed = true;
                        break;
                    }
                }
                if !closed || values.len() != 3 || values.iter().any(|value| !value.is_finite()) {
                    return Err("invalid MD6 init offset".into());
                }
                offset = Some(values.try_into().map_err(|_| "invalid MD6 init offset")?);
            }
        }
        if depth != 0 {
            return Err("unbalanced MD6 declaration".into());
        }
        if skeleton.is_some()
            && offset.is_some()
            && ragdoll.is_some()
            && calc_ref_bounds_from_joints.is_some()
        {
            break;
        }
        let Some(parent) = parent else {
            break;
        };
        path = format!("generated/decls/md6def/{}.decl", tokens[parent]);
    }
    Ok((skeleton.is_some()
        || offset.is_some()
        || ragdoll.is_some()
        || calc_ref_bounds_from_joints.is_some())
    .then_some(SkeletonBinding {
        name: skeleton,
        offset,
        ragdoll,
        calc_ref_bounds_from_joints,
        has_joint_info,
    }))
}

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], String> {
        let end = self.at.checked_add(count).ok_or("MD6 offset overflow")?;
        let result = self
            .bytes
            .get(self.at..end)
            .ok_or_else(|| format!("MD6 data truncated at {} (need {count} bytes)", self.at))?;
        self.at = end;
        Ok(result)
    }
    fn u8(&mut self) -> Result<u8, String> {
        Ok(self.take(1)?[0])
    }
    fn array<const N: usize>(&mut self) -> Result<[u8; N], String> {
        self.take(N)?
            .try_into()
            .map_err(|_| format!("MD6 read was not {N} bytes"))
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.array()?))
    }
    fn u64(&mut self) -> Result<u64, String> {
        Ok(u64::from_le_bytes(self.array()?))
    }
    fn string(&mut self) -> Result<String, String> {
        let length = self.u32()? as usize;
        if length > 4096 {
            return Err(format!("MD6 string too long: {length}"));
        }
        let raw = self.take(length)?;
        Ok(std::str::from_utf8(raw)
            .map_err(|error| error.to_string())?
            .trim_end_matches('\0')
            .to_string())
    }
    fn signed_string(&mut self) -> Result<String, String> {
        let length = self.u32()? as i32;
        if length <= 0 {
            return Ok(String::new());
        }
        let raw = self.take(length as usize)?;
        Ok(std::str::from_utf8(raw)
            .map_err(|error| error.to_string())?
            .trim_end_matches('\0')
            .to_owned())
    }
    /// 25aa00 and 2538f0/2537d0. Auxiliary groups have no current consumer;
    /// bounds-check their actual serialized records without retaining bytes.
    fn model_tail(&mut self) -> Result<ModelTail, String> {
        let count = self.u32()? as usize;
        if count > (self.bytes.len() - self.at) / 16 {
            return Err("MD6 material-binding count exceeds data".into());
        }
        let mut material_bindings = Vec::new();
        material_bindings
            .try_reserve_exact(count)
            .map_err(|error| format!("MD6 material bindings: {error}"))?;
        for _ in 0..count {
            let material_path = self.signed_string()?;
            let words = [self.u32()?, self.u32()?, self.u32()?];
            material_bindings.push(MaterialBinding {
                material_path,
                words,
            });
        }
        let groups = self.u32()? as usize;
        if groups > (self.bytes.len() - self.at) / 8 {
            return Err("MD6 auxiliary-group count exceeds data".into());
        }
        for _ in 0..groups {
            let length = self.u32()? as i32; // 069340 serialized idStr.
            if length > 0 {
                self.take(length as usize)?;
            }
            let records = self.u32()? as usize;
            // Each 2537d0 record reads a u16, u32 and three floats.
            self.take(
                records
                    .checked_mul(18)
                    .ok_or("MD6 auxiliary-record size overflow")?,
            )?;
        }
        let load_flags = self.u8()? & 1;
        if self.take(4)? != b"MM6B" {
            return Err("MD6 closing magic missing".into());
        }
        Ok(ModelTail {
            material_bindings,
            load_flags,
        })
    }
}

pub fn inspect(bytes: &[u8]) -> Result<ModelInfo, String> {
    inspect_model::<true>(bytes, None)
}

fn check_model_acquisition(cancelled: Option<&dyn Fn() -> bool>) -> Result<(), String> {
    if cancelled.is_some_and(|stop| stop()) {
        return Err("compiled model acquisition cancelled".into());
    }
    Ok(())
}

fn model_f32(bytes: &[u8], at: usize, what: &str) -> Result<f32, String> {
    let raw = bytes
        .get(at..at + 4)
        .ok_or_else(|| format!("invalid MD6 {what}"))?;
    Ok(f32::from_le_bytes(
        raw.try_into().map_err(|_| format!("invalid MD6 {what}"))?,
    ))
}

fn inspect_model<const RENDER_DATA: bool>(
    bytes: &[u8],
    cancelled: Option<&dyn Fn() -> bool>,
) -> Result<ModelInfo, String> {
    check_model_acquisition(cancelled)?;
    let mut input = Reader { bytes, at: 0 };
    if input.take(4)? != b"MM6B" {
        return Err("not an MM6B model".into());
    }
    let source_name = input.string()?;
    // The original loader reads a 16-bit skeleton reference when a source
    // name is present; models without one proceed directly to bounds.
    let skeleton_reference = if !source_name.is_empty() {
        Some(u16::from_le_bytes(input.array()?))
    } else {
        None
    };
    let bounds_raw = input.take(24)?;
    let authored_bounds = [
        [
            model_f32(bounds_raw, 0, "bounds")?,
            model_f32(bounds_raw, 4, "bounds")?,
            model_f32(bounds_raw, 8, "bounds")?,
        ],
        [
            model_f32(bounds_raw, 12, "bounds")?,
            model_f32(bounds_raw, 16, "bounds")?,
            model_f32(bounds_raw, 20, "bounds")?,
        ],
    ];
    let surface_count = input.u32()? as usize;
    if surface_count > 256 {
        return Err(format!("invalid MD6 surface count: {surface_count}"));
    }
    let mut surfaces = Vec::with_capacity(surface_count);
    for number in 0..surface_count {
        check_model_acquisition(cancelled)?;
        let name = input.string()?;
        let material_path = input.string()?;
        input.take(4)?; // per-surface field at +0x30
        input.u8()?; // per-surface flag at +0x34
        input.take(4)?; // per-surface field at +0x38
        if input.take(4)? != b"BTRI" {
            return Err(format!("surface {number} missing BTRI"));
        }
        let version = input.u32()?;
        if version <= 0x0001_0001 {
            return Err(format!(
                "surface {number} uses unsupported BTRI version {version:#x}"
            ));
        }
        let cpu_vertex_declaration = input.u32()?;
        let gpu_vertex_declaration = input.u32()?;
        input.take(40)?; // BTRI v2 bounds and flags
        let vertex_count = input.u32()?;
        let gpu_buffer_size = input.u64()?;
        if vertex_count > 1_000_000 {
            return Err(format!("surface {number} vertex count too large"));
        }
        if gpu_buffer_size != 0 {
            return Err(format!(
                "surface {number} GPU stream layout not yet decoded"
            ));
        }
        // Byte counts are selected by CPU vertex declaration, as in the game
        // loader. These strides are validated against the following index and
        // per-surface records across the installed asset catalog.
        let stride = match cpu_vertex_declaration {
            9 => 36usize,
            10 => 44usize,
            other => {
                let candidates: Vec<_> = (24usize..=96)
                    .step_by(4)
                    .filter_map(|stride| {
                        let at = input
                            .at
                            .checked_add((vertex_count as usize).checked_mul(stride)?)?;
                        let raw = input.bytes.get(at..at + 4)?;
                        let count = u32::from_le_bytes(raw.try_into().ok()?);
                        (count <= 3_000_000 && count % 3 == 0).then_some((stride, count))
                    })
                    .collect();
                return Err(format!("surface {number} CPU vertex declaration {other} not yet decoded; index-count candidates={candidates:?}"));
            }
        };
        let vertex_bytes = input.take(
            (vertex_count as usize)
                .checked_mul(stride)
                .ok_or("MD6 vertex size overflow")?,
        )?;
        // The first CPU stream is a tightly packed XYZ position array. The
        // remaining declaration-specific attributes follow it in this file.
        let primary_stride = 12;
        let primary_len = vertex_count as usize * primary_stride;
        let (primary, secondary) = vertex_bytes.split_at(primary_len);
        let texcoord_stream = secondary
            .get(..(vertex_count as usize * 8))
            .ok_or("MD6 texture-coordinate stream truncated")?;
        let mut positions = Vec::with_capacity(vertex_count as usize);
        let mut uvs = if RENDER_DATA {
            Vec::with_capacity(vertex_count as usize)
        } else {
            Vec::new()
        };
        let mut packed_channels = Vec::with_capacity(vertex_count as usize);
        let mut skin_weights = Vec::with_capacity(vertex_count as usize);
        let mut skin_indices = Vec::with_capacity(vertex_count as usize);
        let normal_stream = &vertex_bytes[vertex_count as usize * 20..vertex_count as usize * 24];
        let tangent_stream = &vertex_bytes[vertex_count as usize * 24..vertex_count as usize * 28];
        let skin_stream = &vertex_bytes[vertex_count as usize * 28..];
        let skin_influences = if cpu_vertex_declaration == 9 { 4 } else { 8 };
        let mut geometry_valid = true;
        for (vertex_index, vertex) in primary.chunks_exact(primary_stride).enumerate() {
            let point = [
                model_f32(vertex, 0, "vertex")?,
                model_f32(vertex, 4, "vertex")?,
                model_f32(vertex, 8, "vertex")?,
            ];
            if !point
                .iter()
                .all(|value: &f32| value.is_finite() && value.abs() < 100_000.0)
            {
                geometry_valid = false;
            }
            if geometry_valid {
                positions.push(point);
            }
            // Live declarations 9/10: streams 0=position,1=UV0/UV1,
            // 2=normal,3=tangent,4=weights/indices (4 or 8 influences).
            let uv = &texcoord_stream[vertex_index * 8..vertex_index * 8 + 8];
            let u = half::f16::from_le_bytes([uv[0], uv[1]]);
            let v = half::f16::from_le_bytes([uv[2], uv[3]]);
            if !u.is_finite() || !v.is_finite() {
                return Err(format!("surface {number} has non-finite UV0"));
            }
            if geometry_valid {
                if RENDER_DATA {
                    uvs.push([u, v]);
                }
                let mut packed = [0; 12];
                packed[..4].copy_from_slice(&uv[4..8]);
                packed[4..8]
                    .copy_from_slice(&normal_stream[vertex_index * 4..vertex_index * 4 + 4]);
                packed[8..12]
                    .copy_from_slice(&tangent_stream[vertex_index * 4..vertex_index * 4 + 4]);
                packed_channels.push(packed);
                let width = skin_influences as usize;
                let skin = &skin_stream[vertex_index * width * 2..(vertex_index + 1) * width * 2];
                let mut weights = [0; 8];
                let mut joints = [0; 8];
                weights[..width].copy_from_slice(&skin[..width]);
                joints[..width].copy_from_slice(&skin[width..]);
                skin_weights.push(weights);
                skin_indices.push(joints);
            }
        }
        if !geometry_valid {
            positions.clear();
            uvs.clear();
            packed_channels.clear();
            skin_weights.clear();
            skin_indices.clear();
        }
        let index_count = input.u32()?;
        if index_count > 3_000_000 {
            return Err(format!("surface {number} index count too large"));
        }
        let indices = input.take(
            (index_count as usize)
                .checked_mul(2)
                .ok_or("MD6 index size overflow")?,
        )?;
        for pair in indices.chunks_exact(2) {
            if u16::from_le_bytes(pair.try_into().map_err(|_| "invalid MD6 index")?) as u32
                >= vertex_count
            {
                return Err(format!("surface {number} index exceeds vertex count"));
            }
        }
        let indices = if RENDER_DATA {
            indices
                .chunks_exact(2)
                .map(|pair| -> Result<u16, &'static str> {
                    Ok(u16::from_le_bytes(
                        pair.try_into().map_err(|_| "invalid MD6 index")?,
                    ))
                })
                .collect::<Result<Vec<_>, _>>()?
        } else {
            Vec::new()
        };
        input.take(28)?; // six bounds floats and one extent field
        let attachment_count = input.u32()?;
        if attachment_count > 100_000 {
            return Err(format!("surface {number} attachment count too large"));
        }
        input.take(
            (attachment_count as usize)
                .checked_mul(12)
                .ok_or("MD6 attachment size overflow")?,
        )?;
        let matrix_offset = input.u32()?; // +5c, published as cb_mtxOffset by 25e4d0.
        input.take(44)?;
        surfaces.push(SurfaceInfo {
            name,
            material_path,
            cpu_vertex_declaration,
            gpu_vertex_declaration,
            vertex_count,
            index_count,
            attachment_count,
            positions,
            uvs,
            packed_channels,
            skin_influences,
            skin_weights,
            skin_indices,
            matrix_offset,
            indices,
        });
    }
    check_model_acquisition(cancelled)?;
    let bytes_after_surfaces = bytes.len() - input.at;
    let tail = if bytes_after_surfaces == 0 {
        None
    } else {
        Some(input.model_tail()?)
    };
    let margin = (0..3)
        .map(|axis| authored_bounds[1][axis] - authored_bounds[0][axis])
        .fold(0.0f32, f32::max)
        .max(1.0)
        * 0.02;
    let has_decoded_geometry = authored_bounds
        .iter()
        .flatten()
        .all(|value| value.is_finite())
        && surfaces.iter().all(|surface| {
            surface.vertex_count == 0
                || (!surface.positions.is_empty()
                    && surface.positions.iter().all(|point| {
                        (0..3).all(|axis| {
                            point[axis] >= authored_bounds[0][axis] - margin
                                && point[axis] <= authored_bounds[1][axis] + margin
                        })
                    }))
        });
    Ok(ModelInfo {
        surfaces,
        bytes_after_surfaces,
        tail,
        has_skeleton: !source_name.is_empty(),
        skeleton_name: source_name,
        skeleton_reference,
        has_decoded_geometry,
        authored_bounds,
    })
}

/// Installed BMD6 acquisition. Preparation scopes share decoded identities
/// explicitly; an additional process-wide registry was removed after the
/// four-map comparison saved no reads or decodes.
mod acquisition {
    use super::ModelInfo;

    pub(super) fn decoded<const RENDER_DATA: bool>(
        catalog: &crate::archive::Catalog,
        path: &str,
        cancelled: Option<&dyn Fn() -> bool>,
    ) -> Result<ModelInfo, String> {
        let bytes = catalog
            .read_cancellable(path, cancelled)
            .map_err(|error| error.to_string())?
            .ok_or_else(|| format!("{path} is absent"))?;
        let model = super::inspect_model::<RENDER_DATA>(&bytes, cancelled)?;
        if model.tail.is_none() {
            return Err(format!(
                "{path}: installed MD6 resource has no closing tail"
            ));
        }
        Ok(model)
    }
}

/// Bind-pose streams for an already-published usable mesh. Render-only
/// UV/index arrays are deliberately absent from this acquisition.
pub(crate) struct SkinModel(std::sync::Arc<ModelInfo>);

impl SkinModel {
    pub(crate) fn surfaces(&self) -> &[SurfaceInfo] {
        &self.0.surfaces
    }
}

/// Preparation-scoped references to shared immutable MD6 models.
pub(crate) struct ModelSources {
    catalog: u64,
    share: bool,
    models: hashbrown::HashMap<String, std::sync::Arc<ModelInfo>>,
    paths: hashbrown::HashMap<String, String>,
}
impl ModelSources {
    pub(crate) fn new(catalog: &crate::archive::Catalog) -> Self {
        Self {
            catalog: catalog.identity(),
            share: !catalog.has_overlays(),
            models: Default::default(),
            paths: Default::default(),
        }
    }

    pub(crate) fn acquire(
        &mut self,
        catalog: &crate::archive::Catalog,
        resource: &str,
    ) -> Result<std::sync::Arc<ModelInfo>, String> {
        self.acquire_resolved::<true>(catalog, resource, None, || None)
    }

    pub(crate) fn acquire_skin_for_rig(
        catalog: &crate::archive::Catalog,
        resource: &str,
        rig: &crate::assets::animation_rig::Rig,
        cancelled: Option<&dyn Fn() -> bool>,
    ) -> Result<SkinModel, String> {
        let admitted = || rig.model_reference().compiled_mesh();
        // This short scope cannot mix skin-only entries with render consumers.
        let mut sources = Self::new(catalog);
        let model = sources.acquire_resolved::<false>(catalog, resource, cancelled, admitted)?;
        Ok(SkinModel(model))
    }

    fn acquire_resolved<const RENDER_DATA: bool>(
        &mut self,
        catalog: &crate::archive::Catalog,
        resource: &str,
        cancelled: Option<&dyn Fn() -> bool>,
        admitted_mesh: impl FnOnce() -> Option<String>,
    ) -> Result<std::sync::Arc<ModelInfo>, String> {
        check_model_acquisition(cancelled)?;
        if self.catalog != catalog.identity() {
            self.models.clear();
            self.paths.clear();
            self.catalog = catalog.identity();
            self.share = !catalog.has_overlays();
        }
        if self.share {
            if let Some(model) = self
                .paths
                .get(resource)
                .and_then(|path| self.models.get(path))
            {
                return Ok(model.clone());
            }
        }
        let admitted = if self.share { admitted_mesh() } else { None };
        let path = match admitted {
            Some(path) => path,
            None => resolve_mesh_with(
                resource,
                |decl| {
                    catalog
                        .read_cancellable(decl, cancelled)
                        .ok()
                        .flatten()
                        .map(|bytes| crate::assets::declaration_texts::adopt_utf8(bytes, "md6"))
                },
                |declaration, source, mesh| {
                    let name =
                        compiled_mesh_name(source).ok_or("selected MD6 mesh has no source name")?;
                    match cloth::select_base(catalog, declaration, source, name, 0, cancelled)? {
                    None => Ok(mesh),
                    Some(Some(base)) => Ok(base),
                    Some(None) => Err(format!("{declaration}: cloth-only model requires the unimplemented cloth runtime; no standard skinned projection")),
                }
                },
            )?,
        };
        // A validated alias resolves to the same catalog identity despite
        // differences in ASCII case or slash direction (140140da0/140140de0).
        let key = if path
            .bytes()
            .all(|byte| byte != b'\\' && !byte.is_ascii_uppercase())
        {
            std::borrow::Cow::Borrowed(path.as_str())
        } else {
            let mut normalized = path.replace('\\', "/");
            normalized.make_ascii_lowercase();
            std::borrow::Cow::Owned(normalized)
        };
        if self.share {
            if let Some(model) = self.models.get(key.as_ref()) {
                let model = model.clone();
                self.paths.insert(resource.to_owned(), key.into_owned());
                return Ok(model);
            }
        }
        let decoded = acquisition::decoded::<RENDER_DATA>(catalog, &path, cancelled)?;
        check_model_acquisition(cancelled)?;
        let model = std::sync::Arc::new(decoded);
        if self.share {
            let key = key.into_owned();
            self.models.insert(key.clone(), model.clone());
            self.paths.insert(resource.to_owned(), key);
        }
        Ok(model)
    }
}
