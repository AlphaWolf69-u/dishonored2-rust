//! Resolve a Void material's base-colour image from its text declaration.

/// Material-list selection in 1403386a0. The thresholds are the renderer's
/// ten runtime sort values (140351210), not enum ordinals. stageSortAdjust
/// participates in list selection even though constructor flags use stageSort
/// alone. The caller supplies finalized material fields and slot12 presence.
pub fn draw_bucket(
    flags_48: u8,
    flags_4a: u8,
    flags_4b: u8,
    slot12_present: bool,
    stage_sort: [f32; 2],
    thresholds: [f32; 10],
) -> u8 {
    let hair = flags_4a & 0x10 != 0;
    if slot12_present && !hair {
        return 0x25;
    }
    if flags_48 & 0x80 != 0 {
        return 0x2a;
    }
    if hair {
        return 0x36;
    }
    if matches!(flags_4b & 3, 1 | 2) {
        return 0x29;
    }
    let decal_type = (flags_4a >> 2) & 3;
    if flags_48 & 0x10 != 0 {
        return if matches!(decal_type, 0 | 3) {
            0x23
        } else {
            0x37
        };
    }
    let value = stage_sort[1] + stage_sort[0];
    if value < thresholds[0] {
        return if flags_4b & 0x80 != 0 { 0x37 } else { 0x23 };
    }
    for (index, bucket) in [
        (1, 0x26),
        (2, 0x32),
        (3, 0x33),
        (5, 0x34),
        (4, 0x2d),
        (6, 0x37),
        (7, 0x35),
        (8, 0x38),
        (9, 0x39),
    ] {
        if value < thresholds[index] {
            return bucket;
        }
    }
    0x41
}

/// Ordinary material constructor's three banks (1402d66a0..1402d66f0).
/// GetInteger reads the unmodified material block/registered defaults here,
/// not the later pass-specialized dictionary. Bank2 is the world +0x250 bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstancingBankOverride {
    Unchanged,
    Direct,
    Multi,
}

pub fn instancing_bank_override(
    bank: u8,
    use_multi: bool,
    use_direct: bool,
) -> Result<Option<InstancingBankOverride>, String> {
    match bank {
        0 => Ok(Some(InstancingBankOverride::Unchanged)),
        1 if use_multi => Ok(None),
        1 => Ok(Some(InstancingBankOverride::Direct)),
        2 if use_direct => Ok(None),
        2 => Ok(Some(InstancingBankOverride::Multi)),
        _ => Err("material has exactly three instancing banks".into()),
    }
}

/// The source of a shadow shader specialization, not an engine pointer or a
/// RenderDoc resource number. Compile `isShadow` and, when enabled, `isCloth`
/// against this source before publishing an executable program bank.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowProgramSource {
    Disabled,
    Authored,
    MainProgram,
}

/// FUN_1402c3bc0's first render-target blend-enable bit. Blend operations do
/// not participate: ONE/ZERO for both colour and alpha disables blending.
/// This also defines the bit consumed at material +0x2c8 by 1402d5210.
pub fn blend_enabled(state: u32) -> bool {
    state & 0x1e != 2 || state & 0x1e0 != 0 || state & 0x7800 != 0x800 || state & 0x78000 != 0
}

/// FUN_1402d5210 at 1402d686d..1402d68bb and 1402d6924..1402d694d:
/// a blended decal of type
/// 0 or 3 does NOT specialize isAlpha. isDecal is main-program fallback
/// handle 14229d200 (name node 14229d1f0); decalType is the material-only
/// handle 14229d1e0 (node 14229d1d0), masked to two bits in +0x4a.
/// The caller supplies the already-derived first render-target blend flag.
pub fn shadow_is_alpha(
    main_blend_state: u32,
    is_decal: bool,
    decal_type: u32,
    sky_type: u32,
) -> bool {
    let suppress_decal = is_decal && matches!(decal_type & 3, 0 | 3);
    main_blend_state & 1 != 0 && !suppress_decal && sky_type & 3 == 0
}

