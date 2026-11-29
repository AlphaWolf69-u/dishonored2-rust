//! Native shadow preparation, projection fitting, atlas allocation and refresh.
//!
//! The live directional owner is src/bin/shadow_updates.rs: actual ordinary
//! Tome receiver state, adaptive coarseDepth G, eight caster jobs, retained
//! static WORLD caches, both model buckets and the independent whole-view side.
//! shadow_pass submits verified program classes; screen_shadow_pass
//! consumes the real main depth and publishes the blurred screen visibility.
//!
//! Local-light integration is unfinished. Native sizing, priority sorting,
//! fitted spot/omni projections, coarseDepth R tightening, side culling and
//! atlas/cache metadata ownership are verified and called by the live CPU
//! owner. Local caster lists, GPU region draws/cache copies and local receivers
//! must be connected from original evidence before enabling them. The existing
//! DH2_SHADOWS Bevy diagnostic path is not that native implementation.
//! Research and current verification: analysis/native_shadow_production_blockers.md.
/// FUN_14032d4b0's parallel hardware-bias pair. The registered names differ
/// only in the selected 16/32-total-bit bank. Constant bias is multiplied by
/// DAT_141ac8ffc (100); slope is not. Clamp remains the actual caller's CVar.
/// All values come from inherited original declarations, never captured defaults.
pub fn parallel_hardware_bias(
    parameters: &crate::entities::EnvironmentRenderParameters,
    depth_32_bits: bool,
    depth_bias_clamp: f32,
) -> Result<[f32; 3], String> {
    let (constant_name, slope_name) = if depth_32_bits {
        (
            "env/shadow/hwBiasParallel32",
            "env/shadow/hwSlopeScaleBiasParallel32",
        )
    } else {
        (
            "env/shadow/hwBiasParallel16",
            "env/shadow/hwSlopeScaleBiasParallel16",
        )
    };
    hardware_bias_pair(parameters, constant_name, slope_name, depth_bias_clamp)
}

///2936a0/293750 select spot versus point/half-point banks. Their enable
///byte is always1; the actual caller supplies the depth-bias clamp.
pub fn local_hardware_bias(
    parameters: &crate::entities::EnvironmentRenderParameters,
    kind: i32,
    depth_32_bits: bool,
    depth_bias_clamp: f32,
) -> Result<[f32; 3], String> {
    let names = match (kind, depth_32_bits) {
        (0 | 1, false) => (
            "env/shadow/hwBiasPoint16",
            "env/shadow/hwSlopeScaleBiasPoint16",
        ),
        (0 | 1, true) => (
            "env/shadow/hwBiasPoint32",
            "env/shadow/hwSlopeScaleBiasPoint32",
        ),
        (2, false) => (
            "env/shadow/hwBiasSpot16",
            "env/shadow/hwSlopeScaleBiasSpot16",
        ),
        (2, true) => (
            "env/shadow/hwBiasSpot32",
            "env/shadow/hwSlopeScaleBiasSpot32",
        ),
        _ => {
            return Err(
                "local shadow hardware bias requires a point, half-point or spot light".into(),
            )
        }
    };
    hardware_bias_pair(parameters, names.0, names.1, depth_bias_clamp)
}

fn hardware_bias_pair(
    parameters: &crate::entities::EnvironmentRenderParameters,
    constant_name: &str,
    slope_name: &str,
    depth_bias_clamp: f32,
) -> Result<[f32; 3], String> {
    let read = |name| {
        parameters
            .scalar_parameter(name)?
            .ok_or_else(|| format!("unresolved native shadow render parm {name}"))
    };
    Ok([
        read(constant_name)? * 100.0,
        read(slope_name)?,
        depth_bias_clamp,
    ])
}

/// Numeric `shadow/bias`, `shadow/normalOffset`, `shadow/slopeScaleBias`
/// publication in FUN_14032fd40. The environment's integer-looking values
/// are not world-space offsets: the 32-total-bit bank uses 1e-5, the 16-bit
/// bank 1e-4 (original data 141ab3afc/141ab3b00). Matrix arrays, split banks
/// and the cloud-image fallback remain owned by the caller.
pub fn parallel_shader_bias(
    parameters: &crate::entities::EnvironmentRenderParameters,
    depth_32_bits: bool,
) -> Result<[f32; 3], String> {
    let (names, scale) = if depth_32_bits {
        (
            [
                "env/shadow/bias",
                "env/shadow/normalOffset",
                "env/shadow/slopeScaleBias",
            ],
            f32::from_bits(0x3727_c5ac),
        )
    } else {
        (
            [
                "env/shadow/bias16",
                "env/shadow/normalOffset16",
                "env/shadow/slopeScaleBias16",
            ],
            f32::from_bits(0x38d1_b717),
        )
    };
    let mut values = [0.0; 3];
    for (destination, name) in values.iter_mut().zip(names) {
        *destination = parameters
            .scalar_parameter(name)?
            .ok_or_else(|| format!("unresolved native shadow render parm {name}"))?
            * scale;
    }
    Ok(values)
}

/// Decisions before GPU submission in FUN_14032ee50 (32ee92..32efab).
/// The owner still supplies the actual cached textures and copy destinations.
#[derive(Debug, Clone, Copy)]
pub struct ParallelShadowSliceInput {
    pub layer: usize,
    pub count: usize,
    pub camera_near: f32,
    pub fars: [f32; 4],
    /// The POST-PREPARE effective bank's count-2 entry (preceding cascade,
    /// not preceding frame). Its native prefix is unused for count==1.
    pub previous_penultimate: f32,
    pub authored_penultimate: f32,
    pub partial_dynamic: bool,
    pub partial_slices: bool,
    /// Task +0x68 points to arkStaticWorldModelLocal, not a texture cache.
    /// Menu capture original-parallel-slice-live.json normalizes its vtable to
    /// 0x141b10eb8, installed by FUN_140293e80 at 140293ea7..140293eae.
    /// Texture cache bindings are the separate globals 143308de0/de8.
    pub static_world_model_present: bool,
    pub frame: u32,
    /// Native submission parameter byte +0x21 suppresses the clear/copy step.
    pub preserve_depth_pass: bool,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct ParallelShadowSlicePlan {
    pub skip: bool,
    pub update_slice: bool,
    pub write_static_cache: bool,
    pub reuse_static_cache: bool,
    pub copy_static_cache: bool,
    pub clear_depth: bool,
}

/// shadow::ComputeParallelShadow selects sum(step(fars, viewZ)). Equal
/// thresholds advance that sum together, so the intervening atlas layers
/// cannot be sampled. This remains true for an unsorted finite bank: selection
/// depends on threshold multiplicity, not their original lane order.
pub fn parallel_shadow_layer_can_be_selected(fars: [f32; 4], layer: usize) -> bool {
    assert!(layer <= 4 && fars.iter().all(|value| value.is_finite()));
    if layer == 0 || layer == 4 {
        return true;
    }
    let mut sorted = fars;
    sorted.sort_by(f32::total_cmp);
    sorted[layer - 1] != sorted[layer]
}

pub fn parallel_shadow_slice_plan(input: &ParallelShadowSliceInput) -> ParallelShadowSlicePlan {
    assert!(
        (1..=4).contains(&input.count) && input.layer < input.count,
        "parallel shadow layer must lie in its 1..=4 cascade bank"
    );
    let near = if input.layer == 0 {
        input.camera_near
    } else {
        input.fars[input.layer - 1]
    };
    // UCOMISS/JP/JNZ: unordered is NOT an empty interval.
    if near == input.fars[input.layer] {
        return ParallelShadowSlicePlan {
            skip: true,
            ..Default::default()
        };
    }
    // With one cascade layer0 always updates and can never use a static
    // cache. The native count-2 prefix comparison has no effect on any
    // returned decision; its pointer-adjacent words need no fabricated owner.
    if input.count == 1 {
        return ParallelShadowSlicePlan {
            skip: false,
            update_slice: true,
            write_static_cache: false,
            reuse_static_cache: false,
            copy_static_cache: false,
            clear_depth: !input.preserve_depth_pass,
        };
    }
    let last = input.count - 1;
    // COMISS/JC: unordered fails >=. Do not rewrite this as !(previous < authored).
    let limited_far =
        input.partial_dynamic && input.previous_penultimate >= input.authored_penultimate;
    let update_slice = input.layer == 0
        || !input.partial_slices
        || !input.static_world_model_present
        || if input.frame & 1 != 0 {
            input.layer != last
        } else {
            input.layer == last
        };
    if input.layer == last && limited_far && !update_slice {
        return ParallelShadowSlicePlan {
            skip: true,
            ..Default::default()
        };
    }
    let cache_allowed = input.layer != 0 && !(input.layer == last && limited_far);
    let reuse_static_cache = !update_slice && cache_allowed;
    ParallelShadowSlicePlan {
        skip: false,
        update_slice,
        write_static_cache: input.partial_slices && update_slice && cache_allowed,
        reuse_static_cache,
        copy_static_cache: !input.preserve_depth_pass && reuse_static_cache,
        clear_depth: !input.preserve_depth_pass && !reuse_static_cache,
    }
}

/// FUN_14032cea0: +0x658 priority in the shadow-light wrapper; light position
/// at *wrapper+0x28; renderer position at view+0x3a78. A forced refresh still
/// requires a nonempty dynamic caster list. Preserve the original sum order.
pub fn refresh_local_dynamic(
    flags: u8,
    dynamic_count_header: u32,
    provider_present: bool,
    priority: f32,
    priority_threshold: f32,
    light_position: [f32; 3],
    renderer_position: [f32; 3],
    squared_distance_threshold: f32,
) -> bool {
    let threshold = if provider_present {
        priority_threshold
    } else {
        0.0
    };
    let mut beyond_distance = false;
    if priority <= threshold {
        let y = light_position[1] - renderer_position[1];
        let x = light_position[0] - renderer_position[0];
        let z = light_position[2] - renderer_position[2];
        beyond_distance = squared_distance_threshold < (y * y + x * x) + z * z;
    }
    (flags & 0x40 != 0 || !beyond_distance) && dynamic_count_header & 0x00ff_ffff != 0
}

/// Mutable authored-CVar state written by FUN_140330630. The previous effective
/// far bank remains caller-owned: DAT_143309920 is DAT_143308e20 + 0xb00.
/// FUN_140310a80 publishes that bank to the shader; it does not read it back.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CascadeFarState {
    pub authored_fars: [f32; 4],
    pub authored_cvar_flags: u32,
    pub adaptation_cvar_flags: u32,
    /// The native movement gate uses view-matrix translation (+745c/+746c/
    /// +747c), not world-space camera position.
    pub previous_view_translation: [f32; 3],
}

/// The shadow-relevant byte initialized by FUN_140374730 at view-definition
/// +0x99 (the word at +0x98 is cleared). This is NOT a fabricated default for
/// an unavailable runtime view: the owner must retain its real source byte.
pub const RESET_VIEW_SHADOW_FLAG: u8 = 0;

/// FUN_140374e40 first copies the source definition through FUN_1400444c0:
/// source +0x99 becomes prepared-view +0x39d0+0x99 = +0x3a69 EACH frame.
/// FUN_140351780 then forces that byte to one while the wrapping 32-bit frame
/// subtraction is signed-less-than two (3519de SUB, 3519e3 JGE). In particular,
/// the forced value must not leak into later frames as a sticky cached flag.
/// Reset/copy scalar prefixes and the original SUB/CMP/JGE are verified by
/// analysis/probe_original_shadow_view_flag.py; full view lifecycle is outside
/// that executable fixture's scope.
pub fn prepared_shadow_view_flag(source_flag_99: u8, frame: u32, reset_frame: u32) -> u8 {
    if (frame.wrapping_sub(reset_frame) as i32) < 2 {
        1
    } else {
        source_flag_99
    }
}

/// FUN_140351780: ordinary-query +0x38 is copied to gather-results +0x10
/// and then to the optional distance descriptor's radius. Preserve native
/// radians conversion, upper clamp and near-one snap; it is not always 1.
pub fn caster_distance_scale(
    horizontal_fov_radians: f32,
    reference_degrees: f32,
    zoom: f32,
) -> f32 {
    let ratio = horizontal_fov_radians / (reference_degrees * f32::from_bits(0x3c8e_fa35));
    let ratio = if 1.0 <= ratio { 1.0 } else { ratio };
    let scale = ratio * zoom;
    if (scale - 1.0).abs() < f32::from_bits(0x3400_0000) {
        1.0
    } else {
        scale
    }
}

