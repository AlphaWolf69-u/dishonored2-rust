//! Source composition shared by the CPU shader builder and the renderer.

// The pipeline arrays and the offline inventory use the same index order.
// The filter index is gaussian + 2 * god_rays. The sun mask index is
// 0 for disabled scattering, 1 for scattering and 2 for shadowed scattering.
pub const FOG_FILTER: [[(&str, u32); 2]; 4] = [
    [("FOG_GAUSSIAN", 0), ("FOG_GODRAYS", 0)],
    [("FOG_GAUSSIAN", 1), ("FOG_GODRAYS", 0)],
    [("FOG_GAUSSIAN", 0), ("FOG_GODRAYS", 1)],
    [("FOG_GAUSSIAN", 1), ("FOG_GODRAYS", 1)],
];
pub const SUN_MASK: [[(&str, u32); 2]; 3] = [
    [("SUN_SCATTERING", 0), ("SUN_SHADOWING", 0)],
    [("SUN_SCATTERING", 1), ("SUN_SHADOWING", 0)],
    [("SUN_SCATTERING", 1), ("SUN_SHADOWING", 1)],
];

pub const RAY_TURBULENCE: [[(&str, u32); 1]; 2] =
    [[("RAY_TURBULENCE", 0)], [("RAY_TURBULENCE", 1)]];

/// The FX colour pass shader: shared lighting and fog modules with the
/// particle programs.
pub fn particle_shader_source() -> String {
    let fog = include_str!("../../../assets/shaders/dh2_fog_material.wgsl")
        .lines()
        .filter(|line| !line.trim_start().starts_with("#import"))
        .collect::<Vec<_>>()
        .join("\n")
        .replace("@group(#{MATERIAL_BIND_GROUP})", "@group(2)");
    // Directives are stripped; only the particle-surface instancing branch
    // (never defined for the FX pass) is removed with its body.
    let shared_source = |source: &str| {
        let mut instanced = None;
        source
            .lines()
            .filter(|line| {
                let directive = line.trim_start();
                match (directive, instanced) {
                    ("#ifdef DH2_PARTICLE_INSTANCES", _) => instanced = Some(true),
                    ("#else", Some(true)) => instanced = Some(false),
                    ("#endif", Some(_)) => instanced = None,
                    _ => return instanced != Some(true) && !directive.starts_with('#'),
                }
                false
            })
            .collect::<Vec<_>>()
            .join("\n")
    };
    let lighting_source = [
        include_str!("../../../assets/shaders/dh2_probe_weights.wgsl").to_owned(),
        shared_source(include_str!("../../../assets/shaders/dh2_shadow.wgsl")),
        shared_source(include_str!("../../../assets/shaders/dh2_tlf_list.wgsl")),
        shared_source(include_str!(
            "../../../assets/shaders/dh2_light_scattering.wgsl"
        )),
        shared_source(include_str!("../../../assets/shaders/dh2_indirect.wgsl")),
        shared_source(include_str!("../../../assets/shaders/dh2_reflection.wgsl")),
        shared_source(include_str!("../../../assets/shaders/dh2_fresnel.wgsl")),
        shared_source(include_str!("../../../assets/shaders/dh2_ward.wgsl")),
        shared_source(include_str!("../../../assets/shaders/dh2_oit.wgsl")),
        include_str!("../../../assets/shaders/dh2_area_light.wgsl").to_owned(),
        shared_source(include_str!(
            "../../../assets/shaders/dh2_parallel_receiver.wgsl"
        )),
        shared_source(include_str!(
            "../../../assets/shaders/dh2_local_receiver.wgsl"
        )),
        include_str!("../../../assets/shaders/dh2_particle_lighting.wgsl").to_owned(),
    ]
    .join("\n")
    .replace("@group(#{MATERIAL_BIND_GROUP})", "@group(3)");
    format!(
        "{lighting_source}\n{}\n{}\n{}\n{fog}",
        include_str!("../../../assets/shaders/dh2_fog_math.wgsl"),
        include_str!("../../../assets/shaders/dh2_fog_alpha.wgsl"),
        include_str!("../../../assets/shaders/dh2_particles.wgsl")
    )
}