/// Runtime material class at 1402d6e59..1402d6ee8. `implicit_main`
/// is the initial MAIN HasParm miss (the constructor's bVar5), not a missing
/// compiled shader. `invisible` is GetInteger with the MAIN RPD fallback.
/// Editor/reload paths that retain an existing class are outside this helper.
pub fn material_program_class(
    main_present: bool,
    implicit_main: bool,
    main_blend_state: u32,
    invisible: bool,
) -> u8 {
    let blended = main_blend_state & 1 != 0;
    if !main_present || invisible || (implicit_main && blended) {
        1
    } else if blended {
        2
    } else {
        3
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MaterialProgramFinalization {
    /// Slots cleared in EACH of the three 22-entry native banks.
    pub clear_slots: u32,
    /// Class 1 clears pointers but, unlike the second branch, retains +0x48 bit0.
    pub clear_shadow_flag: bool,
}

/// Exact three-bank finalization at 1402d6eec..1402d6f39. This runs AFTER
/// selecting/compiling the sources, including authored shadow overrides.
/// Slot 11 (cloth) is not slot 10 (rigid) and is not cleared by this loop.
pub fn finalize_material_programs(
    material_class: u8,
    hair_type: bool,
    sky_type: u32,
) -> MaterialProgramFinalization {
    if material_class & 3 == 1 {
        MaterialProgramFinalization {
            clear_slots: (1 << 0) | (1 << 4) | (1 << 10),
            clear_shadow_flag: false,
        }
    } else if (material_class & 3 == 2 && !hair_type) || sky_type & 3 == 1 {
        MaterialProgramFinalization {
            clear_slots: 1 << 10,
            clear_shadow_flag: true,
        }
    } else {
        MaterialProgramFinalization {
            clear_slots: 0,
            clear_shadow_flag: false,
        }
    }
}

/// FUN_1402d5210's source resolution for slots 10 and 11 only
/// (1402d615f..1402d6288). This is not shader compilation or vertex-format
/// classification; alpha testing and custom vertex code still belong to the
/// chosen source. `override_present` distinguishes an authored null program
/// from an absent declaration, as the original HasParm test does.
/// `is_decal` is material +0x48 bit4 (handle14229d200), which suppresses
/// ALL slots except 0/6 before HasParm. It is NOT the invisible option.
/// `hair_type` is DAT_14229d340 (node 14229d330 -> "hairType" at
/// 141b17ec0), material +0x4a bit 4. It is NOT "skyType": that distinct
/// node 14229d350/handle14229d360 points to 141b17ed0.
pub fn shadow_program_source(
    cloth_slot: bool,
    no_shadow: bool,
    is_decal: bool,
    override_present: bool,
    hair_type: bool,
    main_blend_state: u32,
    cloth_enabled: bool,
) -> ShadowProgramSource {
    // The noShadow test is on slot 10 only. Do not silently extend it to the
    // authored cloth bank: the original loop handles that bank separately.
    if is_decal || (!cloth_slot && no_shadow) {
        return ShadowProgramSource::Disabled;
    }
    if override_present {
        return ShadowProgramSource::Authored;
    }
    if (hair_type || !blend_enabled(main_blend_state)) && (!cloth_slot || cloth_enabled) {
        ShadowProgramSource::MainProgram
    } else {
        ShadowProgramSource::Disabled
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transparency {
    Opaque,
    Cutout,
    Coverage,
    Blend,
}

/// The serialized NULL sentinel has no material resource. Valid declarations
/// must pass through program/option admission, regardless of their path: the
/// game uses template colour materials for visible backing geometry too.
pub fn is_null_material(path: &str) -> bool {
    path.eq_ignore_ascii_case("NULL")
}

/// A material declaration's text, or the definition the decl manager gives
/// a missing one. 1402d7600 (idMaterial default definition) strips a
/// `.material` extension and, except for `fonts/` names, fills the installed
/// `default.material` template (1402d4710) with that name as its diffusemap.
pub fn declaration(catalog: &crate::archive::Catalog, name: &str) -> Result<Vec<u8>, String> {
    let path = format!(
        "generated/decls/material/{}.decl",
        name.to_ascii_lowercase()
    );
    if let Some(bytes) = catalog.read(&path).map_err(|error| error.to_string())? {
        return Ok(bytes);
    }
    let stripped = name
        .len()
        .checked_sub(".material".len())
        .filter(|&at| name.is_char_boundary(at) && name[at..].eq_ignore_ascii_case(".material"))
        .map_or(name, |at| &name[..at]);
    let valid = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '/' | '\\' | '_');
    if name
        .get(..6)
        .is_some_and(|prefix| prefix.eq_ignore_ascii_case("fonts/"))
        && name.chars().all(valid)
    {
        return Err(format!("implicit font material is not ported: {name}"));
    }
    let template = catalog
        .read("generated/decls/material/default.material.decl")
        .map_err(|error| error.to_string())?
        .ok_or("default.material declaration is not installed")?;
    let text =
        String::from_utf8(template).map_err(|_| "default.material is not UTF-8".to_owned())?;
    if !text.contains("##PLACEHOLDERNAME##") {
        return Err("default.material has no texture placeholder".into());
    }
    Ok(text
        .replacen("##PLACEHOLDERNAME##", stripped, 1)
        .into_bytes())
}

/// Screen gates are distant-view impostors. Their material's black diffusemap
/// is a placeholder for a particle shader with distance fade and fx/diffuse.
/// The viewer loads the full level, so these impostors must not be drawn over it.
pub fn is_screen_gate_impostor(path: &str, bytes: &[u8]) -> bool {
    let text = crate::entities::declaration_text(bytes);
    path.contains("/optim/screen_gates/")
        && text.lines().any(|line| {
            let mut fields = line.split_whitespace();
            fields.next() == Some("fx/opt/view_dependent_fade") && fields.next() == Some("1")
        })
        && text
            .lines()
            .any(|line| line.trim_start().starts_with("fx/diffuse"))
}

pub fn transparency(bytes: &[u8]) -> Transparency {
    transparency_with_program(bytes, &[])
}

/// Render-program declarations contain default options, parms and state before
/// their HLSL blocks. A material need not repeat the program's blend state.
fn render_fields(bytes: &[u8]) -> hashbrown::HashMap<String, String> {
    let text = crate::entities::declaration_text(bytes);
    let mut values = hashbrown::HashMap::new();
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let mut fields = line.split_whitespace();
        let Some(key) = fields.next() else { continue };
        if key.to_ascii_lowercase().starts_with("hlsl_") {
            break;
        }
        if let Some(value) = fields.next() {
            values.insert(key.to_ascii_lowercase(), value.to_ascii_lowercase());
        }
    }
    values
}

/// Material-only numeric Option overrides. RPD defaults remain a fallback;
/// flattening program source text here would override its compiled defaults.
/// The declaration registry, not spelling or texture values, determines kind.
pub fn material_option_parameters(
    bytes: &[u8],
    is_option: impl FnMut(&str) -> bool,
) -> Result<Vec<(String, i32)>, String> {
    // Native FUN_1403446d0 reads tokens, not lines. In real materials an
    // alphaTest pair may share a line with hasBumpMap; dropping the latter
    // selects a nonexistent specialization and blocks the whole shadow bank.
    crate::entities::material_integer_parameters(
        &crate::entities::declaration_text(bytes),
        is_option,
    )
}

/// Slot 10's numeric overrides, after reading the UNMODIFIED material block.
/// 1402d68bb..1402d697d computes noScreenShadows from isAlpha OR the selected
/// source's noScreenShadows/translucency_hq/enable/translucency/enable options.
/// The caller resolves those fallbacks before this function overwrites keys.
/// Alpha-test bit 0 instead comes from MAIN (material +0x4b bit 4).
/// This is not the complete parameter-block parser or the three-row bank.
pub fn rigid_shadow_option_parameters(
    bytes: &[u8],
    alpha_test: i32,
    is_alpha: bool,
    no_screen_shadows: bool,
    is_option: impl FnMut(&str) -> bool,
) -> Result<Vec<(String, i32)>, String> {
    let mut options = material_option_parameters(bytes, is_option)?;
    // Last-wins overrides; signature order comes from the program handles.
    options.push(("isAlpha".into(), i32::from(is_alpha)));
    options.push(("noScreenShadows".into(), i32::from(no_screen_shadows)));
    options.push(("isShadow".into(), 1));
    if alpha_test & 1 != 0 {
        options.push(("forcePixelShader".into(), 1));
    }
    Ok(options)
}

/// FUN_1402c4a70 token values; FUN_1402c3bc0 defaults bits 24..25 to 2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CullMode {
    None = 0,
    Front = 1,
    Back = 2,
}

pub fn parse_cull_mode(token: &str) -> Result<CullMode, String> {
    match token.to_ascii_uppercase().as_str() {
        "NONE" => Ok(CullMode::None),
        "FRONT" => Ok(CullMode::Front),
        "BACK" => Ok(CullMode::Back),
        _ => Err(format!("bad cull mode {token}")),
    }
}

pub fn cull_mode_with_program(bytes: &[u8], program: &[u8]) -> Result<CullMode, String> {
    let mut values = render_fields(program);
    let mut authored = render_fields(bytes);
    // FUN_1402d7b30 converts these legacy raster aliases, not twoSidedLighting.
    if authored
        .get("version")
        .and_then(|v| v.parse::<u32>().ok())
        .is_some_and(|v| v < 3)
    {
        if authored.get("twosided").is_some_and(|v| v == "1") {
            authored.insert("cull".into(), "none".into());
        }
        if authored.get("backsided").is_some_and(|v| v == "1") {
            authored.insert("cull".into(), "front".into());
        }
    }
    values.extend(authored);
    values
        .get("cull")
        .map_or(Ok(CullMode::Back), |v| parse_cull_mode(v))
}

pub fn program_option(bytes: &[u8], program: &[u8], key: &str) -> bool {
    let mut values = render_fields(program);
    values.extend(render_fields(bytes));
    values
        .get(&key.to_ascii_lowercase())
        .is_some_and(|v| v == "1")
}

/// FUN_1402c4630: uppercase, repeatedly remove leading GL_, then resolve the
/// original ten factors. FUN_140145120's prefix removal is equivalent to this
/// strip_prefix loop; it does not remove GL_ in the middle of a token.
pub fn parse_blend_factor(token: &str) -> Result<u32, String> {
    let upper = token.to_ascii_uppercase();
    let mut token = upper.as_str();
    while let Some(rest) = token.strip_prefix("GL_") {
        token = rest;
    }
    match token {
        "ZERO" => Ok(0),
        "ONE" => Ok(1),
        "SRC_COLOR" => Ok(2),
        "ONE_MINUS_SRC_COLOR" => Ok(3),
        "SRC_ALPHA" => Ok(4),
        "ONE_MINUS_SRC_ALPHA" => Ok(5),
        "DST_ALPHA" => Ok(6),
        "ONE_MINUS_DST_ALPHA" => Ok(7),
        "DST_COLOR" => Ok(8),
        "ONE_MINUS_DST_COLOR" => Ok(9),
        _ => Err(format!("bad blend mode {token}")),
    }
}

/// The factor fields consumed by FUN_1402d5210's shadow-source selector.
/// FUN_1402c3bc0 initializes each target to 0x01e00802 and applies program
/// state followed by material overrides. Sort, operations and alpha coverage
/// do NOT enable blending. This is not the complete nine-word raster state.
pub fn shadow_blend_factor_state(bytes: &[u8], program: &[u8]) -> Result<u32, String> {
    shadow_blend_factor_overrides(shadow_blend_factor_overrides(0x01e0_0802, program)?, bytes)
}

/// Apply material render-state overrides to the actual MAIN RPD state.
/// The source-text wrapper above is useful without a resident library, but
/// production must not replace the serialized program's state with defaults.
pub fn shadow_blend_factor_overrides(mut word: u32, source: &[u8]) -> Result<u32, String> {
    let text = crate::entities::declaration_text(source);
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let mut tokens = line.split_whitespace();
        let Some(key) = tokens.next() else {
            continue;
        };
        let key = key.to_ascii_lowercase();
        if key.starts_with("hlsl_") {
            break;
        }
        let (mask, shift) = match key.as_str() {
            "blend" => (0x1fe, 1),
            "alphablend" => (0x7f800, 11),
            _ => continue,
        };
        let mut a = parse_blend_factor(
            tokens
                .next()
                .ok_or_else(|| format!("missing {key} source factor"))?,
        )?;
        let mut b = parse_blend_factor(
            tokens
                .next()
                .ok_or_else(|| format!("missing {key} destination factor"))?,
        )?;
        if key == "alphablend" {
            // Machine code at 1402c3ef6..3f38 / 3f60..3fa2 proves
            // colour->alpha substitution after each diagnostic call.
            // Ghidra wrongly treats those calls as noreturn; 140166830
            // is a returning no-op in this executable, so no log is needed.
            let alpha = |factor| match factor {
                2 => 4,
                3 => 5,
                8 => 6,
                9 => 7,
                _ => factor,
            };
            a = alpha(a);
            b = alpha(b);
        }
        word = (word & !mask) | ((a | (b << 4)) << shift);
    }
    word = (word & !1) | u32::from(blend_enabled(word));
    Ok(word)
}

