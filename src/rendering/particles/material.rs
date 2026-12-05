//! Installed particle/add_default inputs and specialization defaults. Texture
//! image programs resolve through the same archive path as other materials.
use std::{collections::BTreeMap, sync::Arc};

use crate::{
    archive::Catalog,
    assets::environment::{ParameterReader, ParameterSource},
    entities::EnvironmentRenderParameters,
    render_program::*,
    shader_cache::ProgramLibrary,
};

const OPTIONS: &[&str] = &[
    "twoSidedLighting",
    "fx/opt/radial_ramp",
    "fx/opt/use_lookup",
    "fx/opt/use_diffuse",
    "fx/opt/uv_disto1",
    "fx/opt/uv_disto2",
    "fx/opt/uv_Disto2xDisto1",
    "fx/opt/uv_disto1_uniform",
    "fx/opt/uv_disto2_uniform",
    "fx/opt/use_clamp_sampler",
    "fx/opt/use_mirror_sampler",
    "fx/opt/use_bilinear_sampler",
    "fx/opt/use_disto_has_mask",
    "fx/opt/use_flipbook",
    "fx/opt/flipbook_is_mask",
    "fx/opt/no_alpha_lookup_modulate",
    "fx/opt/opacity_scroll_mask",
    "fx/opt/use_softcontact",
    "fx/opt/view_dependent_fade",
    "fx/opt/use_lighting",
    "fx/opt/fresnel",
    "fx/opt/fresnel/useNormalMap",
    "fx/opt/fresnel/useLUT",
    "fx/opt/use_macroUV",
];
const UNIFORMS: &[&str] = &[
    "fx/auto_exposure_amount",
    "particleFogScatterPower",
    "material_seed",
    "color_Adjust",
    "radial_RampPow",
    "lookup_adjust",
    "disto1_Strength",
    "disto1_Tilling",
    "disto1_PanningSpeed",
    "disto1_RotationSpeed",
    "disto2_Strength",
    "disto2_Tilling",
    "disto2_PanningSpeed",
    "disto2_RotationSpeed",
    "opacity_Tilling",
    "opacity_PanningSpeed",
    "opacity_RotationSpeed",
    "particleDistanceFadeIn",
    "particleDistanceFadeOut",
    "depth_Threshold",
    "particleAlphaTest",
];

/// A particle renderer's material is any idMaterial (1401ea9e0/1401edab0
/// publish desc+0x278 unchanged); only `particle/` MAIN programs are FX-pass
/// programs. Anything else is a world program drawn by its material passes.
pub fn world_program(catalog: &Catalog, name: &str) -> Result<bool, String> {
    let bytes = crate::material::declaration(catalog, name)?;
    let program = crate::material::authored_program_override(&bytes, "mainProgram")
        .ok_or_else(|| format!("particle main program absent: {name}"))?;
    Ok(!program.to_ascii_lowercase().starts_with("particle/"))
}

pub struct ParticleLightingMaterial {
    pub pixel: Option<ParticlePixelMaterial>,
    pub gloss: [f32; 2],
    pub metallic: [f32; 2],
    /// Active gloss, metallic and specular texture reads, in that order.
    pub maps: [bool; 3],
    pub bump: bool,
    /// Detail normals are read only inside the base bump-map branch.
    pub detail_bump: Option<[f32; 2]>,
    pub uv: [f32; 4],
    pub gloss_in_alpha: bool,
    pub dielectric: [f32; 4],
    pub metal_diffuse: [f32; 4],
    pub shadow_flags: u32,
    pub shadow_filtering: i32,
}

pub struct ParticlePixelMaterial {
    pub self_shadowed_bump: bool,
    pub fuzz: Option<[f32; 2]>,
    pub fuzz_mask: bool,
    pub translucency: Option<ParticleTranslucencyMaterial>,
    pub sheen: [f32; 2],
    /// Diffuse lookup, sheen, emissive and emissive-mask texture reads.
    pub maps: [bool; 4],
    pub emissive: [f32; 4],
    pub emissive_clip: [f32; 2],
    pub exposure_emissive: bool,
}

pub struct ParticleTranslucencyMaterial {
    pub vertex_alpha: bool,
    /// Distortion, power, intensity and minimum ramp position.
    pub phase: [f32; 4],
    /// Inner, medium and outer colours; inner.w carries the ramp scale.
    pub ramp: [[f32; 4]; 3],
}