/// Live owner inputs for FUN_140330630. `parsed_authored_fars` is the result
/// of the owner's four-float CVar parse; an unsuccessful parse is `None`.
/// No CVar, camera flag, or cache-bank value is inferred from scene defaults.
#[derive(Debug, Clone, Copy)]
pub struct CascadeFarInput {
    /// Reloaded `r_shadowCascadeFars` value; None means sscanf did not parse four values.
    pub parsed_authored_fars: Option<[f32; 4]>,
    /// View projection near/far used by the original CVar-rescale gate.
    pub camera_near: f32,
    pub camera_far: f32,
    /// FUN_140330630 param_2 position at offsets +0x745c/+0x746c/+0x747c.
    pub view_translation: [f32; 3],
    /// FUN_140330630 param_2 byte +0x3a69.
    pub view_flag_3a69: u8,
    /// Previous effective fars at DAT_143309920 (prepare-results +0xb00).
    /// The shader calls this bank `parallelLightSliceNears`; its CPU producer
    /// is FUN_140332900, not the shader-parameter setter FUN_140310a80.
    pub slice_nears: [f32; 4],
    /// Runtime `r_shadowParallelSliceCnt` value stored at `DAT_14397a2f8`
    /// (CVar object +0x28), set from the selected preset; the capture reads
    /// 4. `update_cascade_fars` needs the active value 1..=4.
    pub count: usize,
    /// FUN_140330630 param_3: adaptive candidate from the depth grid, or -1.0 sentinel.
    pub effective_far: f32,
    /// DAT_1432f8b18: `r_shadowParallelPartialDynaUpdate`.
    pub adaptive: bool,
    /// DAT_1432f8b98: `r_shadowParallelPartialSliceUpdate`.
    pub partial_slice_updates: bool,
    /// FUN_140330630 param_4. FUN_140332900 derives it from the resolved
    /// auxiliary payload's +0x2060 qword; that field's type/owner is unresolved.
    pub partial_pass: bool,
    /// DAT_1432fc64c selector used by the original split-update branch.
    pub frame: u32,
}

impl CascadeFarInput {
    /// Caller preparation from the actual source view definition and renderer
    /// reset counter. Do not feed the preceding prepared +0x3a69 byte back as
    /// `source_flag_99`; FUN_140374e40 refreshes it from the source definition.
    pub fn prepare_view_refresh(&mut self, source_flag_99: u8, reset_frame: u32) {
        self.view_flag_3a69 = prepared_shadow_view_flag(source_flag_99, self.frame, reset_frame);
    }
}

/// FUN_140330630's reload, authored rescaling, movement/dirty gate and split
/// update. `DAT_143309920` is prepare-results +0xb00, written by
/// FUN_140332900 after each update. FUN_14032fd40/FUN_140310a80 copy it TO
/// the `parallelLightSliceFars` shader parameter. The biased pointer
/// `DAT_14330991c + count*4` selects the last preceding effective far.
pub fn update_cascade_fars(state: &mut CascadeFarState, input: &CascadeFarInput) -> [f32; 4] {
    assert!(
        (1..=4).contains(&input.count),
        "shadow cascade count must be 1..=4"
    );
    const MODIFIED: u32 = 1 << 18;
    let reloaded = state.authored_cvar_flags & MODIFIED != 0;
    if reloaded {
        state.authored_cvar_flags &= !MODIFIED;
        // Original fallback data at 141ac8fdc/141ab2298/141adfd4c/141b2ac40.
        state.authored_fars = input
            .parsed_authored_fars
            .unwrap_or([4.0, 12.0, 30.0, 75.0]);
        if input.camera_near < input.camera_far && input.camera_far < state.authored_fars[3] {
            let scale = input.camera_far / state.authored_fars[3];
            for far in &mut state.authored_fars {
                *far *= scale;
            }
        }
    }
    let mut far = input.effective_far;
    if far != -1.0 {
        let y = state.previous_view_translation[1] - input.view_translation[1];
        let x = state.previous_view_translation[0] - input.view_translation[0];
        let z = state.previous_view_translation[2] - input.view_translation[2];
        if (y * y + x * x) + z * z < f32::from_bits(0x3a83_126f)
            && state.adaptation_cvar_flags & MODIFIED == 0
            && input.view_flag_3a69 == 0
            && !reloaded
        {
            far = input.slice_nears[input.count - 1];
        }
        state.adaptation_cvar_flags &= !MODIFIED;
        state.previous_view_translation = input.view_translation;
    }
    cascade_fars(
        state.authored_fars,
        input.slice_nears,
        input.count,
        far,
        input.adaptive,
        input.partial_slice_updates,
        input.partial_pass,
        input.frame,
    )
}

/// Scalar split loop of FUN_140330630. `update_cascade_fars` supplies its
/// original reload and movement prelude; the owner supplies the preceding far bank.
/// Constants verified from original data: -1 sentinel, bases 2/3/5, threshold30.
pub fn cascade_fars(
    authored: [f32; 4],
    slice_nears: [f32; 4],
    count: usize,
    far: f32,
    adaptive: bool,
    partial_slice_updates: bool,
    partial_pass: bool,
    frame: u32,
) -> [f32; 4] {
    assert!(
        (1..=4).contains(&count),
        "shadow cascade count must be 1..=4"
    );
    let mut result = authored;
    if far != -1.0 {
        let last = count - 1;
        let odd = frame & 1 != 0;
        for i in 0..count {
            let desired = if !adaptive || far < authored[last] {
                let base = if count == 4 {
                    2.0
                } else if far <= 30.0 {
                    3.0
                } else {
                    5.0
                };
                let power = (1.0 / count as f32) * (i + 1) as f32;
                (far / base).powf(power) * base
            } else if far <= authored[i] {
                far
            } else {
                authored[i]
            };
            let retain_slice_near = if slice_nears[i] <= desired {
                i != 0
                    && partial_slice_updates
                    && partial_pass
                    && if odd { i == last } else { i != last }
            } else {
                i < last
                    && partial_slice_updates
                    && partial_pass
                    && if odd { i + 1 == last } else { i + 1 != last }
            };
            let mut selected = if retain_slice_near {
                slice_nears[i]
            } else {
                desired
            };
            if i != 0 && selected <= result[i - 1] {
                selected = result[i - 1];
            }
            result[i] = selected;
        }
    }
    result[count..].fill(f32::MAX);
    result
}

/// FUN_140017d30 reads environment theta/phi, not the parallel entity's yaw.
/// This vector points toward the sun; FUN_14032b280/140330c10 negate it for
/// shadow extrusion. Preserve the executable's degree conversion and wrap.
/// CRT sin/cos equivalence is checked by sun_direction_cases.txt.
pub fn environment_sun_direction(theta_degrees: f32, phi_degrees: f32) -> [f32; 3] {
    let wrap = |degrees: f32| {
        let angle = degrees * f32::from_bits(0x3c8e_fa35);
        let tau = f32::from_bits(0x40c9_0fdb);
        if angle < 0.0 || angle >= tau {
            angle - (angle * f32::from_bits(0x3e22_f983)).floor() * tau
        } else {
            angle
        }
    };
    let theta = wrap(theta_degrees);
    let phi = wrap(phi_degrees);
    [
        theta.sin() * phi.cos(),
        theta.sin() * phi.sin(),
        theta.cos(),
    ]
}

/// FUN_141377a90 registers r_shadowParallelSliceSize with the literal
/// "2048" (0x141b2a8fc), clamped to 256..16384. This is the CVar default,
/// not the resolution observed in a particular frame capture.
/// artifacts/lighting.renderprog.decl:121–137. The caster-distance define
/// takes precedence over noScreenShadows; ordinary opaque shading consumes
/// texScreenshadows.y instead of sampling the atlas again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelShadowReceiverPath {
    ScreenSpace,
    DirectVisibility,
    DirectWithCasterDistance,
}

pub fn parallel_shadow_receiver_path(
    no_screen_shadows: bool,
    provides_caster_distance: bool,
) -> ParallelShadowReceiverPath {
    if provides_caster_distance {
        ParallelShadowReceiverPath::DirectWithCasterDistance
    } else if no_screen_shadows {
        ParallelShadowReceiverPath::DirectVisibility
    } else {
        ParallelShadowReceiverPath::ScreenSpace
    }
}

pub const PARALLEL_SLICE_SIZE: u32 = 2048;

/// FUN_140371254 allocates square slices using the configured size divided
/// by 1 << r_shadowParallelResolutionDividerLevel, and reserves count + 1
/// array layers. The extra layer belongs to the native cache owner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelShadowTargetDimensions {
    pub side: u32,
    pub layers: u32,
}

impl ParallelShadowTargetDimensions {
    /// Inputs are the post-CVar-clamp values. Reject an invalid owner instead
    /// of manufacturing a resolution or changing the selected quality preset.
    pub fn from_settings(
        slice_size: u32,
        divider: u32,
        cascade_count: u32,
    ) -> Result<Self, String> {
        if !(256..=16384).contains(&slice_size) || divider > 2 || !(1..=4).contains(&cascade_count)
        {
            return Err("invalid original parallel shadow target settings".into());
        }
        Ok(Self {
            side: slice_size / (1 << divider),
            layers: cascade_count + 1,
        })
    }
}

/// FUN_140332900 reads DAT_1422b3c50 using the renderer's idParmBlock.
/// Its registry node at 0x1422b3c40 points to the exact string
/// "env/shadow/parallelLightExtend" (0x141b2a778); the CRT initializer
/// 0x1413732d0 links that node. This value is shadow_near, NOT a cascade far.
/// The environment parser already resolves this property's inheritance.
pub fn directional_shadow_near(parallel_light_extend: Option<f32>) -> Result<f32, String> {
    parallel_light_extend.ok_or_else(|| "unresolved env/shadow/parallelLightExtend".into())
}

/// FUN_140371210 selects raw image templates 0x02050400 / 0x16010600
/// at 140371237..140371249 and repacks them at 1403712bc..14037130c.
/// The CVar's "32 bits" describes the complete D24+S8 storage, NOT D32+S8.
/// The other branch is R16_UNORM storage with a D16_UNORM depth view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelShadowDepthFormat {
    Depth16,
    Depth24Stencil8,
}

pub fn parallel_shadow_depth_format(
    depth_32_bits: bool,
) -> Result<ParallelShadowDepthFormat, String> {
    let template = if depth_32_bits {
        0x1601_0600u32
    } else {
        0x0205_0400
    };
    let precision = (template & 0x700) << 2;
    let mut packed = (((template >> 14) & 0xfc00) | (template & 0xf0000)) >> 10 | precision;
    crate::texture::normalize_image_format(&mut packed)?;
    match (packed >> 13) & 255 {
        56 => Ok(ParallelShadowDepthFormat::Depth16), // DXGI_R16_UNORM
        44 => Ok(ParallelShadowDepthFormat::Depth24Stencil8), // DXGI_R24G8_TYPELESS
        mapped => Err(format!("unsupported parallel shadow image format {mapped}")),
    }
}

pub type ShadowMatrix = [[f32; 4]; 4];

/// FUN_140359990: the whole-light unit-box projection, distinct from the
/// perspective shadow face. Both inversions retain FUN_14010a920's order.
pub fn local_light_volume_projection(
    position: [f32; 3],
    basis: [[f32; 3]; 3],
    kind: u32,
    range: f32,
    cutoff_cosine: f32,
) -> Result<(ShadowMatrix, ShadowMatrix), String> {
    let longitudinal = if kind == 2 { 1.0 / range } else { 0.5 / range };
    let lateral = if kind == 2 {
        0.5 / (range * ((1.0 - cutoff_cosine * cutoff_cosine).sqrt() / cutoff_cosine))
    } else {
        longitudinal
    };
    let projection = [
        [longitudinal, 0.0, 0.0, if kind == 2 { 0.0 } else { 0.5 }],
        [0.0, lateral, 0.0, 0.5],
        [0.0, 0.0, lateral, 0.5],
        [0.0, 0.0, 0.0, 1.0],
    ];
    //109580 transposes the three serialized basis vectors into affine rows.
    let affine = std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            if r == 3 {
                if c == 3 {
                    1.0
                } else {
                    0.0
                }
            } else if c == 3 {
                position[r]
            } else {
                basis[c][r]
            }
        })
    });
    let mut view = [[0.0; 4]; 4];
    if !invert_rows(&affine, &mut view) {
        return Err("lightMatrix invert failed".into());
    }
    let clip = multiply_rows(projection, view);
    let mut inverse = [[0.0; 4]; 4];
    if !invert_rows(&clip, &mut inverse) {
        return Err("baseLightProject invert failed".into());
    }
    Ok((clip, inverse))
}