/// Preserve a material's authored program override presence, including a
/// quoted empty value. FUN_140343c90's HasParm distinguishes absent and null;
/// render-program defaults do not create an authored shadow override.
pub fn authored_program_override(bytes: &[u8], key: &str) -> Option<String> {
    render_fields(bytes)
        .get(&key.to_ascii_lowercase())
        .map(|value| value.trim_matches('"').to_owned())
}

/// Inputs resolved by FUN_1402d5210 for the original rigid shadow bank.
/// This records source selection, not a guess about an arbitrary vertex shader.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShadowSourceInputs {
    pub source: ShadowProgramSource,
    pub cloth_source: ShadowProgramSource,
    /// Source option behind material +0x49 bit 0 (slot 4), NOT alphaTest.
    pub enable_refraction: bool,
    /// Source option behind material +0x49 bit 1, consumed by shadow bias.
    pub translucency_hq: bool,
    /// Low bit of materialEffects/enable, material +0x49 bit 6.
    /// The actual specialized override banks still must be compiled.
    pub material_effects: bool,
    pub override_program: Option<String>,
    pub cloth_override_program: Option<String>,
    pub main_blend_state: u32,
    /// Actual MAIN definition inherited by the material's drawing-state block
    /// (1402d662d -> 1402c3bc0, material +0x2c8). A textual source-only parse
    /// cannot supply the registered program's other eight words.
    pub main_render_state: Option<crate::render_state::RenderState>,
    pub hair_type: bool,
    pub sky_type: u32,
    pub is_cloth: bool,
    pub use_skinning: bool,
    pub use_skinning8: bool,
    /// MAIN-fallback needsWind, handle14229d220/node14229d210; +0x48 bit6.
    /// This controls world auxiliary records, not an inferred shader family.
    pub needs_wind: bool,
}

