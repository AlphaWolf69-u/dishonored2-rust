use super::*;



pub(super) fn shader_matches(app: &mut App) {
    shader_matches_variant(app, false);
    shader_matches_variant(app, true);
}

fn shader_matches_variant(app: &mut App, per_vertex: bool) {
    use bevy::render::{
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
    };
    let world = app.sub_app_mut(RenderApp).world_mut();
    let device = world.resource::<RenderDevice>();
    let queue = world.resource::<RenderQueue>();
    let fixture: Vec<Vec<f32>> = (if per_vertex {
        include_str!("../../../tests/fixtures/world_environment_reflection.txt")
    } else {
        include_str!("../../../tests/fixtures/environment_reflection.txt")
    })
        .lines()
        .filter(|l| !l.starts_with('#') && !l.is_empty())
        .map(|line| {
            line.split_whitespace()
                .map(|w| f32::from_bits(u32::from_str_radix(w, 16).unwrap()))
                .collect()
        })
        .collect();
    assert_eq!(fixture.len(), 64);
    let indirect = crate::rendering::bevy_backend::probe_weights::indirect_source(include_str!(
        "../../../assets/shaders/dh2_indirect.wgsl"
    ))
    .replace("#define_import_path dh2_indirect", "")
    .replace("#{MATERIAL_BIND_GROUP}", "0");
    let reflection = include_str!("../../../assets/shaders/dh2_reflection.wgsl")
        .lines()
        .filter(|line| {
            !line.starts_with('#')
                && !line.contains("binding(156)")
                && !line.contains("binding(157)")
                && !line.contains("binding(159)")
                && !line.contains("binding(160)")
        })
        .collect::<Vec<_>>()
        .join("\n")
        .replace("#{MATERIAL_BIND_GROUP}", "0")
        .replace(
            "textureSampleLevel(reflection_cubes,reflection_sampler,corrected.xyz,i32(index),mip).rgb",
            "reflection_sample(corrected.xyz,index,mip)",
        ).replace("textureSampleLevel(reflection_brdf_lookup,reflection_brdf_sampler,vec2(clamp(dot(V,N),0.0,1.0),roughness),0.0).rg","integrated_ward(dot(V,N),roughness)");
    let source = format!(
        "{indirect}\n{reflection}\n{}",
        r#"
fn reflection_sample(d:vec3<f32>,index:u32,mip:f32)->vec3<f32>{return abs(d)*(1.0+f32(index)*0.1)+mip*0.2;}
@group(0) @binding(159)var<storage,read_write> result:array<vec4<f32>>;
@group(0) @binding(160)var<storage,read> inputs:array<vec4<f32>>;
fn view_vector(p:vec3<f32>)->vec3<f32>{return vec3(p.x,p.z,-p.y);}
@compute @workgroup_size(1) fn main(@builtin(global_invocation_id) tid:vec3<u32>){
let id=tid.x;let at=id*7u;let p=inputs[at];let n=inputs[at+1u];let v=inputs[at+2u];let f0=inputs[at+3u].xyz;
let r=n.w*n.w;
result[id*3u]=vec4(integrated_ward(dot(v.xyz,n.xyz),r),0.0,0.0);
let packed=u32(v.w);let ids=vec3(packed&1023u,(packed>>10u)&1023u,(packed>>20u)&1023u);
let x=f32(id%5u)*0.25;let y=f32((id/5u)%5u)*0.25*(1.0-x);let bary=vec3(x,y,1.0-x-y);
result[id*3u+1u]=vec4(reflected_light(select(id,0x80000000u,PER_VERTEX),view_vector(p.xyz),view_vector(n.xyz),view_vector(v.xyz),n.w,f0,false,vec4(vec3<f32>(ids)*bary,p.w),bary.xy),0.0);
result[id*3u+2u]=reflection_direction(p.xyz,normalize(mix(reflect(-v.xyz,n.xyz),n.xyz,r)),select(packed,ids.x,PER_VERTEX));
}
"#.replace("PER_VERTEX", if per_vertex {"true"} else {"false"})
    );
    let module = device.create_and_validate_shader_module(ShaderModuleDescriptor {
        label: Some("installed HQ reflection math"),
        source: ShaderSource::Wgsl(source.into()),
    });
    let pipeline = device
        .wgpu_device()
        .create_compute_pipeline(&RawComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &module,
            entry_point: Some("main"),
            compilation_options: default(),
            cache: None,
        });
    let mut records = vec![0f32; 64 * 9 * 4];
    for (id, input) in fixture.iter().enumerate() {
        records[id * 36 + 3] = input[11];
        records[id * 36 + 7] = input[3];
    }
    let bytes = records
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<_>>();
    let sh = device.create_buffer_with_data(&BufferInitDescriptor {
        label: None,
        contents: &bytes,
        usage: BufferUsages::STORAGE,
    });
    let mut words = vec![4u32, 0, 0, 0];
    for index in 0..4 {
        for plane in 0..6 {
            let mut n = [0.; 3];
            n[plane / 2] = if plane % 2 == 0 { -1. } else { 1. };
            words.extend(crate::rendering::environment_reflection::pack_plane(
                n,
                3. + plane as f32 * 0.5 + index as f32,
            ));
        }
        words.extend(
            [
                index as f32 * 0.25,
                -(index as f32) * 0.5,
                index as f32 * 0.125,
                0.,
            ]
            .map(f32::to_bits),
        );
    }
    let bytes = words
        .into_iter()
        .flat_map(u32::to_le_bytes)
        .collect::<Vec<_>>();
    let planes = device.create_buffer_with_data(&BufferInitDescriptor {
        label: None,
        contents: &bytes,
        usage: BufferUsages::STORAGE,
    });
    let bytes = fixture
        .iter()
        .flatten()
        .flat_map(|v| v.to_le_bytes())
        .collect::<Vec<_>>();
    let inputs = device.create_buffer_with_data(&BufferInitDescriptor {
        label: None,
        contents: &bytes,
        usage: BufferUsages::STORAGE,
    });
    let size = 64 * 3 * 16;
    let output = device.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage: BufferUsages::STORAGE | BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let readback = device.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let bind = device
        .wgpu_device()
        .create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 100,
                    resource: sh.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 158,
                    resource: planes.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 159,
                    resource: output.as_entire_binding(),
                },
                BindGroupEntry {
                    binding: 160,
                    resource: inputs.as_entire_binding(),
                },
            ],
        });
    let mut encoder = device.create_command_encoder(&CommandEncoderDescriptor { label: None });
    {
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: None,
            timestamp_writes: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &bind, &[]);
        pass.dispatch_workgroups(64, 1, 1);
    }
    encoder.copy_buffer_to_buffer(&output, 0, &readback, 0, size);
    let submission = queue.submit([encoder.finish()]);
    let (tx, rx) = std::sync::mpsc::channel();
    readback.slice(..).map_async(MapMode::Read, move |r| {
        tx.send(r).unwrap();
    });
    device
        .poll(PollType::Wait {
            submission_index: Some(submission),
            timeout: Some(std::time::Duration::from_secs(10)),
        })
        .unwrap();
    rx.recv_timeout(std::time::Duration::from_secs(10))
        .unwrap()
        .unwrap();
    let bytes = readback.slice(..).get_mapped_range();
    let actual = bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect::<Vec<_>>();
    drop(bytes);
    readback.unmap();
    for (id, input) in fixture.iter().enumerate() {
        for i in (8..12).chain(0..8) {
            let expected = input[16 + i];
            let actual = actual[id * 12 + i];
            assert!(
                actual.is_finite() && (actual - expected).abs() <= 5e-4 * expected.abs().max(1.),
                "reflection case{id} lane{i}: {actual} != {expected}"
            );
        }
    }
}
