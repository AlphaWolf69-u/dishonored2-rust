use super::*;
fn read(name: &str) -> String {
    let (owner, file) = name.split_once('/').unwrap();
    let path = if owner == "ui" {
        format!("shader_build/ui/{file}.wgsl")
    } else if owner == "post" {
        format!("shader_build/effect_stack/{file}.wgsl")
    } else {
        format!("vendor/bevy_{owner}-0.19.1/src/{file}.wgsl")
    };
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}
pub(super) fn register(i: &mut Inventory, lib: &mut Library) {
    let mut draw = Module::parse(
        "draw",
        include_str!("../vendor/wgpu-core-29.0.4/src/indirect_validation/validate_draw.wgsl"),
    );
    draw.trusted = true;
    for first in 0..=1 {
        i.pipeline(
            "validate_draw",
            &draw,
            "main",
            &draw,
            "",
            "+t/T/u",
            &[
                ("supports_indirect_first_instance", first),
                ("write_d3d12_special_constants", 1),
            ],
        );
    }
    let dispatch = include_str!("../vendor/wgpu-core-29.0.4/src/indirect_validation/dispatch.rs")
        .split_once("let src = format!(")
        .unwrap()
        .1
        .split('"')
        .nth(1)
        .unwrap()
        .replace("{{", "{")
        .replace("}}", "}")
        .replace("{max_compute_workgroups_per_dimension}", "65535");
    let mut dispatch = Module::parse("dispatch", &dispatch);
    dispatch.trusted = true;
    i.pair("validate_dispatch", &dispatch, "main", "", "+u/T");
    // The loading screen, fade, text and optional frame capture use
    // Bevy's own render passes, independent of the level's scene graph.
    for (name, flags, vertex, fragment, layout) in [
        (
            "render/view/window/screenshot",
            "",
            "vs_main",
            "fs_main",
            "t",
        ),
        ("ui/ui", "", "vertex", "fragment", "d/ts"),
        ("ui/ui", "ANTI_ALIAS", "vertex", "fragment", "d/ts"),
    ] {
        let module = lib.compose(name, &read(name), flags);
        i.pair(
            &format!("{name} {flags}"),
            &module,
            vertex,
            fragment,
            layout,
        );
    }
    let fullscreen = lib.compose(
        "core_pipeline/fullscreen_vertex_shader/fullscreen",
        &read("core_pipeline/fullscreen_vertex_shader/fullscreen"),
        "",
    );
    for (name, flags, ep, layout) in [
        ("core_pipeline/blit/blit", "", "fs_main", "ts"),
        (
            "core_pipeline/deferred/copy_deferred_lighting_id",
            "",
            "fragment",
            "t",
        ),
        ("post/post_process", "", "fragment_main", "tstddd"),
        (
            "core_pipeline/tonemapping/tonemapping",
            "TONEMAP_METHOD_NONE DEBAND_DITHER",
            "fragment",
            "dtsts",
        ),
        (
            "core_pipeline/tonemapping/tonemapping",
            "TONEMAP_METHOD_NONE",
            "fragment",
            "dtsts",
        ),
        (
            "core_pipeline/tonemapping/tonemapping",
            "TONEMAP_METHOD_TONY_MC_MAPFACE DEBAND_DITHER",
            "fragment",
            "dtsts",
        ),
    ] {
        let fs = lib.compose(name, &read(name), flags);
        i.pipeline(
            &format!("{name} {flags}"),
            &fullscreen,
            "fullscreen_vertex_shader",
            &fs,
            ep,
            layout,
            &[],
        );
    }
    let cluster = read("pbr/cluster/cluster_raster");
    for (phase, layout) in [("COUNT_PASS", "tutdtddu"), ("POPULATE_PASS", "tutdtddtu")] {
        let vs = lib.compose(
            "pbr/cluster/cluster_raster",
            &cluster,
            &format!("VERTEX_SHADER {phase}"),
        );
        let fs = lib.compose("pbr/cluster/cluster_raster", &cluster, phase);
        i.pipeline(phase, &vs, "vertex_main", &fs, "fragment_main", layout, &[]);
    }
    let mut compute = |name: &str, entry: &str, defs: &str, layout: &str| {
        let text = read(name).replace("##TEXTURE_FORMAT##", "rgba16float");
        let m = lib.compose(name, &text, defs);
        let mut opts = layout_options(layout, true);
        opts.zero_initialize_workgroup_memory = name.contains("/cluster/");
        let id = i.add(m.lower(entry, None, &opts, &[]));
        i.rows
            .insert(format!("{name}|{entry}||{layout}|{defs}|{id}|"));
    };
    for (name, ep, layout) in [
        ("pbr/render/mesh_preprocess", "main", "d--tttu"),
        ("pbr/render/unpack_bins", "main", "btut"),
        ("pbr/render/reset_indirect_batch_sets", "main", "u"),
        (
            "render/render_resource/sparse_buffer_update",
            "main",
            "uttb",
        ),
        (
            "pbr/cluster/cluster_allocate",
            "allocate_local_main",
            "uduu",
        ),
        (
            "pbr/cluster/cluster_allocate",
            "allocate_global_main",
            "uduu",
        ),
        ("pbr/cluster/cluster_z_slice", "z_slice_main", "uutdtdd"),
        ("pbr/light_probe/copy", "copy", "tu"),
        ("pbr/atmosphere/transmittance_lut", "main", "dd---tts-----u"),
        (
            "pbr/atmosphere/multiscattering_lut",
            "main",
            "dd---ttst---su",
        ),
        ("pbr/atmosphere/sky_view_lut", "main", "dddddttstt--su"),
        ("pbr/atmosphere/aerial_view_lut", "main", "dd-ddttstt--su"),
        ("pbr/atmosphere/environment", "main", "ddddd---ttttsu"),
    ] {
        compute(name, ep, "", layout);
    }
    for (phase, layout) in [
        ("", "d--tttututt"),
        ("OCCLUSION_CULLING EARLY_PHASE", "+d-btttututttuu"),
        ("OCCLUSION_CULLING LATE_PHASE", "+d-btttututtt-t"),
    ] {
        compute(
            "pbr/render/mesh_preprocess",
            "main",
            &format!("WRITE_INDIRECT_PARAMETERS_METADATA INDIRECT FRUSTUM_CULLING {phase}"),
            layout,
        );
    }
    for indexed in ["", "INDEXED"] {
        for count in ["", "MULTI_DRAW_INDIRECT_COUNT_SUPPORTED"] {
            for phase in ["EARLY_PHASE", "LATE_PHASE", "MAIN_PHASE"] {
                compute(
                    "pbr/render/build_indirect_params",
                    "main",
                    &format!("{indexed} {count} {phase}"),
                    "tttuu",
                );
            }
        }
    }
    for format in ["", "USE_R16FLOAT"] {
        compute(
            "pbr/ssao/preprocess_depth",
            "preprocess_depth",
            format,
            "tuuuuu/ssd",
        );
        compute(
            "pbr/ssao/spatial_denoise",
            "spatial_denoise",
            format,
            "ttu/ssd",
        );
    }
    for blue in ["", "HAS_BLUE_NOISE"] {
        for ep in ["generate_radiance_map", "generate_irradiance_map"] {
            compute("pbr/light_probe/environment_filter", ep, blue, "tsubt");
        }
    }
    for ms in ["", "MULTISAMPLE"] {
        for ep in ["downsample_depth_first", "downsample_depth_second"] {
            compute(
                "core_pipeline/mip_generation/experimental/downsample_depth",
                ep,
                ms,
                "+tuuuuuuuuuuuus",
            );
        }
    }
    for sub in ["", "SUBGROUP_SUPPORT"] {
        for (ep, phase) in [
            ("downsample_first", "FIRST_PASS"),
            ("downsample_second", "SECOND_PASS"),
        ] {
            compute(
                "core_pipeline/mip_generation/downsample",
                ep,
                &format!("ARRAY_TEXTURE {sub} COMBINE_BIND_GROUP"),
                "sbtuuuuuuuuuuuu",
            );
            compute(
                "core_pipeline/mip_generation/downsample",
                ep,
                &format!("ARRAY_TEXTURE {sub} {phase}"),
                "sbtuuuuuu",
            );
        }
    }
}