pub fn shadow_source_inputs(bytes: &[u8], program: &[u8]) -> Result<ShadowSourceInputs, String> {
    let mut values = render_fields(program);
    values.extend(render_fields(bytes));
    let integer = |key: &str| -> Result<i32, String> {
        values.get(key).map_or(Ok(0), |value| {
            value
                .parse::<i32>()
                .map_err(|_| format!("unsupported shadow parameter {key}={value}"))
        })
    };
    let no_shadow = integer("noshadow")? != 0;
    let is_decal = integer("isdecal")? & 1 != 0;
    // Constructor masks bit 0 of hairType and the two low bits of skyType.
    let hair_type = integer("hairtype")? & 1 != 0;
    let sky_type = integer("skytype")? as u32 & 3;
    let is_cloth = integer("iscloth")? & 1 != 0;
    let main_blend_state = shadow_blend_factor_state(bytes, program)?;
    let override_program = authored_program_override(bytes, "shadowProgram");
    let cloth_override_program = authored_program_override(bytes, "shadowClothProgram");
    let source = shadow_program_source(
        false,
        no_shadow,
        is_decal,
        override_program.is_some(),
        hair_type,
        main_blend_state,
        is_cloth,
    );
    let cloth_source = shadow_program_source(
        true,
        no_shadow,
        is_decal,
        cloth_override_program.is_some(),
        hair_type,
        main_blend_state,
        is_cloth,
    );
    Ok(ShadowSourceInputs {
        source,
        cloth_source,
        enable_refraction: integer("alpha/enablerefraction")? != 0,
        translucency_hq: integer("translucency_hq/enable")? != 0,
        material_effects: integer("materialeffects/enable")? & 1 != 0,
        override_program,
        cloth_override_program,
        main_blend_state,
        main_render_state: None,
        hair_type,
        sky_type,
        is_cloth,
        use_skinning: integer("useskinning")? != 0,
        use_skinning8: integer("useskinning8")? != 0,
        needs_wind: integer("needswind")? & 1 != 0,
    })
}