pub struct ParticleMaterial {
    pub name: String,
    pub distortion: bool,
    /// `particle/scrolling_water` uses its own texture and normal evaluation.
    pub scrolling_water: bool,
    /// `particle/liquid`: flow-mapped opacity through a lookup ramp, BC5
    /// normals distorting the diffuse UV, an optional screen reflexion map;
    /// unlit and unfogged.
    pub liquid: bool,
    /// `particle/dissolve`: distorted opacity through the lookup_fire ramp,
    /// alpha from the alpha_Adjust smoothstep; fully fogged.
    pub dissolve: bool,
    /// `particle/fire`: fire ball, light and smoke masks through the
    /// lookup_fire (and optional lookup_light) ramps, normal-distorted;
    /// unlit and fully fogged.
    pub fire: bool,
    /// `particle/add_liquid`: thresholded sum of two panned distortion
    /// layers, fog-seeded panning and per-pixel fog.
    pub add_liquid: bool,
    /// `particle/water` and `particle/blood` (the same fragment): opacity
    /// thresholds, a banded normal and normal-distorted diffuse.
    pub water: bool,
    /// 1402d5210 derives the mask variant from MAIN only when no distinct
    /// authored masking program is present. Such programs need their own owner.
    pub masking_uses_main: bool,
    /// Not isAlpha (2d5210's class test on the MAIN blend state): the
    /// renderer is a model surface drawn in the zPrePass and the opaque
    /// colour pass, not in the FX colour pass.
    pub opaque: bool,
    pub state: crate::render_state::RenderState,
    /// Material+4a high three bits, consumed by declaration analysis1c4460.
    pub darkvision_layer: u8,
    pub options: BTreeMap<String, i32>,
    pub uniforms: BTreeMap<String, [f32; 4]>,
    pub images: BTreeMap<String, Arc<super::image_resources::ParticleImage>>,
    pub volume: Option<Arc<super::image_resources::ParticleImage>>,
    pub distortion_volume: Option<Arc<super::image_resources::ParticleImage>>,
    pub lighting: Option<ParticleLightingMaterial>,
}
impl ParticleMaterial {
    pub fn option(&self, name: &str) -> Result<i32, String> {
        self.options
            .get(&name.to_ascii_lowercase())
            .copied()
            .ok_or_else(|| format!("particle option {name} was not resolved"))
    }
    pub fn uniform(&self, name: &str) -> Result<[f32; 4], String> {
        self.uniforms
            .get(&name.to_ascii_lowercase())
            .copied()
            .ok_or_else(|| format!("particle uniform {name} was not resolved"))
    }
    pub fn load(
        catalog: &Catalog,
        library: &mut ProgramLibrary,
        name: &str,
    ) -> Result<Self, String> {
        Self::load_shared(
            catalog,
            library,
            name,
            &mut super::image_resources::ParticleImages::default(),
        )
    }

