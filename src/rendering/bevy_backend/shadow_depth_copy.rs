//! Native32db10's cropped/rescaled depthCopy draw. WGPU texture copies cannot
//! replace this path: the native shader transports an authored source region
//! to the current destination viewport and can merge with LESS_EQUAL depth.
use bevy::render::{render_resource::*, renderer::RenderDevice};

use crate::shadow_pipeline::{depth_stencil_gpu, ShadowDepthArray};

pub struct ShadowDepthCopy {
    pipeline: RenderPipeline,
    sampler: Sampler,
    format: TextureFormat,
}

/// Native32db10 overrides, retaining the actual depthCopy RPD's other bits.
pub fn copy_draw_state(
    mut source: crate::render_state::RenderState,
    merge: bool,
) -> crate::render_state::RenderState {
    source[0] &= 0xfe1f_ffff;
    source[5] = (source[5] & 0xfcff_fff8) | (if merge { 3 } else { 7 }) | 8;
    source
}

impl ShadowDepthCopy {
    pub fn new(
        device: &RenderDevice,
        format: TextureFormat,
        source: crate::render_state::RenderState,
        merge: bool,
    ) -> Result<Self, String> {
        let state = copy_draw_state(source, merge);
        let raster = crate::render_state::raster_state(&state);
        if raster.cull_mode != 1
            || raster.fill_mode != 3
            || raster.antialiased_line
            || raster.multisample
            || !raster.depth_clip
        {
            return Err(
                "depthCopy raster state requires unsupported nonstandard fullscreen behavior"
                    .into(),
            );
        }
        let depth = depth_stencil_gpu(&state, format)?;
        let shader = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("depthCopy cropped array draw"),
            source: ShaderSource::Wgsl(
                include_str!(concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/assets/shaders/dh2_shadow_depth_copy.wgsl"
                ))
                .into(),
            ),
        });
        let pipeline = crate::rendering::bevy_backend::pipeline_preparation::render(
            device,
            &RawRenderPipelineDescriptor {
                label: Some("depthCopy viewport transfer"),
                layout: None,
                vertex: RawVertexState {
                    module: &shader,
                    entry_point: Some("vertex"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(RawFragmentState {
                    module: &shader,
                    entry_point: Some("fragment"),
                    compilation_options: Default::default(),
                    targets: &[],
                }),
                primitive: PrimitiveState {
                    front_face: if raster.front_counter_clockwise {
                        FrontFace::Ccw
                    } else {
                        FrontFace::Cw
                    },
                    cull_mode: None,
                    ..Default::default()
                },
                depth_stencil: Some(depth),
                multisample: MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            },
        );
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("depthCopy POINT sampler"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            address_mode_w: AddressMode::ClampToEdge,
            min_filter: FilterMode::Nearest,
            mag_filter: FilterMode::Nearest,
            mipmap_filter: MipmapFilterMode::Nearest,
            lod_max_clamp: 13.0,
            ..Default::default()
        });
        Ok(Self {
            pipeline,
            sampler,
            format,
        })
    }

    pub fn copy(
        &self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        source: &ShadowDepthArray,
        source_layer: u32,
        source_rect: [i32; 4],
        destination: &ShadowDepthArray,
        destination_layer: u32,
        destination_rect: [i32; 4],
    ) -> Result<(), String> {
        let validate = |target: &ShadowDepthArray, layer, rect: [i32; 4]| {
            layer < target.size.depth_or_array_layers
                && rect[0] >= 0
                && rect[1] >= 0
                && rect[2] >= rect[0]
                && rect[3] >= rect[1]
                && rect[2] < (target.size.width as i32)
                && rect[3] < (target.size.height as i32)
        };
        if source.texture.id() == destination.texture.id()
            || destination.texture.format() != self.format
            || !validate(source, source_layer, source_rect)
            || !validate(destination, destination_layer, destination_rect)
        {
            return Err(
                "depthCopy source/destination region is invalid or aliases its attachment".into(),
            );
        }
        let mut bytes = Vec::with_capacity(32);
        for value in [
            (source_rect[2] - source_rect[0] + 1) as f32 / source.size.width as f32,
            (source_rect[3] - source_rect[1] + 1) as f32 / source.size.height as f32,
            source_rect[0] as f32 / source.size.width as f32,
            source_rect[1] as f32 / source.size.height as f32,
        ] {
            bytes.extend(value.to_le_bytes());
        }
        bytes.extend(source_layer.to_le_bytes());
        bytes.extend([0u8; 12]);
        let constants = device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("depthCopy source crop/slice"),
            contents: &bytes,
            usage: BufferUsages::UNIFORM,
        });
        let group = device
            .wgpu_device()
            .create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &self.pipeline.get_bind_group_layout(0),
                entries: &[
                    BindGroupEntry {
                        binding: 0,
                        resource: constants.as_entire_binding(),
                    },
                    BindGroupEntry {
                        binding: 1,
                        resource: BindingResource::TextureView(&source.sampled),
                    },
                    BindGroupEntry {
                        binding: 2,
                        resource: BindingResource::Sampler(&self.sampler),
                    },
                ],
            });
        let has_stencil = self.format.has_stencil_aspect();
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("depthCopy rectangle"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &destination.layers[destination_layer as usize],
                depth_ops: Some(Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: has_stencil.then_some(Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
            }),
            ..Default::default()
        });
        let [x, y, x1, y1] = destination_rect;
        let (width, height) = ((x1 - x + 1) as u32, (y1 - y + 1) as u32);
        pass.set_viewport(x as f32, y as f32, width as f32, height as f32, 0.0, 1.0);
        pass.set_scissor_rect(x as u32, y as u32, width, height);
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.set_stencil_reference(0);
        pass.draw(0..3, 0..1);
        Ok(())
    }
}