impl ShadowSourceInputs {
    /// FUN_1402996f0 copies material +0x2c8's nine words, changes winding from
    /// object +0x10, then calls 140293470. Do not replace inherited cull,
    /// stencil or depth fields with the shadow program's/default state.
    pub fn world_draw_state(
        &self,
        surface_flags: u8,
        depth_bias: f32,
        slope_scale: f32,
        clamp: f32,
        depth_clip: u8,
    ) -> Result<crate::render_state::RenderState, String> {
        let state = self
            .main_render_state
            .ok_or("game world shadow material has no resolved MAIN drawing state")?;
        Ok(crate::render_state::world_shadow_draw_state(
            state,
            surface_flags,
            depth_bias,
            slope_scale,
            clamp,
            depth_clip,
        ))
    }

    /// The two +0x48 bits read by FUN_1402996f0's world gather. The parser
    /// sets bit 6 from the low bit of needsWind (FUN_1402d5210;
    /// analysis/decompiled/chunk_000113.c:2021–2022),
    /// and finalization sets bit 0 from the ACTUAL base shadow program pointer
    /// at material +0xf0 (not the world bank +0x250 or a resident-cache hit).
    /// The owner supplies pointer existence; missing serialized bytecode is
    /// not evidence of a null pointer. All unrelated material bits survive.
    pub fn shadow_gather_flags48(&self, existing: u8, base_shadow_program_exists: bool) -> u8 {
        (existing & !0x41) | u8::from(base_shadow_program_exists) | (u8::from(self.needs_wind) << 6)
    }

    /// The three material +0x49 bits consumed by the native depth/shadow draw
    /// selectors. 1402d5210 reads Alpha/EnableRefraction in slot 4 via
    /// handle 14229d580, translucency_hq/enable via 14229d700, and
    /// materialEffects/enable via 14229d5a0 before constructing effect banks.
    /// This does not synthesize program handles or claim a complete runtime
    /// material flags byte: the other bits belong to different draw paths.
    pub fn shadow_draw_flags49(&self) -> u8 {
        u8::from(self.enable_refraction)
            | (u8::from(self.translucency_hq) << 1)
            | (u8::from(self.material_effects) << 6)
    }
}

pub fn transparency_with_program(bytes: &[u8], program: &[u8]) -> Transparency {
    let mut values = render_fields(program);
    values.extend(render_fields(bytes));
    let cutout = values.get("alphatest").is_some_and(|v| v == "1");
    let sort = values.get("stagesort").map(String::as_str);
    // Explicit blend state is independent of stage ordering. In particular,
    // arkDecal defaults to SRC_ALPHA even if a material changes stageSort.
    let blend = values.get("blend").map_or(
        matches!(sort, Some("sorttrans" | "sortwater" | "sortdecal")),
        // ONE/ONE_MINUS_SRC_ALPHA (arkInGameIggy) is blended too. The
        //native factor parser also distinguishes explicit ONE/ZERO, which
        //must remain opaque even when a sort bucket suggests transparency.
        |_| shadow_blend_factor_state(bytes, program).is_ok_and(blend_enabled),
    );
    if blend {
        Transparency::Blend
    } else if sort == Some("sortcoverage") {
        Transparency::Coverage
    } else if cutout {
        Transparency::Cutout
    } else {
        Transparency::Opaque
    }
}

/// FUN_140141ad0: any dot after the last separator suppresses the extension.
/// Options such as `$nomips` stay part of the source name.
pub fn append_default_extension(name: &str, extension: &str) -> String {
    if name
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or(name)
        .contains('.')
    {
        name.to_owned()
    } else {
        format!(
            "{name}{}{extension}",
            if extension.starts_with('.') { "" } else { "." }
        )
    }
}