/// FUN_140332900's adaptive-far input to FUN_140330630, excluding resource
/// lookup/publication. `enabled` mirrors `r_tightenParallelShadows` (`DAT_1432f8c18`,
/// native default 1); the original config parser captures it in
/// `ShadowCascadeControls`, but this function has no live update caller.
/// `depth_maxima` is G of the owner's 64x64 R32G32 grid;
/// reference_interval is [previous, last] from the native reference-far bank.
/// Disassembly is essential: the decompiler drops the selected pixel's X/Y
/// and the inverse-projection division, incorrectly showing only depth*scale.
/// The separate owner +0x2060 gate passed to 330630 is static-world model presence
/// (arkStaticWorldModelLocal), not the coarse grid or a shadow texture.
pub fn adaptive_directional_far(
    enabled: bool,
    projection: &ShadowMatrix,
    inverse_projection: &ShadowMatrix,
    reference_interval: [f32; 2],
    depth_maxima: Option<&[f32; 64 * 64]>,
) -> Result<f32, String> {
    if !enabled {
        return Ok(-1.0);
    }
    let depths =
        depth_maxima.ok_or_else(|| "adaptive shadow far needs the 64x64 depth owner".to_owned())?;
    let project = |far: f32| {
        let z = -far;
        let z_zero = projection[2][1] * 0.0 + projection[2][0] * 0.0;
        let w_zero = projection[3][1] * 0.0 + projection[3][0] * 0.0;
        ((projection[2][2] * z + z_zero) + projection[2][3])
            / ((projection[3][2] * z + w_zero) + projection[3][3])
    };
    let [previous, last] = reference_interval.map(project);
    let mut all = [0.0f32, 0.0, f32::MAX];
    let mut inner = all;
    let mut outer_count = 0;
    for (index, &depth) in depths.iter().enumerate() {
        if depth > last {
            let point = [
                (index % 64) as f32 * 0.03125 - 1.0,
                -((index / 64) as f32 * 0.03125 - 1.0),
                depth,
            ];
            if depth < all[2] {
                all = point;
            }
            if depth < previous {
                outer_count += 1;
            } else if depth < inner[2] {
                inner = point;
            }
        }
    }
    if all[2] <= 0.0 {
        return Ok(-1.0);
    }
    let [x, y, depth] = if outer_count < 5 { inner } else { all };
    let z = ((y * inverse_projection[2][1] + x * inverse_projection[2][0])
        + depth * inverse_projection[2][2])
        + inverse_projection[2][3];
    let w = ((y * inverse_projection[3][1] + x * inverse_projection[3][0])
        + depth * inverse_projection[3][2])
        + inverse_projection[3][3];
    let far = -(z / w) + 0.5;
    if far.is_nan() {
        return Err(
            "adaptive shadow unprojection produced NaN; CRT math-error path is not mapped".into(),
        );
    }
    // FUN_1411b5ad8 is ceilf; std ceil is equivalent for this non-NaN domain.
    Ok(far.ceil())
}

/// FUN_1411f76e0. The receiver uses this scalar inverse, NOT the SIMD
/// reciprocal/refinement inverse below. Singular determinants propagate IEEE
/// values as in the original; the routine has no failure return.
pub fn receiver_inverse_rows(matrix: ShadowMatrix) -> ShadowMatrix {
    if matrix[3] == [0.0, 0.0, 0.0, 1.0] {
        let top = receiver_affine_inverse_rows(matrix);
        return [top[0], top[1], top[2], [0.0, 0.0, 0.0, 1.0]];
    }
    let [a, b, c, d] = matrix[0];
    let [e, f, g, h] = matrix[1];
    let [i, j, k, l] = matrix[2];
    let [m, n, o, p] = matrix[3];
    let neg = |x: f32| f32::from_bits(x.to_bits() ^ 0x8000_0000);
    let [s0, s1, s2, s3, s4, s5] = [
        i * n - j * m,
        i * o - k * m,
        i * p - l * m,
        j * o - k * n,
        j * p - l * n,
        k * p - l * o,
    ];
    let c0 = [
        (s5 * f - s4 * g) + s3 * h,
        neg((s5 * e - s2 * g) + s1 * h),
        (s4 * e - s2 * f) + s0 * h,
        neg((s3 * e - s1 * f) + s0 * g),
    ];
    let c1 = [
        neg((s5 * b - s4 * c) + s3 * d),
        (s5 * a - s2 * c) + s1 * d,
        neg((s4 * a - s2 * b) + s0 * d),
        (s3 * a - s1 * b) + s0 * c,
    ];
    let [s0, s1, s2, s3, s4, s5] = [
        e * n - f * m,
        e * o - g * m,
        e * p - h * m,
        f * o - g * n,
        f * p - h * n,
        g * p - h * o,
    ];
    let c2 = [
        (s5 * b - s4 * c) + s3 * d,
        neg((s5 * a - s2 * c) + s1 * d),
        (s4 * a - s2 * b) + s0 * d,
        neg((s3 * a - s1 * b) + s0 * c),
    ];
    let [s0, s1, s2, s3, s4, s5] = [
        j * e - i * f,
        k * e - i * g,
        l * e - i * h,
        k * f - j * g,
        l * f - j * h,
        l * g - k * h,
    ];
    let c3 = [
        neg((s5 * b - s4 * c) + s3 * d),
        (s5 * a - s2 * c) + s1 * d,
        neg((s4 * a - s2 * b) + s0 * d),
        (s3 * a - s1 * b) + s0 * c,
    ];
    let determinant = ((c0[1] * b + c0[0] * a) + c0[2] * c) + c0[3] * d;
    let columns = [c0, c1, c2, c3];
    if determinant == 1.0 {
        return std::array::from_fn(|row| std::array::from_fn(|col| columns[col][row]));
    }
    let reciprocal = 1.0 / determinant;
    std::array::from_fn(|row| std::array::from_fn(|col| columns[col][row] * reciprocal))
}

/// FUN_1411f7470 writes the first twelve inverse elements only. The caller
/// above assigns the final affine row; multiplication/division order is kept.
fn receiver_affine_inverse_rows(matrix: ShadowMatrix) -> [[f32; 4]; 3] {
    let [a, b, c, d] = matrix[0];
    let [e, f, g, h] = matrix[1];
    let [i, j, k, l] = matrix[2];
    let x = k * f - j * g;
    let y = i * g - k * e;
    let z = j * e - i * f;
    let reciprocal = 1.0 / ((y * b + x * a) + z * c);
    let x = x * reciprocal;
    let c = c * reciprocal;
    let a = a * reciprocal;
    let b = b * reciprocal;
    let y = y * reciprocal;
    let z = z * reciprocal;
    let xy = j * c - k * b;
    let xz = g * b - f * c;
    let yz = e * c - g * a;
    let yy = k * a - i * c;
    let zy = i * b - j * a;
    let zz = f * a - e * b;
    let neg = |x: f32| f32::from_bits(x.to_bits() ^ 0x8000_0000);
    [
        [x, xy, xz, neg((xy * h + x * d) + xz * l)],
        [y, yy, yz, neg((yy * h + y * d) + yz * l)],
        [z, zy, zz, neg((zy * h + z * d) + zz * l)],
    ]
}

/// FUN_14010a920. Original cofactor order, four determinant reduction lanes,
/// RCPPS seed and two Newton iterations. A singular matrix leaves output intact.
/// Used by the native directional cascade builder, not glam's inverse order.
pub fn invert_rows(matrix: &ShadowMatrix, output: &mut ShadowMatrix) -> bool {
    let [a, b, c, d] = matrix[0];
    let [e, f, g, h] = matrix[1];
    let [i, j, k, l] = matrix[2];
    let [m, n, o, p] = matrix[3];
    let lo = [
        o * j,
        p * k,
        m * l,
        n * i,
        p * j,
        m * k,
        n * l,
        o * i,
        n * k,
        o * l,
        p * i,
        m * j,
    ];
    let hi = [
        g * d,
        h * a,
        e * b,
        f * c,
        h * b,
        e * c,
        f * d,
        g * a,
        h * c,
        e * d,
        f * a,
        g * b,
    ];
    let c0 = (lo[4] * g + lo[8] * h + lo[9] * f) - (lo[6] * g + lo[0] * h + lo[1] * f);
    let c1 = -((lo[5] * h + lo[9] * e + lo[10] * g) - (lo[7] * h + lo[1] * e + lo[2] * g));
    let c2 = (lo[6] * e + lo[10] * f + lo[11] * h) - (lo[4] * e + lo[2] * f + lo[3] * h);
    let c3 = -((lo[7] * f + lo[11] * g + lo[8] * e) - (lo[5] * f + lo[3] * g + lo[0] * e));
    let z = [c0 * a, c1 * b, c2 * c, c3 * d];
    let determinant = [
        (z[1] + z[2]) + (z[3] + z[0]),
        (z[2] + z[3]) + (z[0] + z[1]),
        (z[3] + z[0]) + (z[1] + z[2]),
        (z[0] + z[1]) + (z[2] + z[3]),
    ];
    if determinant
        .iter()
        .any(|value| value.abs() < f32::from_bits(0x24e6_9595))
    {
        return false;
    }
    // Original executable and supported rewrite target are x86-64. The SSE
    // reciprocal seed is observable; replacing it by 1/d changes last bits.
    let reciprocal = refined_reciprocals(determinant);
    let cofactors = [
        [
            c0,
            -((lo[4] * c + lo[8] * d + lo[9] * b) - (lo[6] * c + lo[0] * d + lo[1] * b)),
            (hi[0] * n + hi[3] * p + hi[4] * o) - (hi[8] * n + hi[6] * o + hi[11] * p),
            -((hi[0] * j + hi[3] * l + hi[4] * k) - (hi[8] * j + hi[6] * k + hi[11] * l)),
        ],
        [
            c1,
            (lo[5] * d + lo[9] * a + lo[10] * c) - (lo[7] * d + lo[1] * a + lo[2] * c),
            -((hi[1] * o + hi[0] * m + hi[5] * p) - (hi[9] * o + hi[7] * p + hi[8] * m)),
            (hi[1] * k + hi[0] * i + hi[5] * l) - (hi[9] * k + hi[7] * l + hi[8] * i),
        ],
        [
            c2,
            -((lo[6] * a + lo[10] * b + lo[11] * d) - (lo[4] * a + lo[2] * b + lo[3] * d)),
            (hi[2] * p + hi[1] * n + hi[6] * m) - (hi[10] * p + hi[4] * m + hi[9] * n),
            -((hi[2] * l + hi[1] * j + hi[6] * i) - (hi[10] * l + hi[4] * i + hi[9] * j)),
        ],
        [
            c3,
            (lo[7] * b + lo[11] * c + lo[8] * a) - (lo[5] * b + lo[3] * c + lo[0] * a),
            -((hi[3] * m + hi[2] * o + hi[7] * n) - (hi[11] * m + hi[5] * n + hi[10] * o)),
            (hi[3] * i + hi[2] * k + hi[7] * j) - (hi[11] * i + hi[5] * j + hi[10] * k),
        ],
    ];
    *output = std::array::from_fn(|row| {
        std::array::from_fn(|column| cofactors[row][column] * reciprocal[column])
    });
    true
}

/// The shared RCPPS seed and two native Newton iterations. The executable's
/// floating-point operation order is observable in both inversion and bounds.
fn refined_reciprocals(values: [f32; 4]) -> [f32; 4] {
    let mut output = [0.0; 4];
    unsafe {
        use core::arch::x86_64::{_mm_loadu_ps, _mm_rcp_ps, _mm_storeu_ps};
        _mm_storeu_ps(
            output.as_mut_ptr(),
            _mm_rcp_ps(_mm_loadu_ps(values.as_ptr())),
        );
    }
    for (value, reciprocal) in values.into_iter().zip(&mut output) {
        for _ in 0..2 {
            let r = *reciprocal;
            *reciprocal = (r + r) - r * value * r;
        }
    }
    output
}

