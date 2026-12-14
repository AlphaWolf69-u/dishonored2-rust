use super::*;
pub(super) fn register(i: &mut Inventory) {
    for (names, layout, v, f) in [
        (
            "dark_vision_layers",
            "bdttt",
            "dark_vision_depth_vertex",
            "",
        ),
        (
            "dark_vision_layers",
            "bdttt",
            "dark_vision_layer_vertex",
            "dark_vision_layer_fragment",
        ),
        (
            "dark_vision_wave",
            "auto",
            "dark_vision_wave_vertex",
            "dark_vision_wave_colour",
        ),
        (
            "dark_vision_wave",
            "auto",
            "dark_vision_wave_vertex",
            "dark_vision_wave_distortion",
        ),
        ("position_depth", "b/t", "position_depth", ""),
        ("water_foam_depth", "auto", "vertex", "fragment"),
        (
            "point_sampling separable_gaussian_blur",
            "auto",
            "vertex",
            "fragment",
        ),
        (
            "fog_ray_visibility_filter",
            "auto",
            "visibility_vertex",
            "visibility_fragment",
        ),
        ("hair_resolve", "auto", "resolve_vertex", "resolve_fragment"),
        ("ao_dwao", "auto", "dwao_vertex", "dwao_occlusion"),
    ] {
        i.pair(names, &module(names), v, f, layout);
    }
    let stencil = module("point_sampling camera_stencil");
    for (v, f) in [
        ("near", "near"),
        ("far", "far"),
        ("autofocus", "far"),
        ("constant", "constant"),
    ] {
        i.pair(
            "camera_stencil",
            &stencil,
            &format!("stencil_{v}_vertex"),
            &format!("stencil_{f}_fragment"),
            "auto",
        );
    }
    let flash = module("flash_transfer");
    for f in ["copy_fragment", "encode_fragment", "decode_fragment"] {
        i.pair("flash_transfer", &flash, "transfer_vertex", f, "t");
    }
    for a in [false, true] {
        for b in [false, true] {
            let m = Module::parse("fog_capture", &shader_sources::fog_capture(a, b));
            i.pair(&format!("fog_capture-{a}-{b}"), &m, "capture", "", "auto");
        }
    }
    let fog = module("shadow fog_math fog_shadow fog");
    for f in [
        "depth",
        "canvas",
        "shadow",
        "world",
        "upscale",
        "upscale_slope",
    ] {
        i.pair(
            "fog",
            &fog,
            "fog_vertex",
            &format!("fog_{f}_fragment"),
            "auto",
        );
    }
    i.pair(
        "fog",
        &fog,
        "fog_interior_vertex",
        "fog_interior_fragment",
        "auto",
    );
    i.pair(
        "fog",
        &fog,
        "fog_interior_mesh_vertex",
        "fog_interior_fragment",
        "b--t---s/t",
    );
    let filter = module("fog_filter");
    for idx in 0..4 {
        i.pipeline(
            "fog_filter",
            &filter,
            "vertex",
            &filter,
            "fragment",
            "btttss",
            &[("FOG_GAUSSIAN", idx & 1), ("FOG_GODRAYS", idx >> 1)],
        );
    }
    let sun = module("fog_math fog_sun_mask fog_sun_sprite");
    i.pair(
        "sun_sprite",
        &sun,
        "fog_sun_vertex",
        "fog_sun_sprite_fragment",
        "b-t--s",
    );
    for idx in 0..3 {
        i.pipeline(
            "sun_mask",
            &sun,
            "fog_sun_vertex",
            &sun,
            "fog_sun_fragment",
            "bbttts",
            &[
                ("SUN_SCATTERING", (idx != 0) as u32),
                ("SUN_SHADOWING", (idx == 2) as u32),
            ],
        );
    }
    for (names, layout, fragment) in [
        (
            "shadow fog_math fog_rays",
            "bbtttts",
            "fog_ray_scatter_fragment",
        ),
        (
            "shadow fog_math fog_rays fog_rays_stencil",
            "bbttttst",
            "fog_ray_scatter_stencil",
        ),
    ] {
        let ray = module(names);
        for (f, t) in [
            ("fog_ray_visibility_fragment", 0),
            (fragment, 0),
            (fragment, 1),
        ] {
            i.pipeline(
                "fog_rays",
                &ray,
                "fog_ray_vertex",
                &ray,
                f,
                layout,
                &[("RAY_TURBULENCE", t)],
            );
        }
    }
    let screen = module("shadow screen_shadows dwao_shadow_blur");
    for (name, layout) in [
        ("screen_visibility", "tbtststst"),
        ("screen_bilateral", "tbtststst"),
        ("screen_pack_depth", "tbtststst"),
        ("screen_pack_depth", "-bt"),
        ("screen_pack_default_depth", "-b-------t"),
    ] {
        i.pair("screen_shadow", &screen, "screen_vertex", name, layout);
    }
    i.pair(
        "screen_shadow",
        &screen,
        "screen_dwao_vertex",
        "screen_dwao_blur",
        "-b-s----t/b",
    );
    let water = module("shadow_world_project motion_vector water_depth water_world_depth");
    for (v, l) in [
        ("water_depth_vertex", "d"),
        ("water_world_depth_vertex", "d/tt"),
    ] {
        for f in ["", "water_depth_fragment"] {
            i.pair("water_depth", &water, v, f, l);
        }
    }
    let vs = module("probe_weights shadow water_probes shadow_world_project water_world_colour");
    let surface="hdr point_sampling texture_array_sampling shadow water_lighting water_environment screen_ray water_refraction water_reflection water_surface";
    for exposure in [false, true] {
        let fs=module(&format!("ocean_noise water_normals {surface} probe_weights water_probes water_colour colour_output water_world_colour_parameters water_world_colour_pass {}",if exposure{"water_world_colour_exposure"}else{""}));
        for (v, inputs) in [
            ("water_world_colour_vertex", "ttttt"),
            ("water_world_colour_vertex_without_probes", "tt"),
            ("water_model_colour_vertex", "tttttt"),
        ] {
            i.pipeline(
                "water_colour",
                &vs,
                v,
                &fs,
                if exposure {
                    "water_world_colour_fragment_with_exposure"
                } else {
                    "water_world_colour_fragment"
                },
                &format!(
                    "d/{inputs}/d/ttttttttttssssss{}",
                    if exposure { "t" } else { "" }
                ),
                &[],
            );
        }
        let ocean=module(&format!("ocean_noise ocean_surface motion_vector ocean_vertex {surface} colour_output ocean_colour ocean_colour_pass {}",if exposure{"ocean_colour_exposure"}else{""}));
        i.pair(
            "ocean_colour",
            &ocean,
            "ocean_colour_vertex",
            if exposure {
                "ocean_colour_fragment_with_exposure"
            } else {
                "ocean_colour_fragment"
            },
            if exposure {
                "dt/ttttttttsss/ttttttttttts"
            } else {
                "d/ttttttttsss/ttttttttttts"
            },
        );
    }
    shadows(i);
    passes(i);
    particles(i);
}
fn shadows(i: &mut Inventory) {
    for (src, layout, v, f) in [
        ("shadow_opaque", "d", "vertex", ""),
        ("shadow_alpha", "d/tsb", "vertex", "fragment"),
        (
            "animate_vegetation shadow_vegetation",
            "d/ts",
            "vertex",
            "fragment",
        ),
        ("shadow_world_project shadow_world", "d/tt", "vertex", ""),
        (
            "shadow_world_project shadow_world",
            "d/ttts",
            "vertex_alpha",
            "fragment",
        ),
        (
            "shadow_world_project shadow_world",
            "d/ttts",
            "vertex_alpha",
            "fragment_vista",
        ),
        (
            "animate_vegetation shadow_world_project shadow_world_vegetation",
            "d/tttst",
            "vertex",
            "fragment",
        ),
        (
            "animate_vegetation shadow_world_project shadow_world_vegetation",
            "d/ttts",
            "vertex_fixed",
            "fragment",
        ),
    ] {
        i.pair(src, &module(src), v, f, layout);
    }
    for count in [4, 8] {
        for (alpha, dither) in [(false, false), (true, false), (true, true)] {
            let src = format!(
                "const SKIN_INFLUENCES:u32={count}u;\nconst SKIN_DITHER:bool={dither};\n{}",
                source("shadow_skin")
            );
            let m = Module::parse("shadow_skin", &src);
            i.pair(
                &format!("shadow_skin-{count}-{dither}"),
                &m,
                "vertex",
                if alpha { "fragment" } else { "" },
                if alpha { "d/tts" } else { "d/t" },
            );
        }
    }
}
fn passes(i: &mut Inventory) {
    let scatter = module("colour_output shadow light_scattering light_scattering_pass");
    for idx in 0..4 {
        i.pipeline(
            "scatter",
            &scatter,
            "light_scatter_vertex",
            &scatter,
            "light_scatter_fragment",
            "auto",
            &[
                ("SCATTER_TEMPORAL", idx & 1),
                ("SCATTER_BW_EXCLUDED", idx >> 1),
            ],
        );
    }
    for (names,layout,v,f) in [
        ("point_sampling autofocus","bttsu","focus_update",""),
        ("bloom","bts","bloom_vertex","bloom_fragment"),
        ("glass_distortion shader_math camera_effects camera_blur","bbtttttss","dof_vertex","dof_mrt"),
        ("glass_distortion shader_math camera_effects camera_blur","bbtttttss","dof_vertex","dof_single"),
        ("point_sampling camera_fuzziness","bttts","fuzz_vertex","fuzz_fragment"),
        ("camera_mask_blur","bts","blur_vertex","blur_fragment"),
        ("colour_cube","btt---us","blend_cubes",""),
        ("colour_cube","btttttus","apply_cube_overrides",""),
        ("flash","b/ts","flash_vertex","flash_fragment"),
        ("flash_filters","bts","filter_vertex","matrix_fragment"),
        ("flash_filters","bts","filter_vertex","blur_fragment"),

        ("point_sampling fog_lookup","bttttt","vertex","blend_fog_lookup"),
        ("point_sampling fog_lookup","bttttt","vertex","override_fog_lookup"),
        ("fog_math fog_volume","dtts","area_vertex","area_fragment"),
        ("fog_math fog_volume","dt-s","area_interval_vertex","area_interval_fragment"),
        ("lens_flare","btttss","flare_vertex","threshold_fragment"),
        ("lens_flare","btttss","flare_vertex","generate_fragment"),
        ("lens_flare","btttss","flare_vertex","blur_fragment"),
        ("luminance","bts","luminance_vertex","luminance_first"),
        ("luminance","bts","luminance_vertex","luminance_standard"),
        ("occlusion_query","d","occlusion_query_vertex",""),
        ("ocean_noise ocean_surface motion_vector ocean_vertex ocean_depth","d/ttttttttsss","ocean_depth_vertex","ocean_depth_fragment"),
        ("ocean_noise ocean_surface ocean_height_query","auto","ocean_height_query",""),
        ("ocean_noise ocean_surface ocean_water_line","auto","vertex","fragment"),
        ("ocean_collision","auto","collision_vertex","collision_fragment"),
        ("ocean_foam","auto","foam_from_height",""),
        ("ocean_foam","auto","foam_from_jacobian",""),
        ("ocean_displacement","auto","fullscreen_vertex","displacement_fragment"),
        ("ocean_gradients","auto","fullscreen_vertex","gradients_fragment"),
        ("ocean_spectrum","auto","update_spectrum",""),
        ("ocean_fft","auto","radix_eight",""),
        ("ocean_fft","auto","radix_eight_final",""),
        ("colour_output particle_transparency_resolve","ttbt","resolve_vertex","resolve_fragment"),
        ("fullscreen_distortion","auto","fullscreen_distortion_vertex","fullscreen_distortion_fragment"),
        ("screen_distortion","dtttsts","screen_distortion_vertex","screen_distortion_fragment"),
        ("motion_distortion","auto","motion_distortion_vertex","motion_distortion_fragment"),
        ("screen_quad","dtttststt","screen_distortion_vertex","screen_distortion_fragment"),
        ("screen_quad","dtttststt","screen_distortion_vertex","screen_blend_fragment"),
        ("shadow_depth_copy","auto","vertex","fragment"),
        ("sss_blur","auto","vertex","blur"),
        ("depth_copy","auto","vertex","fragment"),
        ("depth_copy_2d","auto","vertex","identity"),
        ("depth_copy_2d","auto","vertex","unhack"),
        ("depth_copy_2d","auto","vertex","downscale"),
        ("area_light_copy","auto","copy_area_light",""),
        ("tlf_cull","auto","clear_heads",""),
        ("tlf_cull","auto","cull",""),
        ("tlf_depth","auto","gather_depth",""),
        ("coarse_depth","auto","generate_coarse_depth",""),
        ("depth_reduction","auto","reduce_depth",""),
        ("tone_mapping tone_mapping_pass","bttst","display_vertex","display_fragment"),
        ("tone_mapping tone_mapping_pass hdr colour_output shader_math lens_streak lens_composite tone_lens_pass","bttstbtttt","display_vertex","display_lens_fragment"),
        ("underwater_stencil","auto","vertex","volume_fragment"),
        ("underwater_stencil","auto","vertex","ocean_fragment"),
        ("colour_output hdr water_hdr","btt","water_hdr_vertex","water_hdr_encode"),
        ("colour_output hdr water_hdr","btt","water_hdr_vertex","water_hdr_decode"),
    ]{i.pair(names,&module(names),v,f,layout);}
    for (part, entry, layout) in [
        ("linear_depth", "linear_depth", "t"),
        ("deinterleave", "deinterleave_top", "t"),
        ("deinterleave", "deinterleave_bottom", "t"),
        ("normals", "reconstruct_normal", "ts"),
        ("coarse", "coarse", "ttsb"),
        ("reinterleave", "reinterleave", "t"),
    ] {
        i.pair(
            "ao",
            &module(&format!("ao_parameters ao_{part}")),
            "ao_vertex",
            &format!("ao_{entry}"),
            &format!("b/{layout}"),
        );
    }
    for (src, l) in [
        ("colour_downscale_source", "btss"),
        ("hdr_downscale_source", "btsst"),
    ] {
        let m = module(&format!("colour_output colour_downscale {src}"));
        for kind in ["", "mesh_"] {
            i.pair(
                src,
                &m,
                &format!("downscale_{kind}vertex"),
                &format!("downscale_{kind}fragment"),
                l,
            );
        }
    }
    let sky = source("sky")
        .lines()
        .filter(|l| !l.starts_with("#import ") && !l.starts_with("#define_import_path "))
        .collect::<Vec<_>>()
        .join("\n");
    i.pair(
        "sky",
        &Module::parse("sky", &format!("{}\n{sky}", source("sky_mask"))),
        "sky_mask_vertex",
        "sky_mask_fragment",
        "bd/ttttts",
    );
    for host in [true, false] {
        let m = Module::parse(
            "camera_alpha",
            &shader_sources::camera_alpha(&source("glass_distortion camera_alpha_composite"), host),
        );
        i.pair("camera_alpha", &m, "alpha_vertex", "alpha_fragment", "auto");
        let m = Module::parse(
            "camera_combine",
            &shader_sources::camera_combine(
                &source("point_sampling camera_effects camera_combine"),
                host,
            ),
        );
        i.pair(
            "camera_combine",
            &m,
            "camera_vertex",
            "camera_fragment",
            "btttttttsst",
        );
    }
    i.pair(
        "fog_depth",
        &Module::parse("fog_depth", shader_sources::FOG_DEPTH),
        "vertex",
        "fragment",
        "auto",
    );
    let underwater=module("hdr point_sampling texture_array_sampling shadow water_refraction water_lighting underwater_scattering");
    for f in [
        "underwater_fragment",
        "underwater_visibility_fragment",
        "underwater_rays_fragment",
    ] {
        i.pair("underwater", &underwater, "underwater_vertex", f, "auto");
    }
}
fn particles(i: &mut Inventory) {
    coverage::include("dh2_particles");
    let m = Module::parse("particles", &shader_sources::particle_shader_source());
    let depth = "btttbtt/btttttssstttttstttstttttttttt";
    let mut lighting = vec!['-'; 159];
    for b in [
        100, 119, 120, 121, 123, 124, 126, 127, 129, 130, 131, 132, 133, 156, 158,
    ] {
        lighting[b] = 't';
    }
    for b in [122, 125, 128, 157] {
        lighting[b] = 's';
    }
    let colour = format!(
        "{depth}/{}tttttst/{}",
        "-".repeat(161),
        lighting.into_iter().collect::<String>()
    );
    for kind in [
        "default",
        "fire",
        "water",
        "liquid",
        "scrolling_water",
        "distortion",
        "dissolve",
        "add_liquid",
    ] {
        let max_light = if matches!(kind, "distortion" | "liquid" | "dissolve" | "add_liquid") {
            0
        } else {
            3
        };
        let max_water = if kind == "scrolling_water" { 3 } else { 0 };
        for light in 0..=max_light {
            for water in 0..=max_water {
                for phase in ["direct", "accumulation", "mask", "depth", "opaque"] {
                    let opaque = matches!(phase, "depth" | "opaque");
                    if opaque && !(kind == "liquid" || kind == "water") {
                        continue;
                    }
                    if kind == "distortion" && phase != "direct" {
                        continue;
                    }
                    let defs = [
                        ("particle_lighting_mode", light),
                        ("particle_distortion_mode", (kind == "distortion") as u32),
                        (
                            "particle_scrolling_water",
                            (kind == "scrolling_water") as u32,
                        ),
                        ("particle_liquid", (kind == "liquid") as u32),
                        ("particle_dissolve", (kind == "dissolve") as u32),
                        ("particle_add_liquid", (kind == "add_liquid") as u32),
                        ("particle_fire", (kind == "fire") as u32),
                        ("particle_water", (kind == "water") as u32),
                        ("particle_water_alpha_mask_spec", water & 1),
                        ("particle_water_mesh", water >> 1),
                        ("particle_masking", (phase == "mask") as u32),
                        ("particle_opaque", opaque as u32),
                    ];
                    let f = match phase {
                        "depth" => "particle_depth_fragment",
                        "accumulation" => "particle_accumulation_fragment",
                        _ if kind == "distortion" => "particle_distortion_fragment",
                        _ => "particle_fragment",
                    };
                    for strip in ["", "strip_"] {
                        let v = format!(
                            "particle_{strip}{}vertex",
                            if phase == "depth" { "depth_" } else { "" }
                        );
                        i.pipeline(
                            &format!("particle-{kind}-{phase}"),
                            &m,
                            &v,
                            &m,
                            f,
                            if phase == "depth" { depth } else { &colour },
                            &defs,
                        );
                    }
                }
            }
        }
    }
}