/// FUN_1402f1480's constant-color token spelling and FUN_1402ebcd0's suffix.
/// Unsupported image-program branches are not mapped to guessed filenames.
pub fn image_source_name(name: &str) -> Option<String> {
    let name = name.trim().trim_matches('"');
    if name
        .get(..4)
        .is_some_and(|v| v.eq_ignore_ascii_case("ipr_"))
    {
        let (function, args) = name.split_once('(')?;
        if !function.eq_ignore_ascii_case("ipr_constantcolor") {
            return None;
        }
        let args: Vec<_> = args.strip_suffix(')')?.split(',').map(str::trim).collect();
        if args.len() != 4
            || args.iter().any(|v| {
                v.starts_with('-')
                    || v.starts_with('+')
                    || v.parse::<f32>().ok().is_none_or(|f| !f.is_finite())
            })
        {
            return None;
        }
        Some(format!(
            "{function}( {}, {}, {}, {}).imageprog",
            args[0], args[1], args[2], args[3]
        ))
    } else if !name.is_empty() && !name.starts_with('_') && !name.starts_with('#') {
        Some(append_default_extension(name, "tga"))
    } else {
        None
    }
}

/// FUN_1402f1480's constant-color generation branch: truncate float*255,
/// clamp bytes, and repeat the pixel across a 4x4 RGBA8 image. The finite
/// representable-input guard belongs to this Rust boundary, not native parsing.
pub fn constant_color_pixels(color: [f32; 4]) -> Option<[u8; 64]> {
    let scaled = color.map(|value| value * 255.0);
    if scaled
        .iter()
        .any(|&v| !v.is_finite() || !(-2147483648.0..2147483648.0).contains(&v))
    {
        return None;
    }
    let pixel = scaled.map(|value| (value as i32).clamp(0, 255) as u8);
    Some(std::array::from_fn(|i| pixel[i % 4]))
}

// Host scope for the 140060180 material purge. Session material metadata is
// retained by its own owner and reported separately at level release.
static MATERIAL_HISTORY_SCOPES: crate::loading::CatalogHistoryScopes =
    crate::loading::CatalogHistoryScopes::new();
pub(crate) struct MaterialHistoryLease(std::sync::Arc<crate::archive::Catalog>);
impl MaterialHistoryLease {
    pub(crate) fn acquire(
        catalog: &std::sync::Arc<crate::archive::Catalog>,
    ) -> std::sync::Arc<Self> {
        MATERIAL_HISTORY_SCOPES.acquire(catalog.identity());
        std::sync::Arc::new(Self(catalog.clone()))
    }
}
impl Drop for MaterialHistoryLease {
    fn drop(&mut self) {
        let catalog = self.0.identity();
        MATERIAL_HISTORY_SCOPES.release(catalog, || {
            let trace = std::env::var_os("DH2_DEBUG_LOAD_TIMING").is_some_and(|v| v == "1");
            let start = trace.then(crate::loading::thread_cycles).flatten();
            let retained = crate::assets::camera_blur::retained_material_paths(&self.0);
            let (count, bytes, slots, _) = crate::loading::retain_catalog_kind(catalog, "material", |path| retained.contains(path));
            if trace {
                let cycles = start.zip(crate::loading::thread_cycles()).map_or(0, |(a,b)| b.saturating_sub(a));
                eprintln!("MEMORY material history release: entries={count} path_capacity_bytes={bytes} slots={slots} retained={} cycles={cycles} catalog={catalog}", retained.len());
            }
        });
    }
}

/// Prefer the source->compiled mapping stored by the game itself.
pub fn compiled_image_stem(catalog: &crate::archive::Catalog, name: &str) -> Option<String> {
    if name.trim().eq_ignore_ascii_case("_defaultCube") {
        return Some("_defaultCube".into());
    }
    if matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "_default" | "_black" | "_white"
    ) {
        return Some(name.trim().to_ascii_lowercase());
    }
    if name
        .trim()
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case("ipr_"))
    {
        if let Some(resource) = catalog.image_program_resource(name) {
            return Some(resource.into());
        }
    }
    if let Some(source) = image_source_name(name) {
        if let Some(resource) = catalog.image_resource(&source) {
            return Some(resource.to_owned());
        }
    }
    // Older extensionless ordinary resources remain valid. Do not discard
    // unresolved options or invent a compiled image-program filename.
    if name.contains('$')
        || name
            .get(..4)
            .is_some_and(|v| v.eq_ignore_ascii_case("ipr_"))
    {
        return None;
    }
    let declaration = format!("diffusemap {name}");
    diffuse_image(declaration.as_bytes())?
        .strip_suffix("_mip0")
        .map(canonical_image_key)
}

/// Match the catalog's case and separator normalization for indexed image
/// identities (idStr 140140da0/140140de0). Intrinsic names use their own path.
fn canonical_image_key(path: &str) -> String {
    let mut key = path.replace('\\', "/");
    key.make_ascii_lowercase();
    key
}