/// FUN_14010b280 / FUN_14010aee0: transform all eight box corners, preserving
/// the X+translation+Y then Z order and the SIMD min/max reduction. A corner
/// behind W=FLT_MIN widens XY and minimum Z to ±1e30; the original retains
/// the projected maximum Z (its auVar66 is outside the widening select).
/// normalize_ndc maps XY to [0,1] and clamps XYZ like the original flag.
/// The 10aee0 fourth output component repeats Z; this six-float owner discards it.
pub fn projected_box_bounds(
    matrix: &ShadowMatrix,
    bounds: [[f32; 3]; 2],
    normalize_ndc: bool,
) -> [[f32; 3]; 2] {
    let xy = [
        (bounds[0][0], bounds[0][1]),
        (bounds[1][0], bounds[0][1]),
        (bounds[0][0], bounds[1][1]),
        (bounds[1][0], bounds[1][1]),
    ];
    let base: [[f32; 4]; 4] = std::array::from_fn(|row| {
        xy.map(|(x, y)| matrix[row][0] * x + matrix[row][3] + matrix[row][1] * y)
    });
    let mut corners = [[[0.0; 4]; 3]; 2];
    let mut behind = false;
    for (side, z) in [bounds[0][2], bounds[1][2]].into_iter().enumerate() {
        let w = base[3].map(|value| matrix[3][2] * z + value);
        behind |= w.iter().any(|&value| value < f32::MIN_POSITIVE);
        let reciprocal = refined_reciprocals(w.map(|value| {
            if value < f32::MIN_POSITIVE {
                1.0
            } else {
                value
            }
        }));
        for row in 0..3 {
            corners[side][row] = std::array::from_fn(|lane| {
                (matrix[row][2] * z + base[row][lane]) * reciprocal[lane]
            });
        }
    }
    // MINPS/MAXPS choose their SECOND operand on equality or NaN. f32::min
    // has different NaN/signed-zero rules, so use the original comparisons.
    let min = |a: f32, b: f32| if a < b { a } else { b };
    let max = |a: f32, b: f32| if a > b { a } else { b };
    let mut result = [[0.0; 3]; 2];
    for axis in 0..3 {
        let mut low =
            std::array::from_fn::<_, 4, _>(|i| min(corners[0][axis][i], corners[1][axis][i]));
        let mut high =
            std::array::from_fn::<_, 4, _>(|i| max(corners[0][axis][i], corners[1][axis][i]));
        for shuffle in [[2, 3, 0, 1], [1, 0, 3, 2]] {
            let old_low = low;
            let old_high = high;
            low = std::array::from_fn(|i| min(old_low[i], old_low[shuffle[i]]));
            high = std::array::from_fn(|i| max(old_high[i], old_high[shuffle[i]]));
        }
        let lane = [1, 0, 2][axis];
        result[0][axis] = if behind {
            f32::from_bits(0xf149_f2ca)
        } else {
            low[lane]
        };
        result[1][axis] = if behind && axis < 2 {
            f32::from_bits(0x7149_f2ca)
        } else {
            high[lane]
        };
        if normalize_ndc {
            for side in &mut result {
                let value = if axis < 2 {
                    side[axis] * 0.5 + 0.5
                } else {
                    side[axis]
                };
                side[axis] = max(min(value, 1.0), 0.0);
            }
        }
    }
    result
}

/// FUN_1400fc2c0's fixed box-corner order used by cascade fitting.
pub fn shadow_box_corners(bounds: [f32; 6]) -> [[f32; 3]; 8] {
    let [x0, y0, z0, x1, y1, z1] = bounds;
    [
        [x0, y0, z0],
        [x1, y0, z0],
        [x1, y1, z0],
        [x0, y1, z0],
        [x0, y0, z1],
        [x1, y0, z1],
        [x1, y1, z1],
        [x0, y1, z1],
    ]
}

/// FUN_14032bdd0: one-texel-inset atlas mapping, with native Y reversal.
pub fn shadow_atlas_rows(width: i32, height: u32, clip: &ShadowMatrix) -> ShadowMatrix {
    multiply_rows(
        atlas_projection([0, 0, width - 1, width - 1], height, height),
        *clip,
    )
}

/// FUN_140331440's directional-light basis, followed by FUN_140109cc0.
pub fn directional_rotation_rows(direction: [f32; 3]) -> ShadowMatrix {
    let mut length =
        (direction[1] * direction[1] + direction[0] * direction[0]) + direction[2] * direction[2];
    if length <= f32::MIN_POSITIVE {
        length = f32::MIN_POSITIVE;
    }
    let inverse = 1.0 / length.sqrt();
    let [x, y, z] = direction.map(|value| value * inverse);
    let mut dot = (y * 0.0 + x * 0.0) - z * 1.0;
    let mut up = [0.0, 0.0, -1.0];
    if f32::from_bits(0x3f7d_70a4) < dot.abs() {
        dot = (x * 0.0 + y) + z;
        up = [0.0, 1.0, 1.0];
    }
    up = [0.0 - x * dot, up[1] - y * dot, up[2] - z * dot];
    let mut length = (up[1] * up[1] + up[0] * up[0]) + up[2] * up[2];
    if length <= f32::MIN_POSITIVE {
        length = f32::MIN_POSITIVE;
    }
    let inverse = 1.0 / length.sqrt();
    up = up.map(|value| value * inverse);
    let lateral = [
        z * up[1] - y * up[2],
        x * up[2] - z * up[0],
        y * up[0] - x * up[1],
    ];
    light_view([0.0; 3], [[x, y, z], lateral, up])
}

/// FUN_14010ad80. Do not replace with a reduction starting at zero or an FMA:
/// the original adds the Y and X products first, then Z and W.
pub fn multiply_rows(left: ShadowMatrix, right: ShadowMatrix) -> ShadowMatrix {
    std::array::from_fn(|r| {
        std::array::from_fn(|c| {
            ((left[r][1] * right[1][c] + left[r][0] * right[0][c]) + left[r][2] * right[2][c])
                + left[r][3] * right[3][c]
        })
    })
}

/// FUN_14010b310 copies the four MVP rows to the parameter bank, then writes
/// this determinant-sign bit to the render context's first byte. Its lane-zero
/// reduction is not a generic determinant/FMA: preserve the six-term order.
/// The row stores are plain bit-preserving copies; the shader CB encoder handles
/// their reflected W/Z/Y/X order separately.
pub fn model_mvp_winding_flipped(matrix: &ShadowMatrix) -> bool {
    let [[a, b, c, d], [e, f, g, h], [i, j, k, l], [m, n, o, p]] = *matrix;
    let x = -(((p * j * g + n * k * h) + o * l * f) - ((n * l * g + o * j * h) + p * k * f)) * a;
    let y = (((m * k * h + o * l * e) + p * i * g) - ((o * i * h + p * k * e) + m * l * g)) * b;
    let z = -(((n * l * e + p * i * f) + m * j * h) - ((p * j * e + m * l * f) + n * i * h)) * c;
    let w = (((o * i * f + m * j * g) + n * k * e) - ((m * k * f + n * i * g) + o * j * e)) * d;
    (y + z) + (w + x) < 0.0
}