pub fn fog_capture(stencil: bool, radiance: bool) -> String {
    let mut shader = SHADER.to_owned();
    let tail = "i-=sizes.shadow_width*sizes.shadow_height;output[index]=parallel[i];";
    let mut extra = "i-=sizes.shadow_width*sizes.shadow_height;let parallel_count=arrayLength(&parallel);if i<parallel_count {output[index]=parallel[i];return;}i-=parallel_count;".to_owned();
    if stencil {
        shader.push_str("\n@group(0) @binding(6) var water_stencil:texture_2d<u32>;\n");
        extra.push_str("let sw=textureDimensions(water_stencil);let sn=sw.x*sw.y;if i<sn {output[index]=textureLoad(water_stencil,vec2<i32>(vec2(i%sw.x,i/sw.x)),0).x;return;}i-=sn;");
    }
    if radiance {
        shader.push_str("\n@group(0) @binding(7) var fog_radiance:texture_2d<f32>;\n");
        extra.push_str("let rw=textureDimensions(fog_radiance);let pixel=i/4u;output[index]=bitcast<u32>(textureLoad(fog_radiance,vec2<i32>(vec2(pixel%rw.x,pixel/rw.x)),0)[i%4u]);");
    }
    shader.replace(tail, &extra)
}

const SHADER: &str = r#"
struct Sizes { full:vec2<u32>, atlas:vec2<u32>, layers:u32, shadow_width:u32, shadow_height:u32, total:u32, }
@group(0) @binding(0) var<uniform> sizes:Sizes;
@group(0) @binding(1) var depth:texture_depth_2d;
@group(0) @binding(2) var atlas:texture_depth_2d_array;
@group(0) @binding(3) var shadow:texture_2d<f32>;
@group(0) @binding(4) var<storage,read> parallel:array<u32>;
@group(0) @binding(5) var<storage,read_write> output:array<u32>;
@compute @workgroup_size(64) fn capture(@builtin(global_invocation_id) id:vec3<u32>) {
    let index=id.x+id.y*16384u;
    if index>=sizes.total {return;}
    var i=index;
    let n=sizes.full.x*sizes.full.y;
    if i<n {output[index]=bitcast<u32>(textureLoad(depth,vec2<i32>(vec2<u32>(i%sizes.full.x,i/sizes.full.x)),0));return;}
    i-=n;let area=sizes.atlas.x*sizes.atlas.y;
    if i<area*sizes.layers {output[index]=bitcast<u32>(textureLoad(atlas,vec2<i32>(vec2<u32>(i%sizes.atlas.x,(i/sizes.atlas.x)%sizes.atlas.y)),i32(i/area),0));return;}
    i-=area*sizes.layers;
    if i<sizes.shadow_width*sizes.shadow_height {output[index]=bitcast<u32>(textureLoad(shadow,vec2<i32>(vec2<u32>(i%sizes.shadow_width,i/sizes.shadow_width)),0).x);return;}
    i-=sizes.shadow_width*sizes.shadow_height;output[index]=parallel[i];
}
"#;

pub fn camera_alpha(source: &str, host: bool) -> String {
    if host {
        let source = source.replace("return vec4(colour,alpha);", "return vec4(colour * alpha_host.x * select(1.0, alpha_adaptation[0].x * alpha_host.y, alpha_host.z != 0.0),alpha);");
        format!("@group(0) @binding(5) var<uniform> alpha_host:vec4<f32>;\n@group(0) @binding(6) var<storage,read> alpha_adaptation:array<vec4<f32>>;\n{source}")
    } else {
        source.to_owned()
    }
}

pub fn camera_combine(source: &str, hardware: bool) -> String {
    if hardware {
        source
            .replace(
                "var camera_depth:texture_2d<f32>;",
                "var camera_depth:texture_depth_2d;",
            )
            .replace(
                "point_clamp_sample(camera_depth,uv).x",
                "point_clamp_depth(camera_depth,uv)",
            )
    } else {
        source.to_owned()
    }
}

pub const FOG_DEPTH: &str = r#"
@group(0) @binding(0) var source:texture_depth_2d;
@vertex fn vertex(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    let uv=vec2<f32>(f32((i<<1u)&2u),f32(i&2u));
    return vec4(uv*2.0-1.0,0.0,1.0);
}
@fragment fn fragment(@builtin(position) p:vec4<f32>)->@builtin(frag_depth) f32 {
    return textureLoad(source,vec2<i32>(p.xy),0);
}
"#;