/// Resource misses use the image type's actual default generator. 05ede0
/// invokes resource vtable+70 on load failure; idImage's +58/+70 entries at
/// 141b1cd00/141b1cd18 are 2ea140/2f5fc0. Unsupported source expressions
/// remain unresolved, and malformed existing BIMs still report their errors.
pub fn image_load_resource(catalog: &crate::archive::Catalog, name: &str) -> Option<String> {
    let resource = if catalog.contains(name) {
        if name.eq_ignore_ascii_case("_defaultCube") {
            "_defaultCube".into()
        } else {
            canonical_image_key(name)
        }
    } else {
        compiled_image_stem(catalog, name)?
    };
    Some(
        if catalog.contains(&resource) || intrinsic_image_kind(&resource).is_some() {
            resource
        } else {
            "_default".into()
        },
    )
}

/// 2f5920 initializes this cube through 2f5a20 AFTER the ordinary fallback.
/// Its BC1 upload wrapper (2f50c0) reads only the first eight bytes of each
/// constant RGBA face. Preserve those actual blocks; recompressing the colours
/// or using six fallback checkers would produce a different image.
pub fn intrinsic_cube_image(name: &str) -> Option<crate::texture::InlineCubeChain> {
    if intrinsic_image_kind(name) != Some(IntrinsicImageKind::DefaultCube) {
        return None;
    }
    let mut payload = Vec::with_capacity(48);
    for face in 1..=6u8 {
        let pixel = [
            (face & 1) * 255,
            ((face >> 1) & 1) * 255,
            ((face >> 2) & 1) * 255,
            255,
        ];
        payload.extend(pixel);
        payload.extend(pixel);
    }
    let mut packed_format = 0x54e;
    crate::texture::normalize_image_format(&mut packed_format)
        .expect("verified BC1 intrinsic descriptor");
    Some(crate::texture::InlineCubeChain {
        info: crate::texture::BimageInfo {
            width: 4,
            height: 4,
            mip_count: 1,
            packed_format,
            format: crate::texture::ImageFormat::Bc1,
        },
        payload,
    })
}

pub struct CubeImage {
    pub resource: String,
    pub image: crate::texture::InlineCubeChain,
    pub defaulted: bool,
}

/// Direct cube resources retain their dimensional fallback. The named
/// _defaultCube intrinsic differs from 2f5fc0's failed-image checker cube.
pub fn load_cube_image(catalog: &crate::archive::Catalog, name: &str) -> Result<CubeImage, String> {
    let resource = if catalog.contains(name) {
        if name.eq_ignore_ascii_case("_defaultCube") {
            "_defaultCube".into()
        } else {
            canonical_image_key(name)
        }
    } else {
        compiled_image_stem(catalog, name)
            .ok_or_else(|| format!("unresolved cube image source {name}"))?
    };
    if let Some(image) = intrinsic_cube_image(&resource) {
        return Ok(CubeImage {
            resource,
            image,
            defaulted: false,
        });
    }
    if intrinsic_image_kind(&resource).is_some() {
        return Err(format!("2D intrinsic {resource} requested as cube"));
    }
    if let Some(bytes) = catalog.read(&resource).map_err(|error| error.to_string())? {
        let input_bytes = bytes.len();
        let image = crate::texture::compressed_inline_cube_owned(bytes)?;
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!("MEMORY layered preparation: path={resource} input_bytes={input_bytes} payload_bytes={}", image.payload.len());
        }
        return Ok(CubeImage {
            resource,
            image,
            defaulted: false,
        });
    }
    let mut packed_format = 0x54a;
    crate::texture::normalize_image_format(&mut packed_format)
        .expect("verified RGBA8 fallback descriptor");
    let image = crate::texture::InlineCubeChain {
        info: crate::texture::BimageInfo {
            width: 16,
            height: 16,
            mip_count: 1,
            packed_format,
            format: crate::texture::ImageFormat::Rgba8,
        },
        payload: intrinsic_image_pixels("_default").unwrap().repeat(6),
    };
    Ok(CubeImage {
        resource,
        image,
        defaulted: true,
    })
}

/// Builtin resource kinds registered as class 2 by 14005fde0. Keep the
/// supported generator set explicit; arbitrary underscore names are not builtins.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntrinsicImageKind {
    Default,
    Black,
    White,
    DefaultCube,
}
pub fn intrinsic_image_kind(name: &str) -> Option<IntrinsicImageKind> {
    [
        ("_default", IntrinsicImageKind::Default),
        ("_black", IntrinsicImageKind::Black),
        ("_white", IntrinsicImageKind::White),
        ("_defaultCube", IntrinsicImageKind::DefaultCube),
    ]
    .into_iter()
    .find_map(|(key, kind)| name.eq_ignore_ascii_case(key).then_some(kind))
}