    pub(crate) fn load_shared(
        catalog: &Catalog,
        library: &mut ProgramLibrary,
        name: &str,
        image_resources: &mut super::image_resources::ParticleImages,
    ) -> Result<Self, String> {
        let path = format!(
            "generated/decls/material/{}.decl",
            name.to_ascii_lowercase()
        );
        let bytes = catalog
            .read(&path)
            .map_err(|e| e.to_string())?
            .ok_or_else(|| format!("particle material absent: {path}"))?;
        let program = crate::material::authored_program_override(&bytes, "mainProgram")
            .ok_or_else(|| format!("particle main program absent: {name}"))?;
        let distortion = program.eq_ignore_ascii_case("particle/dist_blur");
        let scrolling_water = program.eq_ignore_ascii_case("particle/scrolling_water");
        let liquid = program.eq_ignore_ascii_case("particle/liquid");
        let dissolve = program.eq_ignore_ascii_case("particle/dissolve");
        let fire = program.eq_ignore_ascii_case("particle/fire");
        let add_liquid = program.eq_ignore_ascii_case("particle/add_liquid");
        let water = program.eq_ignore_ascii_case("particle/water")
            || program.eq_ignore_ascii_case("particle/blood");
        let masking_uses_main =
            crate::material::authored_program_override(&bytes, "maskingProgram")
                .is_none_or(|masking| masking.eq_ignore_ascii_case(&program));
        if !distortion
            && !scrolling_water
            && !liquid
            && !dissolve
            && !fire
            && !add_liquid
            && !water
            && !program.eq_ignore_ascii_case("particle/add_default")
        {
            return Err(format!("particle program {program} is not connected"));
        }
        let definition = library
            .definition(program.as_bytes())?
            .ok_or("particle program definition absent")?;
        let defaults = definition.defaults.clone();
        let text = crate::entities::declaration_text(&bytes);
        let state = crate::render_state::material_render_state(&text, definition.render_state())?;
        // A legacy parms block may name its stageSort symbolically
        // (sortCoverage, sortTrans); resolve it as material declarations do.
        let empty_block = SerializedParameterBlock {
            flags: 0,
            parameters: Vec::new(),
        };
        let shared = std::cell::RefCell::new(&mut *library);
        let mut parameters = crate::entities::material_float_parameters_with_stage_sort(
            &text,
            |name| {
                shared.borrow().parameter_kinds.get(name.as_bytes())
                    == Some(&RenderParameterKind::Uniform)
            },
            |name| {
                shared
                    .borrow_mut()
                    .registered_float_vector(catalog, &empty_block, name.as_bytes(), None)
                    .map_err(|error| error.to_string())
            },
        )?
        .into_iter()
        .map(|(name, words)| SerializedParameter {
            name: name.into_bytes(),
            kind: RenderParameterKind::Uniform,
            value: SerializedParameterValue::Words(words),
        })
        .collect::<Vec<_>>();
        parameters.extend(
            crate::entities::material_resource_parameters(&text, |name| {
                library.parameter_kinds.get(name.as_bytes()) == Some(&RenderParameterKind::Texture)
            })?
            .into_iter()
            .map(|(name, value)| SerializedParameter {
                name: name.into_bytes(),
                kind: RenderParameterKind::Texture,
                value: SerializedParameterValue::Name(value.into_bytes()),
            }),
        );
        let material = SerializedParameterBlock {
            flags: 0,
            parameters,
        };
        let overrides = SerializedParameterBlock {
            flags: 0,
            parameters: crate::material::material_option_parameters(&bytes, |name| {
                library.parameter_kinds.get(name.as_bytes()) == Some(&RenderParameterKind::Option)
            })?
            .into_iter()
            .map(|(name, value)| SerializedParameter {
                name: name.into_bytes(),
                kind: RenderParameterKind::Option,
                value: SerializedParameterValue::Words([value as u32, 0, 0, 0]),
            })
            .collect(),
        };
        let mut options = OPTIONS
            .iter()
            .map(|name| {
                library
                    .option_value(program.as_bytes(), &overrides, name.as_bytes())
                    .map(|value| (name.to_ascii_lowercase(), value))
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        if distortion {
            options.insert(
                "fx/opt/distblur_constant_offset".into(),
                library.option_value(
                    program.as_bytes(),
                    &overrides,
                    b"fx/opt/distblur_constant_offset",
                )?,
            );
        }
        if scrolling_water {
            for name in ["fx/opt/water_alpha_mask_spec", "fx/opt/use_mesh"] {
                options.insert(
                    name.into(),
                    library.option_value(program.as_bytes(), &overrides, name.as_bytes())?,
                );
            }
        }
        if liquid {
            for name in [
                "fx/opt/use_flow_map",
                "fx/opt/use_flow_mask",
                "fx/opt/use_reflexion",
            ] {
                options.insert(
                    name.into(),
                    library.option_value(program.as_bytes(), &overrides, name.as_bytes())?,
                );
            }
            // The installed program reads an undeclared diffuseAlbedo under
            // this option, so the original cannot compile it.
            if options["fx/opt/view_dependent_fade"] != 0 {
                return Err(format!(
                    "particle/liquid view_dependent_fade does not compile in the original: {name}"
                ));
            }
            // add_default's lighting option has no effect on this unlit
            // program; 14 installed liquid materials still author it.
            options.insert("fx/opt/use_lighting".into(), 0);
        }
        if water {
            for name in ["fx/opt/liquid_alpha_fb_animated", "fx/opt/use_mesh"] {
                options.insert(
                    name.into(),
                    library.option_value(program.as_bytes(), &overrides, name.as_bytes())?,
                );
            }
        }
        if add_liquid {
            for name in ["fx/opt/fade_threshold", "fx/opt/no_opacity_map"] {
                options.insert(
                    name.into(),
                    library.option_value(program.as_bytes(), &overrides, name.as_bytes())?,
                );
            }
            // The program has no lighting; the option belongs to add_default.
            options.insert("fx/opt/use_lighting".into(), 0);
        }
        if fire {
            let name = "fx/opt/use_lookup_light";
            options.insert(
                name.into(),
                library.option_value(program.as_bytes(), &overrides, name.as_bytes())?,
            );
            // The fire program has no lighting; the option belongs to add_default.
            options.insert("fx/opt/use_lighting".into(), 0);
        }
        if dissolve {
            for name in ["fx/opt/tile_alpha", "fx/opt/use_mesh"] {
                options.insert(
                    name.into(),
                    library.option_value(program.as_bytes(), &overrides, name.as_bytes())?,
                );
            }
            // Vertex lighting level 3 references an undeclared n in the
            // installed program; no installed dissolve material is lit.
            if options["fx/opt/use_lighting"] != 0 {
                return Err(format!("lit particle/dissolve is not connected: {name}"));
            }
        }
        let opaque = !crate::material::shadow_is_alpha(
            state[0],
            library.option_value(program.as_bytes(), &overrides, b"isDecal")? != 0,
            library.option_value(program.as_bytes(), &overrides, b"decalType")? as u32,
            library.option_value(program.as_bytes(), &overrides, b"skyType")? as u32,
        );
        // The rewrite connects the opaque zPrePass/colour programs of the
        // water programs (particle/blood) with pixel lighting, and of the
        // unlit particle/liquid.
        if opaque && !(liquid || (water && options["fx/opt/use_lighting"] == 1)) {
            return Err(format!(
                "opaque particle program {program} is not connected: {name}"
            ));
        }
        let empty = EnvironmentRenderParameters::default();
        let darkvision_layer =
            library.registered_option_value(&overrides, b"rendering/darkVisionLayer")? as u8 & 7;
        let reader = ParameterReader {
            catalog,
            parameters: &empty,
        };
        let scopes = parameters::ParameterScopes {
            view: &reader,
            blocks: &[&defaults, &material],
        };
        let scroll_uniforms: &[&str] = if options["fx/opt/opacity_scroll_mask"] != 0 {
            &[
                "opacity_Scroll_Mask_Tilling",
                "opacity_Scroll_Mask_PanningSpeed",
                "opacity_Scroll_Mask_RotationSpeed",
            ]
        } else {
            &[]
        };
        let mut extra_uniforms = scroll_uniforms.to_vec();
        if distortion {
            extra_uniforms.extend(["fogStart", "fogEnd", "fogScale"]);
        }
        if scrolling_water {
            extra_uniforms.push("liquid_Disto_amount");
        }
        if dissolve {
            extra_uniforms.extend(["distoStrength", "alpha_Adjust"]);
        }
        if fire {
            extra_uniforms.extend([
                "fire_distortion",
                "lookup_adjust",
                "fire_intensity",
                "fire_light_color",
                "fire_light_intensity",
                "fire_smoke_color",
            ]);
        }
        if water {
            extra_uniforms.extend([
                "liquid_Threshold",
                "liquid_nm_thresholds",
                "liquid_inner_alpha",
                "liquid_Disto_amount",
                "liquid_default_alpha",
            ]);
        }
        if add_liquid {
            extra_uniforms.extend([
                "distoStrength",
                "liquid_Threshold",
                "fogStart",
                "fogEnd",
                "fogScale",
            ]);
        }
        if liquid {
            extra_uniforms.extend([
                "flowmap_strength",
                "liquid_outer_alpha",
                "liquid_inner_alpha",
                "fresnel_power",
                "fresnel_intensity",
                "fresnel_color",
                "liquid_Disto_amount",
            ]);
            if options["fx/opt/use_reflexion"] != 0 {
                extra_uniforms.extend(["liquid_Disto_reflx", "liquid_rflx_intensity"]);
            }
        }
        if options["fx/opt/use_macrouv"] != 0 {
            extra_uniforms.push("macroUvAmount");
        }
        if options["fx/opt/fresnel"] != 0 {
            extra_uniforms.extend(["particleFresnelThreshold", "particleFresnelStrength"]);
            if options["fx/opt/fresnel/usenormalmap"] != 0 {
                extra_uniforms.push("Layer0_ScaleBias");
            }
        }
        let uniforms = UNIFORMS
            .iter()
            .chain(extra_uniforms.iter())
            .map(|name| {
                scopes
                    .vector(name)
                    .map(|value| (name.to_ascii_lowercase(), value))
            })
            .collect::<Result<BTreeMap<_, _>, _>>()?;
        let mut images = BTreeMap::new();
        // fx/opacity is not sampled when a flipbook volume replaces it
        // (add_default's TextureColor, the water and dist_blur flipbook
        // branches) or when add_default/dist_blur build opacity with
        // RadialRamp; installed materials of both kinds point fx/opacity
        // at a flipbook volume, which is not a 2D image.
        let flipbook_volume = !scrolling_water
            && !liquid
            && !dissolve
            && !fire
            && !add_liquid
            && options["fx/opt/use_flipbook"] != 0;
        let radial_opacity = !scrolling_water
            && !liquid
            && !dissolve
            && !fire
            && !add_liquid
            && !water
            && options["fx/opt/radial_ramp"] != 0;
        for (image, option) in [
            ("fx/opacity", None),
            ("fx/disto1", Some("fx/opt/uv_disto1")),
            ("fx/disto2", Some("fx/opt/uv_disto2")),
            ("fx/diffuse", Some("fx/opt/use_diffuse")),
            ("fx/lookup", Some("fx/opt/use_lookup")),
            ("fx/opacity_scroll_mask", Some("fx/opt/opacity_scroll_mask")),
            ("fx/macroUvMap", Some("fx/opt/use_macrouv")),
            (
                "particleFresnelNormalMap",
                Some("fx/opt/fresnel/usenormalmap"),
            ),
            ("particleFresnelLUT", Some("fx/opt/fresnel/uselut")),
        ] {
            if (flipbook_volume || radial_opacity) && image == "fx/opacity" {
                continue;
            }
            let water_required =
                scrolling_water && matches!(image, "fx/disto1" | "fx/disto2" | "fx/diffuse");
            // particle/liquid samples only opacity, lookup and diffuse here,
            // whatever add_default's options say.
            if liquid && !matches!(image, "fx/opacity" | "fx/lookup" | "fx/diffuse") {
                continue;
            }
            // The water programs sample opacity (or the flipbook) and diffuse.
            if water && !matches!(image, "fx/opacity" | "fx/diffuse") {
                continue;
            }
            if water && image == "fx/diffuse" {
                images.insert(
                    image.into(),
                    image_resources.image(catalog, &scopes.image_source(image)?)?,
                );
                continue;
            }
            // particle/fire samples none of add_default's images.
            if fire {
                continue;
            }
            // particle/dissolve samples opacity and the distortion layers.
            if dissolve && !matches!(image, "fx/opacity" | "fx/disto1" | "fx/disto2") {
                continue;
            }
            // particle/add_liquid always samples disto1; disto2 and diffuse
            // follow their options.
            if add_liquid
                && !matches!(
                    image,
                    "fx/opacity" | "fx/disto1" | "fx/disto2" | "fx/diffuse"
                )
            {
                continue;
            }
            if add_liquid && image == "fx/disto1" {
                let source = scopes.image_source(image)?;
                images.insert(
                    image.to_ascii_lowercase(),
                    image_resources.image(catalog, &source)?,
                );
                continue;
            }
            let liquid_required = liquid && matches!(image, "fx/lookup" | "fx/diffuse");
            if (!water_required
                && !liquid_required
                && option.is_some_and(|name| options[name] == 0))
                || (image.starts_with("particleFresnel") && options["fx/opt/fresnel"] == 0)
            {
                continue;
            }
            let source = scopes.image_source(image)?;
            images.insert(
                image.to_ascii_lowercase(),
                image_resources
                    .image(catalog, &source)
                    .map_err(|error| format!("{image} {error}"))?,
            );
        }
        if dissolve {
            images.insert(
                "fx/lookup_fire".into(),
                image_resources.image(catalog, &scopes.image_source("fx/lookup_fire")?)?,
            );
        }
        if fire {
            for image in [
                "fx/normals",
                "fx/fire_ball",
                "fx/fire_light",
                "fx/fire_smoke",
                "fx/lookup_fire",
            ] {
                images.insert(
                    image.into(),
                    image_resources.image(catalog, &scopes.image_source(image)?)?,
                );
            }
            if options["fx/opt/use_lookup_light"] != 0 {
                images.insert(
                    "fx/lookup_light".into(),
                    image_resources.image(catalog, &scopes.image_source("fx/lookup_light")?)?,
                );
            }
        }
        if water && options["fx/opt/use_flipbook"] == 0 {
            images.insert(
                "fx/normals".into(),
                image_resources.image(catalog, &scopes.image_source("fx/normals")?)?,
            );
        }
        if scrolling_water || liquid {
            images.insert(
                "fx/normals".into(),
                image_resources.image(catalog, &scopes.image_source("fx/normals")?)?,
            );
        }
        if liquid {
            for (image, option) in [
                ("fx/flowmap", "fx/opt/use_flow_map"),
                ("fx/liquid_mask", "fx/opt/use_flow_mask"),
                ("fx/reflexion", "fx/opt/use_reflexion"),
            ] {
                if options[option] != 0 {
                    images.insert(
                        image.into(),
                        image_resources.image(catalog, &scopes.image_source(image)?)?,
                    );
                }
            }
        }
        let lighting = if !distortion && !liquid && options["fx/opt/use_lighting"] != 0 {
            let mut read_option =
                |name: &str| library.option_value(program.as_bytes(), &overrides, name.as_bytes());
            // These owners still need the shared surface-map evaluator. Never
            // admit them as untextured lighting or silently drop a map/layer.
            for name in [
                "extraLayer",
                "useParallaxMapping",
                "staticDecalCount",
                "hasAnimatedEmissive",
                "hasDynamicDecals",
            ] {
                if read_option(name)? != 0 {
                    return Err(format!(
                        "particle lighting surface input {name} is not connected"
                    ));
                }
            }
            let gloss = scopes.vector("wardRoughness")?;
            let pixel = if options["fx/opt/use_lighting"] == 1 {
                let self_shadowed_bump = read_option("useSelfShadowedBumpMap")? != 0;
                let fuzz = if read_option("fuzz/enable")? != 0 {
                    Some([
                        scopes.vector("fuzz/fresnel")?[0],
                        scopes.vector("fuzz/intensity")?[0],
                    ])
                } else {
                    None
                };
                let fuzz_mask = fuzz.is_some() && read_option("fuzz/hasMask")? != 0;
                let translucency = if read_option("translucency/enable")? != 0 {
                    let mut ramp = [
                        scopes.vector("translucency/ramp/innerColor")?,
                        scopes.vector("translucency/ramp/mediumColor")?,
                        scopes.vector("translucency/ramp/outerColor")?,
                    ];
                    ramp[0][3] = scopes.vector("translucency/scale")?[0];
                    Some(ParticleTranslucencyMaterial {
                        vertex_alpha: read_option("translucencyUseVertexColor")? != 0,
                        phase: [
                            scopes.vector("translucency/distortion")?[0],
                            scopes.vector("translucency/power")?[0],
                            scopes.vector("translucency/intensity")?[0],
                            scopes.vector("translucency/min")?[0],
                        ],
                        ramp,
                    })
                } else {
                    None
                };
                // BRDF_particles includes standard Ward; translucency_hq only
                // executes in BRDF_skin, independently of this material flag.
                for (image, enabled) in [
                    ("selfShadowedBumpMap", self_shadowed_bump),
                    ("fuzz/mask", fuzz_mask),
                    (
                        "translucencyMap",
                        translucency.as_ref().is_some_and(|t| !t.vertex_alpha),
                    ),
                ] {
                    if enabled {
                        images.insert(
                            image.to_ascii_lowercase(),
                            image_resources.image(catalog, &scopes.image_source(image)?)?,
                        );
                    }
                }
                let maps = [
                    read_option("hasDiffuseLookup")? != 0,
                    read_option("hasSheenMap")? != 0,
                    read_option("hasEmissiveMap")? != 0,
                    read_option("hasEmissiveMaskMap")? != 0,
                ];
                for (image, enabled) in [
                    "diffuseLookup",
                    "sheenMap",
                    "emissiveMap",
                    "emissiveMaskMap",
                ]
                .into_iter()
                .zip(maps)
                {
                    if enabled {
                        images.insert(
                            image.to_ascii_lowercase(),
                            image_resources.image(catalog, &scopes.image_source(image)?)?,
                        );
                    }
                }
                let colour = scopes.vector("emissiveColorConstant")?;
                let clip = scopes.vector("emissiveClipParms")?;
                Some(ParticlePixelMaterial {
                    self_shadowed_bump,
                    fuzz,
                    fuzz_mask,
                    translucency,
                    sheen: [
                        scopes.vector("sheen")?[0],
                        scopes.vector("sheenImportance")?[0],
                    ],
                    maps,
                    emissive: [
                        colour[0],
                        colour[1],
                        colour[2],
                        scopes.vector("emissiveIntensity")?[0],
                    ],
                    emissive_clip: [clip[0], clip[1]],
                    exposure_emissive: read_option("whaleOilEmissivePATCH")? != 0,
                })
            } else {
                None
            };
            let metallic = scopes.vector("metallicMinMax")?;
            let gloss_in_alpha = read_option("glossInDiffuseAlpha")? != 0;
            // Scrolling water derives its normal from fx/normals; its source
            // does not execute the ordinary material bump-map fetch.
            // The water programs build their own normal from fx/normals.
            let bump = !scrolling_water && !water && read_option("hasBumpMap")? != 0;
            let detail_bump = if bump && read_option("hasDetailBumpMap")? != 0 {
                Some([
                    scopes.vector("detailBumpmapTiling")?[0],
                    scopes.vector("detailBumpmapIntensity")?[0],
                ])
            } else {
                None
            };
            let maps = [
                read_option("hasGlossMap")? != 0 && !gloss_in_alpha,
                read_option("hasMetallicMap")? != 0,
                read_option("hasSpecularMap")? != 0,
            ];
            for (name, enabled) in ["glossMap", "metallicMap", "specularMap"]
                .into_iter()
                .zip(maps)
            {
                if enabled {
                    images.insert(
                        name.to_ascii_lowercase(),
                        image_resources.image(catalog, &scopes.image_source(name)?)?,
                    );
                }
            }
            for (name, enabled) in [("bumpmap", bump), ("detailBumpmap", detail_bump.is_some())] {
                if enabled {
                    images.insert(
                        name.to_ascii_lowercase(),
                        image_resources.image(catalog, &scopes.image_source(name)?)?,
                    );
                }
            }
            let needs_uv = bump || pixel.is_some() || maps.into_iter().any(|enabled| enabled);
            Some(ParticleLightingMaterial {
                pixel,
                maps,
                bump,
                detail_bump,
                uv: if needs_uv {
                    scopes.vector("Layer0_ScaleBias")?
                } else {
                    [0.; 4]
                },
                gloss: [gloss[0], gloss[1]],
                metallic: [metallic[0], metallic[1]],
                gloss_in_alpha,
                dielectric: scopes.vector("specularTintDielectric")?,
                metal_diffuse: scopes.vector("diffuseAlbedoMetallic")?,
                shadow_flags: u32::from(read_option("shadow/useNormalOffset")? != 0)
                    | (u32::from(read_option("shadow/useSlopeScale")? != 0) << 1)
                    | (u32::from(read_option("shadow/useSlopeScaleBias")? != 0) << 2)
                    | (u32::from(read_option("shadow/slopeScaleIsPostProjection")? != 0) << 3),
                shadow_filtering: read_option("shadowFilteringQuality")?,
            })
        } else {
            None
        };
        let volume = if !scrolling_water
            && !liquid
            && !dissolve
            && !fire
            && !add_liquid
            && options["fx/opt/use_flipbook"] != 0
        {
            Some(image_resources.volume(catalog, &scopes.image_source("fx/flipbook")?)?)
        } else {
            None
        };
        let distortion_volume = if (distortion || water) && options["fx/opt/use_flipbook"] != 0 {
            Some(image_resources.volume(catalog, &scopes.image_source("fx/flipbooknormals")?)?)
        } else {
            None
        };
        // 1402d4e20 / 1402eab10: all material consumers raise one image's
        // role priority; it is not a separate priority per draw-state variant.
        let alpha_test = crate::material::program_option(&bytes, program.as_bytes(), "alphaTest");
        for (parameter, image) in &images {
            image.sampling_priority.fetch_max(
                crate::texture::image_sampling_priority(parameter, alpha_test),
                std::sync::atomic::Ordering::Relaxed,
            );
        }
        Ok(Self {
            name: name.to_owned(),
            distortion,
            scrolling_water,
            liquid,
            dissolve,
            fire,
            add_liquid,
            water,
            masking_uses_main,
            opaque,
            state,
            darkvision_layer,
            options,
            uniforms,
            images,
            volume,
            distortion_volume,
            lighting,
        })
    }
}