/// FUN_140a88350/FUN_140a88390: the receiver's orthographic box mapping.
/// Constants at 141ab3b20/141ad919c are +2/-2 respectively. Preserve the
/// divide-then-add translation expression rather than reducing it algebraically.
pub fn receiver_orthographic_rows(bounds: [f32; 6]) -> ShadowMatrix {
    let [x0, y0, z0, x1, y1, z1] = bounds;
    let depth = 1.0 / (z1 - z0);
    [
        [-2.0 / (x0 - x1), 0.0, 0.0, (x1 * 2.0) / (x0 - x1) + 1.0],
        [0.0, -2.0 / (y0 - y1), 0.0, (y1 * 2.0) / (y0 - y1) + 1.0],
        [0.0, 0.0, depth, -(depth * z0)],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// FUN_1411f7f20: choose the least-aligned axis, normalize its tangent in
/// double precision, then normalize the lateral axis in single precision.
/// This receiver basis is distinct from FUN_140331440's light-view basis.
pub fn receiver_direction_basis_rows(direction: [f32; 3]) -> ShadowMatrix {
    let [x, y, z] = direction;
    let reciprocal = 1.0 / ((x * x + y * y) + z * z).sqrt();
    let [x, y, z] = direction.map(|value| value * reciprocal);
    // COMISS/JC treats unordered comparisons like the less-than branch.
    let mut tangent = if y.abs() >= x.abs() && z.abs() >= x.abs() {
        [0.0, -z, y]
    } else if x.abs() >= y.abs() && z.abs() >= y.abs() {
        [-z, 0.0, x]
    } else {
        [-y, x, 0.0]
    };
    let squared = (tangent[0] * tangent[0] + tangent[1] * tangent[1]) + tangent[2] * tangent[2];
    if squared != 0.0 {
        let reciprocal = 1.0 / (squared as f64).sqrt();
        tangent = tangent.map(|value| (value as f64 * reciprocal) as f32);
    }
    let [tx, ty, tz] = tangent;
    let lateral = [tz * y - ty * z, tx * z - tz * x, ty * x - tx * y];
    let reciprocal = 1.0
        / ((lateral[1] * lateral[1] + lateral[0] * lateral[0]) + lateral[2] * lateral[2]).sqrt();
    let [lx, ly, lz] = lateral.map(|value| value * reciprocal);
    [
        [lx, tx, x, 0.0],
        [ly, ty, y, 0.0],
        [lz, tz, z, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// FUN_140a87a20: intersect scene and camera-frustum bounds in receiver space.
/// Transform only XYZ (the supplied receiver basis is affine); preserve the
/// native comparison order, including its retained value on ties/unordered data.
pub fn receiver_intersection_bounds(
    receiver_rows: ShadowMatrix,
    camera_planes: [[f32; 4]; 6],
    scene_bounds: [f32; 6],
) -> [f32; 6] {
    let transform = |point: [f32; 3]| -> [f32; 3] {
        std::array::from_fn(|axis| {
            let row = receiver_rows[axis];
            ((point[0] * row[0] + point[1] * row[1]) + point[2] * row[2]) + row[3]
        })
    };
    let collect = |points: [[f32; 3]; 8]| {
        let mut bounds = [
            f32::MAX,
            f32::MAX,
            f32::MAX,
            -f32::MAX,
            -f32::MAX,
            -f32::MAX,
        ];
        for point in points {
            let point = transform(point);
            for axis in 0..3 {
                if point[axis] < bounds[axis] {
                    bounds[axis] = point[axis];
                }
                if bounds[axis + 3] < point[axis] {
                    bounds[axis + 3] = point[axis];
                }
            }
        }
        bounds
    };
    let scene = collect(std::array::from_fn(|index| {
        std::array::from_fn(|axis| {
            scene_bounds[axis + if index & (1 << axis) == 0 { 0 } else { 3 }]
        })
    }));
    let camera = collect(crate::tome::shadow_caster::frustum_plane_corners(
        &camera_planes,
    ));
    std::array::from_fn(|axis| {
        if axis < 3 {
            if camera[axis] < scene[axis] {
                scene[axis]
            } else {
                camera[axis]
            }
        } else if scene[axis] < camera[axis] {
            scene[axis]
        } else {
            camera[axis]
        }
    })
}

/// FUN_140a89050: rotate the receiver basis toward the camera's depth axis.
/// The degenerate projected direction keeps the initial least-axis basis.
pub fn camera_aligned_receiver_rows(
    camera_clip: ShadowMatrix,
    direction: [f32; 3],
) -> ShadowMatrix {
    let mut basis = receiver_direction_basis_rows(direction);
    let [x, y, z, _] = camera_clip[2];
    let reciprocal = 1.0 / ((y * y + x * x) + z * z).sqrt();
    // MULSS normalizes each camera-axis lane before either basis dot product.
    let [x, y, z] = [x, y, z].map(|value| value * reciprocal);
    let projected_component =
        |column: usize| (basis[1][column] * y + basis[0][column] * x) + basis[2][column] * z;
    let lateral = projected_component(0);
    let tangent = projected_component(1);
    let mut projected: [f32; 3] =
        std::array::from_fn(|row| basis[row][0] * lateral + basis[row][1] * tangent);
    let squared =
        (projected[1] * projected[1] + projected[0] * projected[0]) + projected[2] * projected[2];
    // Native COMISS/JBE also keeps the initial basis for an unordered length.
    if squared.sqrt() > f32::from_bits(0x3a83_126f) {
        if squared != 0.0 {
            let reciprocal = 1.0 / (squared as f64).sqrt();
            projected = projected.map(|value| (value as f64 * reciprocal) as f32);
        }
        let [x, y, z] = direction;
        let [px, py, pz] = projected;
        let side = [y * pz - z * py, z * px - x * pz, x * py - y * px];
        let reciprocal = 1.0 / ((side[1] * side[1] + side[0] * side[0]) + side[2] * side[2]).sqrt();
        let side = side.map(|value| value * reciprocal);
        basis = std::array::from_fn(|row| {
            if row == 3 {
                [0.0, 0.0, 0.0, 1.0]
            } else {
                [projected[row], side[row], direction[row], 0.0]
            }
        });
    }
    std::array::from_fn(|row| std::array::from_fn(|column| basis[column][row]))
}

/// FUN_140109cc0: the original forward/left/up basis is not a conventional
/// camera-pose matrix. Preserve its axis/sign permutation and translation.
pub fn light_view(position: [f32; 3], basis: [[f32; 3]; 3]) -> ShadowMatrix {
    let [forward, left, up] = basis;
    let translation = |v: [f32; 3]| (position[1] * v[1] + position[0] * v[0]) + v[2] * position[2];
    [
        [-left[0], -left[1], -left[2], translation(left)],
        [up[0], up[1], up[2], -translation(up)],
        [-forward[0], -forward[1], -forward[2], translation(forward)],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// FUN_140109b60: shadow depth is conventional near=0/far=1, unlike the
/// reverse-depth main camera (FUN_1401098e0 in src/tome.rs).
pub fn perspective_bounds(
    horizontal: [f32; 2],
    vertical: [f32; 2],
    near: f32,
    far: f32,
) -> ShadowMatrix {
    let [left, right] = horizontal;
    let [bottom, top] = vertical;
    let (scale, offset) = if near < far {
        let denominator = far - near;
        (-(far / denominator), -(near * far / denominator))
    } else {
        (-1.0, -near)
    };
    [
        [
            (near * 2.0) / (right - left),
            0.0,
            (left + right) / (right - left),
            0.0,
        ],
        [
            0.0,
            (near * 2.0) / (top - bottom),
            (bottom + top) / (top - bottom),
            0.0,
        ],
        [0.0, 0.0, scale, offset],
        [0.0, 0.0, -1.0, 0.0],
    ]
}

/// FUN_140109ac0's off-center frustum wrapper.
pub fn perspective(tangent: [f32; 2], near: f32, far: f32, offset: [f32; 2]) -> ShadowMatrix {
    let side = tangent.map(|t| t * near);
    perspective_bounds(
        [-side[0] + offset[0], side[0] + offset[0]],
        [-side[1] + offset[1], side[1] + offset[1]],
        near,
        far,
    )
}

/// FUN_14032ad70, one-side/unfitted branch only (fit mode <1). Fitted and
/// split spots are explicitly separate paths, not approximated here.
pub fn unfitted_spot_projection(
    position: [f32; 3],
    basis: [[f32; 3]; 3],
    cutoff_cosine: f32,
    near: f32,
    far: f32,
) -> ShadowMatrix {
    let tangent = (1.0 - cutoff_cosine * cutoff_cosine).sqrt() / cutoff_cosine;
    multiply_rows(
        perspective([tangent; 2], near, far, [0.0; 2]),
        light_view(position, basis),
    )
}

/// FUN_14032e7c0. Spot fit mode2 tightens the camera receiver frustum from
/// the actual coarseDepth R channel; directional far fitting uses G instead.
/// The caller retains its previous planes when no accepted depth is below1.
/// DAT_14393740c is the camera NEAR limit (.01 in the original gameplay
/// capture); DAT_14393748c is its far limit (7000). The selected coarse
/// sample tightens the far end while preserving the reverse-Z near end.
pub fn spot_receiver_planes(
    shadow_clip: ShadowMatrix,
    camera_view: ShadowMatrix,
    camera_projection: ShadowMatrix,
    inverse_projection: ShadowMatrix,
    inverse_view_projection: ShadowMatrix,
    camera_near: f32,
    coarse: &[[f32; 2]; 4096],
) -> Option<[[f32; 4]; 6]> {
    let clip = multiply_rows(shadow_clip, inverse_view_projection);
    let mut minimum = f32::MAX;
    let mut selected = [0.0; 2];
    for y in 0..64 {
        let v = -(y as f32 * 0.03125 - 1.0);
        let y_product = clip.map(|row| row[1] * v);
        for x in 0..64 {
            let u = x as f32 * 0.03125 - 1.0;
            let depth = coarse[y * 64 + x][0];
            let p = std::array::from_fn::<_, 4, _>(|r| {
                ((clip[r][0] * u + y_product[r]) + clip[r][2] * depth) + clip[r][3]
            });
            if -p[3] <= p[0]
                && p[0] <= p[3]
                && -p[3] <= p[1]
                && p[1] <= p[3]
                && 0.0 <= p[2]
                && p[2] <= p[3]
                && depth < minimum
            {
                minimum = depth;
                selected = [u, v];
            }
        }
    }
    if !(minimum < 1.0) {
        return None;
    }
    let [u, v] = selected;
    let z = ((u * inverse_projection[2][0] + v * inverse_projection[2][1])
        + minimum * inverse_projection[2][2])
        + inverse_projection[2][3] * 1.0;
    let w = ((u * inverse_projection[3][0] + v * inverse_projection[3][1])
        + minimum * inverse_projection[3][2])
        + inverse_projection[3][3] * 1.0;
    let far = -(z / w);
    let denominator = camera_near - far;
    let mut projection = camera_projection;
    projection[2][2] = -(camera_near / denominator);
    projection[2][3] = -((camera_near * far) / denominator);
    Some(frustum_planes(
        multiply_rows(projection, camera_view),
        false,
        true,
    ))
}

/// FUN_140330ac0: apparent projected radius, nearest-power-of-two resolution
/// (ties choose the upper power), and the selected native resolution cap.
/// This is independent of the atlas admission minimum and later upgrades.
pub fn local_shadow_resolution(
    camera: [f32; 3],
    horizontal_fov: f32,
    position: [f32; 3],
    range: f32,
    kind: i32,
    quality: i32,
    normal_resolution: i32,
    high_resolution: i32,
    half_resolution: bool,
) -> (i32, f32) {
    let [x, y, z] = std::array::from_fn(|i| position[i] - camera[i]);
    let priority =
        ((1.0 / (horizontal_fov * 0.5).tan()) * range) / ((y * y + x * x) + z * z).sqrt();
    let mut cap = if kind == 2 && quality == 2 {
        high_resolution
    } else {
        normal_resolution
    };
    if half_resolution {
        cap >>= 1;
    }
    let value = cap as f32 * priority;
    // CVTTSS2SI returns the integer-indefinite sentinel on invalid conversion;
    // Rust's saturating float cast has different overflow/NaN semantics.
    let integer = if value >= -2147483648.0 && value < 2147483648.0 {
        value as i32
    } else {
        i32::MIN
    };
    let spread = |mut value: i32| {
        for shift in [1, 2, 4, 8, 16] {
            value |= value >> shift;
        }
        value
    };
    let lower = spread(integer).wrapping_add(1) >> 1;
    let upper = spread(integer.wrapping_sub(1)).wrapping_add(1);
    let distance = |v: i32| {
        let delta = v.wrapping_sub(integer);
        let sign = delta >> 31;
        (delta ^ sign).wrapping_sub(sign)
    };
    let nearest = if distance(lower) < distance(upper) {
        lower
    } else {
        upper
    };
    (cap.min(nearest), priority)
}

/// FUN_1403348e0 sorts the selected light wrappers by descending priority,
/// preserving original equal/unordered permutations. Difference comparison
/// matters: infinity minus itself is unordered, unlike comparing infinities.
pub fn sort_local_shadow_priorities<T>(records: &mut [T], priority: impl Fn(&T) -> f32) {
    crate::world_mesh::sort_shadow_records(records, |a, b| {
        (priority(a) - priority(b)).partial_cmp(&0.0)
    });
}

#[derive(Clone, Copy, Debug)]
pub struct LocalShadowCandidate {
    pub source: usize,
    pub flags: [u8; 2],
    pub kind: i32,
    pub quality: i32,
    pub position: [f32; 3],
    pub range: f32,
}

#[derive(Clone, Debug)]
pub struct LocalShadowRequest {
    pub candidate: LocalShadowCandidate,
    pub resolution: [i32; 2],
    pub priority: f32,
    pub side_count: usize,
}

/// FUN_140331cc0 through its final atlas reset, before per-light projection,
/// face cull and cache lookup. Temporary allocation tests govern extra-size
/// upgrades; they are never published as drawn or valid shadow sides.
/// The actual view caller34fbf0 starts this atlas empty too.
pub fn size_local_shadow_requests(
    candidates: &[LocalShadowCandidate],
    camera: [f32; 3],
    horizontal_fov: f32,
    settings: &crate::game_settings::LocalShadowSettings,
    half_resolution: bool,
    additional_view: bool,
    accumulated_pixels: i32,
    atlas: &mut ShadowAtlasAllocator,
) -> (Vec<LocalShadowRequest>, i32) {
    atlas.reset();
    let minimum = if half_resolution {
        settings.minimum_resolution >> 1
    } else {
        settings.minimum_resolution
    };
    let mut requests = Vec::new();
    let mut pixels = 0i32;
    for &candidate in candidates {
        if candidate.flags[0] & 2 == 0
            || (candidate.flags[1] & 1 != 0 && candidate.flags[0] & 0x20 == 0)
            || !(0..=2).contains(&candidate.kind)
        {
            continue;
        }
        let (size, priority) = local_shadow_resolution(
            camera,
            horizontal_fov,
            candidate.position,
            candidate.range,
            candidate.kind,
            candidate.quality,
            settings.normal_resolution,
            settings.extra_resolution,
            half_resolution,
        );
        if (size as u32) < (minimum as u32) {
            continue;
        }
        let side_count = if candidate.kind < 2 {
            6
        } else {
            usize::from(candidate.quality == 1) + 1
        };
        pixels = pixels.wrapping_add(size.wrapping_mul(size).wrapping_mul(side_count as i32));
        requests.push(LocalShadowRequest {
            candidate,
            resolution: [size; 2],
            priority,
            side_count,
        });
    }
    sort_local_shadow_priorities(&mut requests, |request| request.priority);
    let mut accumulated = accumulated_pixels;
    if additional_view {
        accumulated = accumulated.wrapping_add(pixels);
    } else {
        pixels = pixels.wrapping_add(accumulated);
        let total = (settings.atlas[0] as i32)
            .wrapping_mul(settings.atlas[1] as i32)
            .wrapping_mul(settings.atlas[2] as i32);
        // Native85-percent gate controls only the temporary upgrade search.
        if (pixels as f32 / total as f32) * 100.0 <= 85.0 {
            let mut temporary = requests
                .iter()
                .map(|request| {
                    (0..request.side_count)
                        .map(|_| {
                            atlas.allocate(
                                request.resolution[0] as u32,
                                request.resolution[1] as u32,
                            )
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            let normal = if half_resolution {
                settings.normal_resolution >> 1
            } else {
                settings.normal_resolution
            };
            let extra = if half_resolution {
                settings.extra_resolution >> 1
            } else {
                settings.extra_resolution
            };
            let difference = extra
                .wrapping_mul(extra)
                .wrapping_sub(normal.wrapping_mul(normal));
            for (request, sides) in requests.iter_mut().zip(&mut temporary) {
                if pixels.wrapping_add(difference) > total || 1.0 > request.priority {
                    break;
                }
                if request.candidate.kind == 2 && request.candidate.quality == 2 {
                    continue;
                }
                let next =
                    pixels.wrapping_add((request.side_count as i32).wrapping_mul(difference));
                if next > total {
                    continue;
                }
                for side in sides.iter_mut() {
                    if let Some(allocation) = side.take() {
                        atlas.release(allocation.id);
                    }
                    *side = atlas.allocate(extra as u32, extra as u32);
                }
                if sides.iter().any(Option::is_none) {
                    for side in sides.iter_mut() {
                        if let Some(allocation) = side.take() {
                            atlas.release(allocation.id);
                        }
                        *side = atlas
                            .allocate(request.resolution[0] as u32, request.resolution[1] as u32);
                    }
                } else {
                    request.resolution = [extra; 2];
                    pixels = next;
                }
            }
        }
    }
    atlas.reset();
    (requests, accumulated)
}

/// FUN_14010e6a0's three principal-axis matrices. Unsupported axes leave the
/// caller's matrix untouched, represented here by None.
pub fn axis_rotation(axis: i32, angle: f32) -> Option<[[f32; 3]; 3]> {
    let sine = angle.sin();
    let cosine = angle.cos();
    Some(match axis {
        0 => [[1.0, 0.0, 0.0], [0.0, cosine, sine], [0.0, -sine, cosine]],
        1 => [[cosine, 0.0, -sine], [0.0, 1.0, 0.0], [sine, 0.0, cosine]],
        2 => [[cosine, sine, 0.0], [-sine, cosine, 0.0], [0.0, 0.0, 1.0]],
        _ => return None,
    })
}

/// FUN_14000dce0's explicit three-term row product, used by split spots.
pub use crate::gameplay::reference_frame::basis_product;

pub struct SpotProjectionInput {
    pub position: [f32; 3],
    pub basis: [[f32; 3]; 3],
    pub cutoff_cosine: f32,
    pub near: f32,
    pub far: f32,
    pub side_count: usize,
    pub fit_mode: i32,
}

pub struct SpotFitCamera<'a> {
    pub planes: [[f32; 4]; 6],
    pub view: ShadowMatrix,
    pub projection: ShadowMatrix,
    pub inverse_projection: ShadowMatrix,
    pub inverse_view_projection: ShadowMatrix,
    pub near: f32,
    pub coarse: Option<&'a [[f32; 2]; 4096]>,
}

/// FUN_14032ad70, both split and fitted paths. Caller-owned crop rectangles
/// retain their old values when the original intersection finds no points.
pub fn prepare_spot_projections(
    input: &SpotProjectionInput,
    camera: Option<&SpotFitCamera<'_>>,
    rectangles: &mut [[f32; 4]],
    scratch: &mut ProjectionFitScratch,
) -> Result<Vec<ShadowMatrix>, String> {
    if !matches!(input.side_count, 1 | 2) || rectangles.len() != input.side_count {
        return Err("spot projection requires its actual one/two side crop bank".into());
    }
    let cosine = input.cutoff_cosine;
    let vertical = (1.0 - cosine * cosine).sqrt() / cosine;
    let (horizontal, bases) = if input.side_count == 2 {
        let angle = if -1.0 < cosine {
            if cosine < 1.0 {
                cosine.acos()
            } else {
                0.0
            }
        } else {
            std::f32::consts::PI
        } * 0.5;
        let half_cosine = angle.cos();
        let tangent = (1.0 - half_cosine * half_cosine).sqrt() / half_cosine;
        let left = axis_rotation(2, -angle)
            .ok_or("split spot projection has an unsupported rotation axis")?;
        let right = axis_rotation(2, angle)
            .ok_or("split spot projection has an unsupported rotation axis")?;
        (
            tangent,
            vec![
                basis_product(left, input.basis),
                basis_product(right, input.basis),
            ],
        )
    } else {
        (vertical, vec![input.basis])
    };
    let projection = perspective([horizontal, vertical], input.near, input.far, [0.0; 2]);
    let mut output = Vec::with_capacity(input.side_count);
    for (side, basis) in bases.into_iter().enumerate() {
        output.push(fit_local_shadow_projection(
            projection,
            light_view(input.position, basis),
            input.fit_mode,
            camera,
            &mut rectangles[side],
            scratch,
        )?);
    }
    Ok(output)
}

fn fit_local_shadow_projection(
    projection: ShadowMatrix,
    view: ShadowMatrix,
    mode: i32,
    camera: Option<&SpotFitCamera<'_>>,
    rectangle: &mut [f32; 4],
    scratch: &mut ProjectionFitScratch,
) -> Result<ShadowMatrix, String> {
    let clip = multiply_rows(projection, view);
    if mode < 1 {
        return Ok(clip);
    }
    let camera = camera.ok_or("fitted local shadow has no matching camera owner")?;
    let planes = if mode == 2 {
        spot_receiver_planes(
            clip,
            camera.view,
            camera.projection,
            camera.inverse_projection,
            camera.inverse_view_projection,
            camera.near,
            camera
                .coarse
                .ok_or("local fit mode2 has no coarseDepth source")?,
        )
        .unwrap_or(camera.planes)
    } else {
        camera.planes
    };
    let mut fitted = projection;
    if let Some(crop) = scratch.fit(planes, clip, &mut fitted) {
        *rectangle = crop;
    }
    Ok(multiply_rows(fitted, view))
}

/// FUN_140331640's six initialized forward/left/up bases, passed through the
/// same FUN_140109cc0 view builder as spots. Native side order is retained.
pub fn omni_face_view(position: [f32; 3], face: usize) -> Result<ShadowMatrix, String> {
    const BASES: [[[f32; 3]; 3]; 6] = [
        [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
        [[0.0, 0.0, 1.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        [[0.0, 0.0, -1.0], [-1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
        [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
        [[-1.0, 0.0, 0.0], [0.0, -1.0, 0.0], [0.0, 0.0, 1.0]],
    ];
    Ok(light_view(
        position,
        *BASES
            .get(face)
            .ok_or("omni face is outside its six-side bank")?,
    ))
}

/// FUN_14032ab80 uses conventional 90-degree faces and the same native
/// per-side receiver tightening/crop as the spot path.
pub fn prepare_omni_projections(
    position: [f32; 3],
    near: f32,
    far: f32,
    fit_mode: i32,
    camera: Option<&SpotFitCamera<'_>>,
    rectangles: &mut [[f32; 4]; 6],
    scratch: &mut ProjectionFitScratch,
) -> Result<[ShadowMatrix; 6], String> {
    let projection = perspective([1.0; 2], near, far, [0.0; 2]);
    let mut output = [[[0.0; 4]; 4]; 6];
    for face in 0..6 {
        output[face] = fit_local_shadow_projection(
            projection,
            omni_face_view(position, face)?,
            fit_mode,
            camera,
            &mut rectangles[face],
            scratch,
        )?;
    }
    Ok(output)
}

/// 333570 chooses two actual spot sides only at priority>=1. The earlier
/// 331cc0 sizing estimate reserves both before this per-light decision.
pub fn local_shadow_side_count(kind: i32, quality: i32, priority: f32) -> usize {
    if kind < 2 {
        6
    } else if kind == 2 {
        if quality == 1 && priority >= 1.0 {
            2
        } else {
            1
        }
    } else {
        0
    }
}

pub fn local_shadow_fit_mode(priority: f32, flags: u8, view_flags: u16, requested: i32) -> i32 {
    if priority >= 1.0 && flags & 0x20 == 0 && view_flags & 1 == 0 {
        requested
    } else {
        0
    }
}

/// Native spot cache slots distinguish the one-side projection (slot1)
/// from the dual projection (slots2/3). Omni slots are physical faces0..5.
pub fn local_shadow_cache_slot(kind: i32, count: usize, side: usize) -> u32 {
    (if kind == 2 { count + side } else { side }) as u32
}

#[derive(Clone, Debug)]
pub struct LocalShadowSideGeometry {
    pub clip: ShadowMatrix,
    pub atlas: ShadowMatrix,
    pub inverse_atlas: ShadowMatrix,
    pub bounds: [[f32; 3]; 2],
}

/// 333570/332f20 write this forward matrix for every allocated side before
/// camera culling. Culled sides retain it and their slice for TLF publication.
pub fn local_shadow_side_atlas(
    clip: ShadowMatrix,
    allocation: AtlasAllocation,
    atlas_extent: [u32; 2],
) -> ShadowMatrix {
    multiply_rows(
        atlas_projection(allocation.rect, atlas_extent[0], atlas_extent[1]),
        clip,
    )
}

/// Common surviving-side path in333570/332f20. The same canonical shadow
/// cube is tested through10a0d0 (109df0 only unpacks its six-float bounds).
pub fn local_shadow_side_geometry(
    clip: ShadowMatrix,
    camera_clip: ShadowMatrix,
    allocation: AtlasAllocation,
    atlas_extent: [u32; 2],
) -> Result<Option<LocalShadowSideGeometry>, String> {
    let mut inverse = [[0.0; 4]; 4];
    if !invert_rows(&clip, &mut inverse) {
        return Err("local shadow side projection is singular".into());
    }
    let camera = multiply_rows(camera_clip, inverse);
    if crate::render_model::transformed_aabb_clip_cull(
        &std::array::from_fn(|i| camera[i / 4][i % 4]),
        [-1.0, -1.0, 0.0],
        [1.0; 3],
    )
    .culled
    {
        return Ok(None);
    }
    let atlas = local_shadow_side_atlas(clip, allocation, atlas_extent);
    let mut inverse_atlas = [[0.0; 4]; 4];
    if !invert_rows(&atlas, &mut inverse_atlas) {
        return Err("local shadow atlas projection is singular".into());
    }
    let mut bounds = [
        [f32::from_bits(0x7149_f2ca); 3],
        [f32::from_bits(0xf149_f2ca); 3],
    ];
    for corner in 0..8 {
        let p = [
            if corner & 1 == 0 { -1.0 } else { 1.0 },
            if corner & 2 == 0 { -1.0 } else { 1.0 },
            if corner & 4 == 0 { 0.0 } else { 1.0 },
        ];
        let transform = |row: [f32; 4]| ((row[0] * p[0] + row[1] * p[1]) + row[2] * p[2]) + row[3];
        let reciprocal = 1.0 / transform(inverse[3]);
        for axis in 0..3 {
            let value = transform(inverse[axis]) * reciprocal;
            bounds[0][axis] = if bounds[0][axis] < value {
                bounds[0][axis]
            } else {
                value
            };
            bounds[1][axis] = if bounds[1][axis] > value {
                bounds[1][axis]
            } else {
                value
            };
        }
    }
    Ok(Some(LocalShadowSideGeometry {
        clip,
        atlas,
        inverse_atlas,
        bounds,
    }))
}

/// FUN_14010a710. Shadow extraction uses normalize=true and positive_xy=false.
/// The alternate XY mode is retained because the original helper exposes it.
pub fn frustum_planes(matrix: ShadowMatrix, positive_xy: bool, normalize: bool) -> [[f32; 4]; 6] {
    let combine = |a: [f32; 4], b: [f32; 4], subtract: bool| {
        std::array::from_fn(|i| if subtract { a[i] - b[i] } else { a[i] + b[i] })
    };
    let mut planes = [
        if positive_xy {
            matrix[0]
        } else {
            combine(matrix[3], matrix[0], false)
        },
        combine(matrix[3], matrix[0], true),
        if positive_xy {
            matrix[1]
        } else {
            combine(matrix[3], matrix[1], false)
        },
        combine(matrix[3], matrix[1], true),
        matrix[2],
        combine(matrix[3], matrix[2], true),
    ];
    if normalize {
        for p in &mut planes {
            let mut squared = (p[0] * p[0] + p[1] * p[1]) + p[2] * p[2];
            // Native MAXSS returns its second operand for NaN as well as
            // smaller/equal values. A plain <= guard loses that behavior.
            if !(squared > f32::MIN_POSITIVE) {
                squared = f32::MIN_POSITIVE;
            }
            let reciprocal = 1.0 / squared.sqrt();
            *p = p.map(|v| v * reciprocal);
        }
    }
    planes
}

/// FUN_140110790, including inclusive determinant tolerance and sum order.
pub fn intersect_three_planes(
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
    epsilon: f32,
) -> Option<[f32; 3]> {
    let yz = b[1] * c[2] - b[2] * c[1];
    let zx = c[0] * b[2] - b[0] * c[2];
    let xy = b[0] * c[1] - c[0] * b[1];
    let determinant = (a[0] * yz + a[1] * zx) + a[2] * xy;
    if !(epsilon <= determinant.abs()) {
        return None;
    }
    let by = b[1] * -c[3] - c[1] * -b[3];
    let bz = b[2] * -c[3] - c[2] * -b[3];
    let bx = b[0] * -c[3] - c[0] * -b[3];
    let reciprocal = 1.0 / determinant;
    Some([
        (yz * -a[3] + (a[1] * bz - a[2] * by)) * reciprocal,
        (-a[3] * zx + (a[2] * bx - a[0] * bz)) * reciprocal,
        (xy * -a[3] + (a[0] * by - a[1] * bx)) * reciprocal,
    ])
}

/// Reusable equivalent of FUN_14032e260's point-list scratch. The fit is done
/// when the native shadow owner updates, not once per draw or every frame.
#[derive(Default)]
pub struct ProjectionFitScratch {
    points: Vec<[f32; 3]>,
}

impl ProjectionFitScratch {
    /// Intersect camera and light frusta, quantize the visible XY region to
    /// eighths of clip space, and fit the supplied light projection. None
    /// leaves both projection and the caller's previous rectangle untouched.
    pub fn fit(
        &mut self,
        view_planes: [[f32; 4]; 6],
        clip: ShadowMatrix,
        projection: &mut ShadowMatrix,
    ) -> Option<[f32; 4]> {
        self.points.clear();
        let light_planes = frustum_planes(clip, false, true);
        let planes: [[f32; 4]; 12] = std::array::from_fn(|i| {
            if i < 6 {
                view_planes[i]
            } else {
                light_planes[i - 6]
            }
        });
        for i in 0..12 {
            for j in i + 1..12 {
                // The original starts the third plane at j, not j+1.
                // Equal planes fail its 0.01 determinant tolerance.
                for k in j..12 {
                    let Some(point) = intersect_three_planes(planes[i], planes[j], planes[k], 0.01)
                    else {
                        continue;
                    };
                    if planes.iter().all(|p| {
                        let distance =
                            ((point[1] * p[1] + point[0] * p[0]) + point[2] * p[2]) + p[3];
                        !(distance <= 0.01 && distance < -0.01)
                    }) {
                        self.points.push(point);
                    }
                }
            }
        }
        if self.points.is_empty() {
            return None;
        }
        let mut low = [f32::MAX; 2];
        let mut high = [-f32::MAX; 2];
        for p in &self.points {
            let row = |r: usize| {
                ((p[0] * clip[r][0] + p[1] * clip[r][1]) + p[2] * clip[r][2]) + clip[r][3]
            };
            let w = row(3);
            let mut xy = [row(0), row(1)];
            if w != 0.0 {
                let reciprocal = 1.0 / w;
                xy = xy.map(|v| v * reciprocal);
            }
            for axis in 0..2 {
                if xy[axis] <= low[axis] {
                    low[axis] = xy[axis];
                }
                if high[axis] <= xy[axis] {
                    high[axis] = xy[axis];
                }
            }
        }
        let clamp = |v: f32| {
            if -1.0 <= v {
                if 1.0 < v {
                    1.0
                } else {
                    v
                }
            } else {
                -1.0
            }
        };
        let low = low.map(|v| (clamp(v) * 8.0).floor() * 0.125);
        let high = high.map(|v| (clamp(v) * 8.0).ceil() * 0.125);
        let scale = [2.0 / (high[0] - low[0]), 2.0 / (high[1] - low[1])];
        projection[0][0] *= scale[0];
        projection[1][1] *= scale[1];
        projection[0][2] = scale[0] * low[0] + 1.0;
        projection[1][2] = scale[1] * low[1] + 1.0;
        Some([low[0], low[1], high[0], high[1]])
    }
}

/// FUN_1402ce6a0: pixel rectangle to atlas UV, including Y inversion.
/// Endpoints are the allocator's inclusive pixels; do not add one here.
pub fn atlas_projection(rect: [i32; 4], width: u32, height: u32) -> ShadowMatrix {
    let [x0, y0, x1, y1] = rect;
    let [x0, x1] = [x0, x1].map(|x| x as f32 / width as f32);
    let [y0, y1] = [y0, y1].map(|y| y as f32 / height as f32);
    [
        [(x1 - x0) * 0.5, 0.0, 0.0, (x1 + x0) * 0.5],
        [0.0, -((y1 - y0) * 0.5), 0.0, (y1 + y0) * 0.5],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AtlasAllocation {
    pub id: u32,
    pub slice: usize,
    pub rect: [i32; 4],
}

struct AtlasNode {
    rect: [i32; 4],
    id: i32,
    children: Option<[usize; 2]>,
}

/// Native FUN_1402cdfb0/1402cee50/1402ce8d0/1402cf2e0 guillotine tree.
/// Slice dimensions/count, allocation requests and cache lifetime are the
/// original shadow owner's inputs, NOT defaults chosen by this allocator.
/// Rust indices replace pointer identity; freed nodes are reused, not leaked.
pub struct ShadowAtlasAllocator {
    nodes: Vec<AtlasNode>,
    spare: Vec<usize>,
    roots: Vec<Vec<usize>>,
    next_id: u32,
}

impl ShadowAtlasAllocator {
    /// FUN_1402ce970 returns every descendant to the pool, preserves root
    /// rectangles/banks, and restarts the allocation counter at zero.
    pub fn reset(&mut self) {
        let roots = self.roots.iter().flatten().copied().collect::<Vec<_>>();
        for root in roots {
            let mut pending = Vec::new();
            if let Some(children) = self.nodes[root].children.take() {
                pending.extend(children);
            }
            self.nodes[root].id = -1;
            while let Some(index) = pending.pop() {
                if let Some(children) = self.nodes[index].children.take() {
                    pending.extend(children);
                }
                self.nodes[index].id = -1;
                self.spare.push(index);
            }
        }
        self.next_id = 0;
    }
    pub fn new(slice_rectangles: &[[i32; 4]], first_id: u32) -> Self {
        Self::new_banks(&[slice_rectangles], first_id)
    }

    /// Native owner +8 indexes 16-byte bank descriptors. All banks share the
    /// node pool and +0x24 allocation counter; IDs must not restart per bank.
    pub fn new_banks(banks: &[&[[i32; 4]]], first_id: u32) -> Self {
        let mut nodes = Vec::new();
        let roots = banks
            .iter()
            .map(|rectangles| {
                rectangles
                    .iter()
                    .map(|&rect| {
                        let index = nodes.len();
                        nodes.push(AtlasNode {
                            rect,
                            id: -1,
                            children: None,
                        });
                        index
                    })
                    .collect()
            })
            .collect();
        Self {
            nodes,
            spare: Vec::new(),
            roots,
            next_id: first_id,
        }
    }

    fn node(&mut self, rect: [i32; 4]) -> usize {
        let value = AtlasNode {
            rect,
            id: -1,
            children: None,
        };
        if let Some(index) = self.spare.pop() {
            self.nodes[index] = value;
            index
        } else {
            self.nodes.push(value);
            self.nodes.len() - 1
        }
    }

    fn find(&mut self, index: usize, width: u32, height: u32) -> Option<usize> {
        let [x0, y0, x1, y1] = self.nodes[index].rect;
        let available_width = x1.wrapping_sub(x0).wrapping_add(1) as u32;
        let available_height = y1.wrapping_sub(y0).wrapping_add(1) as u32;
        if available_width < width || available_height < height {
            return None;
        }
        if let Some([first, second]) = self.nodes[index].children {
            return self
                .find(first, width, height)
                .or_else(|| self.find(second, width, height));
        }
        if self.nodes[index].id >= 0 {
            return None;
        }
        if available_width == width && available_height == height {
            return Some(index);
        }
        let (first, second) = if (available_height.wrapping_sub(height) as i32)
            < (available_width.wrapping_sub(width) as i32)
        {
            let split = x0.wrapping_add(width as i32);
            ([x0, y0, split.wrapping_sub(1), y1], [split, y0, x1, y1])
        } else {
            let split = y0.wrapping_add(height as i32);
            ([x0, y0, x1, split.wrapping_sub(1)], [x0, split, x1, y1])
        };
        let first = self.node(first);
        let second = self.node(second);
        self.nodes[index].children = Some([first, second]);
        self.find(first, width, height)
    }

    pub fn allocate(&mut self, width: u32, height: u32) -> Option<AtlasAllocation> {
        self.allocate_in(0, width, height)
    }

    pub fn allocate_in(&mut self, bank: usize, width: u32, height: u32) -> Option<AtlasAllocation> {
        for slice in 0..self.roots[bank].len() {
            if let Some(index) = self.find(self.roots[bank][slice], width, height) {
                let id = self.next_id;
                self.next_id = self.next_id.wrapping_add(1);
                self.nodes[index].id = id as i32;
                return Some(AtlasAllocation {
                    id,
                    slice,
                    rect: self.nodes[index].rect,
                });
            }
        }
        None
    }

    fn release_node(&mut self, index: usize, id: i32) -> bool {
        let Some([first, second]) = self.nodes[index].children else {
            if self.nodes[index].id != id {
                return false;
            }
            self.nodes[index].id = -1;
            return true;
        };
        if !self.release_node(first, id) && !self.release_node(second, id) {
            return false;
        }
        if [first, second]
            .into_iter()
            .all(|child| self.nodes[child].children.is_none() && self.nodes[child].id < 0)
        {
            self.nodes[index].children = None;
            self.spare.extend([first, second]);
        }
        true
    }

    pub fn release(&mut self, id: u32) -> bool {
        self.release_in(0, id)
    }

    pub fn release_in(&mut self, bank: usize, id: u32) -> bool {
        for slice in 0..self.roots[bank].len() {
            if self.release_node(self.roots[bank][slice], id as i32) {
                return true;
            }
        }
        false
    }
}

/// Directional projection outputs owned by the renderer. Retained cascades
/// must not be cleared when the native refresh test or alternating policy skips.
#[derive(Clone, Debug)]
pub struct DirectionalCascade {
    pub clip: ShadowMatrix,
    pub atlas: ShadowMatrix,
    pub inverse_atlas: ShadowMatrix,
    pub caster_clip: ShadowMatrix,
    pub camera: [f32; 3],
    pub depth_offset: f32,
    pub near_far: [f32; 2],
}

/// Typed inputs to FUN_14032b280; settings come from the view/environment owner,
/// not inferred from the current color visibility or replacement quality defaults.
#[derive(Clone, Copy)]
pub struct DirectionalProjectionInput {
    pub camera_projection: ShadowMatrix,
    pub camera_view: ShadowMatrix,
    pub renderer_sun_direction: [f32; 3],
    pub camera_near: f32,
    pub shadow_near: f32,
    pub fars: [f32; 4],
    /// Current parsed/rescaled r_shadowCascadeFars bank at DAT_1422b3ca0.
    /// FUN_140330630 may change it before this projection update.
    pub authored_fars: [f32; 4],
    pub count: usize,
    pub resolution: i32,
    /// Owner +0x2060, assigned an arkStaticWorldModelLocal at 14023a99e.
    /// Do not substitute depth-cache readiness or first-frame parity for it.
    pub static_world_model_present: bool,
    pub alternating: bool,
    pub frame_counter: i32,
    pub force_first: bool,
}

/// Persistent arkParallelShadowPepareResults fields used by FUN_140332900.
/// The shader's `parallelLightSliceFars` is this owner's
/// PREVIOUS effective far bank, not an independently supplied render parameter.
/// FUN_140351780 binds &DAT_143308e20 to preparation (140353668) and stores
/// that same address in gather-results slot1 (1403537c2). Its +0xb00 bank is
/// therefore DAT_143309920, and gather's +0xafc+count*4 reads its last far.
#[derive(Clone, Debug)]
pub struct ParallelShadowPrepareState {
    pub far_state: CascadeFarState,
    pub fars: [f32; 4],
    pub centers: [[f32; 3]; 4],
    pub cascades: [DirectionalCascade; 4],
}

impl ParallelShadowPrepareState {
    /// The original global output/center banks start zeroed. Mark the CVar
    /// modified so its first update performs the native parse/rescale branch.
    pub fn new() -> Self {
        Self {
            far_state: CascadeFarState {
                authored_fars: [4.0, 12.0, 30.0, 75.0],
                authored_cvar_flags: 1 << 18,
                adaptation_cvar_flags: 0,
                previous_view_translation: [0.0; 3],
            },
            fars: [0.0; 4],
            centers: [[0.0; 3]; 4],
            cascades: std::array::from_fn(|_| DirectionalCascade {
                clip: [[0.0; 4]; 4],
                atlas: [[0.0; 4]; 4],
                inverse_atlas: [[0.0; 4]; 4],
                caster_clip: [[0.0; 4]; 4],
                camera: [0.0; 3],
                depth_offset: 0.0,
                near_far: [0.0; 2],
            }),
        }
    }

    /// FUN_140332900's split -> projection -> publication sequence. The caller
    /// resolves the actual GPU adaptive-far candidate before entering here.
    /// Retained cascade matrices and the preceding far bank survive frames.
    /// Return the projection refresh bits; these do not mean a GPU cache exists.
    pub fn prepare(
        &mut self,
        far_input: &CascadeFarInput,
        projection_input: &DirectionalProjectionInput,
    ) -> Result<[bool; 4], String> {
        if far_input.count != projection_input.count || !(1..=4).contains(&far_input.count) {
            return Err("parallel prepare split/projection counts disagree".into());
        }
        let mut far_input = *far_input;
        far_input.slice_nears = self.fars;
        let fars = update_cascade_fars(&mut self.far_state, &far_input);
        let mut projection_input = *projection_input;
        projection_input.fars = fars;
        projection_input.authored_fars = self.far_state.authored_fars;
        let refreshed = update_directional_projections(
            &projection_input,
            &mut self.centers,
            &mut self.cascades,
        )?;
        self.fars = fars;
        Ok(refreshed)
    }

    pub fn receiver_maximum_distance(&self, count: usize) -> Result<f32, String> {
        count
            .checked_sub(1)
            .and_then(|index| self.fars.get(index))
            .copied()
            .ok_or_else(|| "receiver cascade count must be 1..=4".into())
    }
}

/// Native directional snapping, center-distance refresh and alternating policy.
/// Raw a76250 culling-context assignment is represented by caster_clip/camera;
/// its untouched private scratch fields are not fabricated here.
pub fn update_directional_projections(
    input: &DirectionalProjectionInput,
    centers: &mut [[f32; 3]; 4],
    cascades: &mut [DirectionalCascade; 4],
) -> Result<[bool; 4], String> {
    if !(1..=4).contains(&input.count) || input.resolution <= 0 {
        return Err("invalid directional cascade count/resolution".into());
    }
    let mut inverse_camera_view = [[0.0; 4]; 4];
    if !invert_rows(&input.camera_view, &mut inverse_camera_view) {
        return Err("singular directional camera view".into());
    }
    let ray = input
        .renderer_sun_direction
        .map(|v| f32::from_bits(v.to_bits() ^ 0x8000_0000));
    let shadow_view = directional_rotation_rows(ray);
    let mut inverse_shadow_view = [[0.0; 4]; 4];
    if !invert_rows(&shadow_view, &mut inverse_shadow_view) {
        return Err("singular directional light view".into());
    }
    let corners = shadow_box_corners([-1.0, -1.0, 0.0, 1.0, 1.0, 1.0]);
    let further_threshold =
        (input.fars[input.count - 1] / input.authored_fars[input.count - 1]) * 0.05;
    let mut updated = [false; 4];
    for index in 0..input.count {
        let mut view = shadow_view;
        let mut inverse_view = inverse_shadow_view;
        if index != 0 && input.alternating && input.static_world_model_present {
            let last = index == input.count - 1;
            if last != (input.frame_counter % 2 == 0) {
                continue;
            }
        }
        let near = if index == 0 {
            input.camera_near
        } else {
            input.fars[index - 1]
        };
        let mut far = input.fars[index];
        if far == near {
            far += f32::from_bits(0x38d1_b717);
        }
        let mut projection = input.camera_projection;
        projection[2][2] = -(far / (far - near));
        projection[2][3] = -((far * near) / (far - near));
        let mut inverse_projection = [[0.0; 4]; 4];
        if !invert_rows(&projection, &mut inverse_projection) {
            return Err("singular directional camera projection".into());
        }
        let light_corners =
            multiply_rows(view, multiply_rows(inverse_camera_view, inverse_projection));
        let mut low = [f32::MAX; 3];
        let mut high = [-f32::MAX; 3];
        for corner in corners {
            let mut point: [f32; 3] = std::array::from_fn(|r| {
                ((corner[0] * light_corners[r][0] + corner[1] * light_corners[r][1])
                    + corner[2] * light_corners[r][2])
                    + light_corners[r][3]
            });
            let w = ((corner[0] * light_corners[3][0] + corner[1] * light_corners[3][1])
                + corner[2] * light_corners[3][2])
                + light_corners[3][3];
            if w != 0.0 {
                let reciprocal = 1.0 / w;
                point = point.map(|v| v * reciprocal);
            }
            for axis in 0..3 {
                if high[axis] <= point[axis] {
                    high[axis] = point[axis];
                }
                if point[axis] <= low[axis] {
                    low[axis] = point[axis];
                }
            }
        }
        let step = (index + 1) as f32;
        low = low.map(|v| (v / step).floor() * step);
        high = high.map(|v| (v / step).ceil() * step);
        let extent = [high[0] - low[0], high[1] - low[1], (high[2] - low[2]).abs()];
        let midpoint = [(high[0] + low[0]) * 0.5, (high[1] + low[1]) * 0.5, high[2]];
        let origin: [f32; 3] = std::array::from_fn(|r| {
            (((midpoint[0] * inverse_view[r][0] + midpoint[1] * inverse_view[r][1])
                + midpoint[2] * inverse_view[r][2])
                + inverse_view[r][3])
                - ray[r] * input.shadow_near
        });
        let mut light_origin: [f32; 3] = std::array::from_fn(|r| {
            ((origin[0] * view[r][0] + origin[1] * view[r][1]) + origin[2] * view[r][2])
                + view[r][3]
        });
        let pixel = [
            extent[0] * (1.0 / input.resolution as f32),
            extent[1] * (1.0 / input.resolution as f32),
        ];
        for axis in 0..2 {
            if pixel[axis] != 0.0 {
                light_origin[axis] = (light_origin[axis] / pixel[axis]).floor() * pixel[axis];
            }
        }
        let center: [f32; 3] = std::array::from_fn(|r| {
            ((inverse_view[r][1] * light_origin[1] + inverse_view[r][0] * light_origin[0])
                + inverse_view[r][2] * light_origin[2])
                + inverse_view[r][3]
        });
        let delta = std::array::from_fn::<_, 3, _>(|r| center[r] - centers[index][r]);
        let distance_sq = (delta[1] * delta[1] + delta[0] * delta[0]) + delta[2] * delta[2];
        let threshold = if index == 0 {
            if input.force_first {
                0.0
            } else {
                0.0005
            }
        } else {
            further_threshold
        };
        if !(threshold <= distance_sq) {
            continue;
        }
        centers[index] = center;
        for r in 0..3 {
            inverse_view[r][3] = center[r];
        }
        inverse_view[3][3] = 1.0;
        if !invert_rows(&inverse_view, &mut view) {
            return Err("singular translated directional view".into());
        }
        let far = extent[2] + input.shadow_near;
        let offset = input.shadow_near / (input.shadow_near - far);
        let mut projection = [[0.0; 4]; 4];
        projection[0][0] = 2.0 / extent[0].abs();
        projection[1][1] = 2.0 / extent[1].abs();
        projection[2][2] = -1.0 / (far - input.shadow_near);
        projection[2][3] = offset;
        projection[3][3] = 1.0;
        let clip = multiply_rows(projection, view);
        projection[2][2] = -1.0 / far;
        projection[2][3] = 0.0;
        let caster_clip = multiply_rows(projection, view);
        let atlas = shadow_atlas_rows(input.resolution, input.resolution as u32, &clip);
        let mut inverse_atlas = [[0.0; 4]; 4];
        if !invert_rows(&atlas, &mut inverse_atlas) {
            return Err("singular directional atlas projection".into());
        }
        cascades[index] = DirectionalCascade {
            clip,
            atlas,
            inverse_atlas,
            caster_clip,
            camera: center,
            depth_offset: offset,
            near_far: [input.shadow_near, far],
        };
        updated[index] = true;
    }
    Ok(updated)
}

/// Bounds selection in FUN_14035f5b0 before it calls FUN_14032de00.
/// `world_bounds` is the static world's actual query-header box, not a union
/// of visible meshes. The original tests inverted X only; do not replace its
/// predicate with a generic "valid AABB" test or reject unordered floats here.
pub fn select_whole_view_shadow_bounds(
    authored: [[f32; 3]; 2],
    world_bounds: [[f32; 3]; 2],
) -> [[f32; 3]; 2] {
    if whole_view_shadow_uses_world_bounds(authored) {
        world_bounds
    } else {
        authored
    }
}

/// FUN_14035f5b0 does not require/read the world-query root when the
/// authored area is usable. Keep this predicate shared with its selector.
pub fn whole_view_shadow_uses_world_bounds(authored: [[f32; 3]; 2]) -> bool {
    let all_zero = authored.iter().flatten().all(|&value| value == 0.0);
    let point = authored[0]
        .iter()
        .zip(authored[1])
        .all(|(&low, high)| low == high);
    all_zero || authored[1][0] < authored[0][0] || point
}

/// FUN_140334170's numeric whole-view shadow preparation. 14032de00 submits
/// its casters to the final physical layer; ComputeParallelShadow selects this
/// projection beyond the last cascade split. Bounds/direction/near are actual
/// owner inputs, never filled from a captured frame or another cascade.
pub fn whole_view_shadow_projection(
    world_bounds: [[f32; 3]; 2],
    direction: [f32; 3],
    shadow_near: f32,
    resolution: i32,
) -> Result<DirectionalCascade, String> {
    if resolution <= 0 || !(shadow_near > 0.0) {
        return Err("invalid whole-view shadow resolution/near".into());
    }
    let mut view = directional_rotation_rows(direction);
    let mut inverse = [[0.0; 4]; 4];
    if !invert_rows(&view, &mut inverse) {
        return Err("singular native whole-view shadow direction".into());
    }
    let bounds = projected_box_bounds(&view, world_bounds, false);
    let x = (bounds[0][0] + bounds[1][0]) * 0.5;
    let y = (bounds[0][1] + bounds[1][1]) * 0.5;
    let mut camera = [0.0; 3];
    for row in 0..3 {
        camera[row] = (inverse[row][0] * x
            + inverse[row][1] * y
            + inverse[row][2] * bounds[1][2]
            + inverse[row][3])
            - shadow_near * direction[row];
        inverse[row][3] = camera[row];
    }
    inverse[3] = [0.0, 0.0, 0.0, 1.0];
    if !invert_rows(&inverse, &mut view) {
        return Err("singular translated native whole-view shadow direction".into());
    }
    let far = (bounds[1][2] - bounds[0][2]).abs() + shadow_near;
    let offset = shadow_near / (shadow_near - far);
    let projection = [
        [2.0 / (bounds[1][0] - bounds[0][0]).abs(), 0.0, 0.0, 0.0],
        [0.0, 2.0 / (bounds[1][1] - bounds[0][1]).abs(), 0.0, 0.0],
        [0.0, 0.0, -1.0 / (far - shadow_near), offset],
        [0.0, 0.0, 0.0, 1.0],
    ];
    let clip = multiply_rows(projection, view);
    let atlas = shadow_atlas_rows(resolution, resolution as u32, &clip);
    let mut inverse_atlas = [[0.0; 4]; 4];
    if !invert_rows(&atlas, &mut inverse_atlas) {
        return Err("singular native whole-view shadow atlas".into());
    }
    Ok(DirectionalCascade {
        clip,
        atlas,
        inverse_atlas,
        caster_clip: clip,
        camera,
        depth_offset: offset,
        near_far: [shadow_near, far],
    })
}