/// Image_intrinsic.cpp: FUN_1402f5fc0, 1402f5630 and 1402f6a60.
/// Intrinsics use linear RGBA8 (native packed format0x54a), not a white
/// unbound-texture placeholder. The default is a16x16 grey image/white border.
pub fn intrinsic_image_pixels(name: &str) -> Option<Vec<u8>> {
    let kind = intrinsic_image_kind(name)?;
    if kind == IntrinsicImageKind::DefaultCube {
        return None;
    }
    Some(
        (0..16 * 16)
            .flat_map(|i| {
                if kind == IntrinsicImageKind::Black {
                    [0; 4]
                } else if kind == IntrinsicImageKind::White
                    || i / 16 == 0
                    || i / 16 == 15
                    || i % 16 == 0
                    || i % 16 == 15
                {
                    [255; 4]
                } else {
                    [32, 32, 32, 255]
                }
            })
            .collect(),
    )
}

/// Resolve an authored image expression to its installed compiled 2D chain.
/// This includes archived image-program results and the registered intrinsics.
pub fn load_2d_image(
    catalog: &crate::archive::Catalog,
    source: &str,
) -> Result<crate::texture::InlineCompressedChain, String> {
    let path = image_load_resource(catalog, source)
        .ok_or_else(|| format!("material image unresolved: {source}"))?;
    if let Some(payload) = intrinsic_image_pixels(&path) {
        let mut packed_format = 0x54a;
        crate::texture::normalize_image_format(&mut packed_format)?;
        return Ok(crate::texture::InlineCompressedChain {
            info: crate::texture::BimageInfo {
                width: 16,
                height: 16,
                mip_count: 1,
                packed_format,
                format: crate::texture::ImageFormat::Rgba8,
            },
            payload,
        });
    }
    let bytes = catalog
        .read(&path)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("material image absent: {path}"))?;
    crate::texture::compressed_inline_chain_owned(bytes)
}

/// Volume counterpart of the shared2D loader. Installed intrinsic volumes use
/// sixteen identical16x16 slices (the same2f5fc0 generator as other intrinsics).
pub fn load_3d_image(
    catalog: &crate::archive::Catalog,
    source: &str,
) -> Result<crate::texture::InlineVolumeChain, String> {
    let path = image_load_resource(catalog, source)
        .ok_or_else(|| format!("material volume unresolved: {source}"))?;
    if intrinsic_image_kind(&path).is_some_and(|kind| kind != IntrinsicImageKind::DefaultCube) {
        let image = load_2d_image(catalog, source)?;
        return Ok(crate::texture::InlineVolumeChain {
            info: image.info,
            depth: 16,
            payload: image.payload.repeat(16),
        });
    }
    let bytes = catalog
        .read(&path)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("material volume absent: {path}"))?;
    crate::texture::compressed_inline_volume_owned(bytes)
}

pub fn diffuse_image(bytes: &[u8]) -> Option<String> {
    let text = crate::entities::declaration_text(bytes);
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let mut fields = line.split_whitespace();
        if fields
            .next()
            .is_some_and(|key| key.eq_ignore_ascii_case("diffusemap"))
        {
            let path = fields.next()?.trim_matches('"');
            if !path.is_empty() && !path.starts_with('#') {
                // Legacy extensionless fallback. Live resolution first uses
                // compiled_image_stem and the complete original source alias.
                let path = path.split('$').next().unwrap_or(path);
                let path = path
                    .strip_suffix(".tga")
                    .or_else(|| path.strip_suffix(".TGA"))
                    .or_else(|| path.strip_suffix(".dds"))
                    .unwrap_or(path);
                return Some(format!("generated/image/{path}.bimage7_mip0"));
            }
        }
    }
    None
}

/// Void's explicit layer-zero tint, expressed in linear colour space.
pub fn layer0_color_constant(bytes: &[u8]) -> Option<[f32; 4]> {
    let text = crate::entities::declaration_text(bytes);
    let mut enabled = false;
    let mut color = None;
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let mut fields = line.split_whitespace();
        let Some(key) = fields.next() else {
            continue;
        };
        match key {
            key if key.eq_ignore_ascii_case("use_layer0_colorconstant") => {
                enabled = fields.next() == Some("1");
            }
            key if key.eq_ignore_ascii_case("layer0_colorconstant") => {
                let values = line.split(['{', '}']).nth(1)?;
                let numbers = values
                    .split(',')
                    .map(|value| value.trim().parse::<f32>())
                    .collect::<Result<Vec<_>, _>>()
                    .ok()?;
                if numbers.len() == 4 && numbers.iter().all(|n| n.is_finite()) {
                    color = Some([numbers[0], numbers[1], numbers[2], numbers[3]]);
                }
            }
            _ => {}
        }
    }
    enabled.then_some(color).flatten()
}

/// Which packed vertex-colour channel masks layer zero, if the material uses one.
pub fn layer0_vertex_mask_channel(bytes: &[u8]) -> Option<usize> {
    let text = crate::entities::declaration_text(bytes);
    for line in text.lines() {
        let line = line.split("//").next().unwrap_or("").trim();
        let mut fields = line.split_whitespace();
        if fields
            .next()
            .is_some_and(|key| key.eq_ignore_ascii_case("layer0_vtxcolormaskchannel"))
        {
            return fields
                .next()?
                .parse::<usize>()
                .ok()
                .filter(|&channel| channel < 4);
        }
    }
    None
}
