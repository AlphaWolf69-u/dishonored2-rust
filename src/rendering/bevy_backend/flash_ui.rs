//! Iggy UI composition: draws a Flash draw list over the display output,
//! after the post-processing set, as Iggy's GDraw draws over the backbuffer.
//! Colours are written in the display encoding the display pass produces.
//! Masks use a stencil attachment as GDraw D3D11 does: a batch's stencil
//! test bits must all be set (read mask = test, EQUAL 0xff), a mask batch
//! writes its set bits with REPLACE and no colour, a clear batch writes 0
//! (`FUN_1402e81b0`, `FUN_1402e7050`); every render starts cleared
//! (`FUN_1402e5b80`).
use std::sync::Arc;

use bevy::{
    core_pipeline::{Core3d, Core3dSystems},
    prelude::*,
    render::{
        extract_resource::{ExtractResource, ExtractResourcePlugin},
        render_resource::*,
        renderer::{RenderContext, RenderDevice, RenderQueue, ViewQuery},
        view::ViewTarget,
        RenderApp,
    },
};
use hashbrown::HashMap;

use crate::flash::{
    filter_passes::{blur_axis, blur_pixels, FilterRecord, TapPass},
    render::{Batch, DrawList, Layer, Texture as FillTexture, Vertex},
};
mod textures;
mod world_surfaces;
pub use world_surfaces::{
    FlashWorldAcknowledgement, FlashWorldFrame, FlashWorldFrames, FlashWorldKey,
};

pub const SHADER_SOURCE: &str = include_str!("../../../assets/shaders/dh2_flash.wgsl");
pub const FILTER_SHADER_SOURCE: &str =
    include_str!("../../../assets/shaders/dh2_flash_filters.wgsl");
pub const TRANSFER_SHADER_SOURCE: &str =
    include_str!("../../../assets/shaders/dh2_flash_transfer.wgsl");

/// GDraw's render target and texture format (`FUN_1402e2c00`: 0x1c, BC1 and
/// BC7 UNORM): the UI is drawn and blended in gamma space.
const UI_FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

pub use crate::flash::bitmap_resources::Image;
use crate::flash::bitmap_resources::MovieBitmaps;

/// One frame of UI to draw. `generation` identifies the player whose
/// library bitmaps `images` holds.
#[derive(Clone)]
pub struct FlashFrame {
    pub list: Arc<DrawList>,
    pub images: Arc<MovieBitmaps>,
    pub game_images: Arc<HashMap<String, Handle<bevy::prelude::Image>>>,
    pub generation: u64,
    /// Distinct for every built list (the vertices are uploaded once).
    pub serial: u64,
}

#[derive(Resource, Clone, Default, ExtractResource)]
pub struct FlashUiFrame(pub Option<FlashFrame>);

pub struct FlashUiPlugin;

impl Plugin for FlashUiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<FlashUiFrame>()
            .init_resource::<FlashWorldFrames>()
            .add_plugins((
                ExtractResourcePlugin::<FlashUiFrame>::default(),
                ExtractResourcePlugin::<FlashWorldFrames>::default(),
            ));
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render
                .init_resource::<FlashUiGpu>()
                .add_systems(
                    bevy::render::Render,
                    world_surfaces::synchronize
                        .in_set(bevy::render::RenderSystems::PrepareResources),
                )
                .add_systems(
                    Core3d,
                    world_surfaces::render
                        .before(Core3dSystems::Prepass)
                        .before(Core3dSystems::MainPass),
                )
                .add_systems(
                    Core3d,
                    render_flash_ui
                        .after(Core3dSystems::PostProcess)
                        .after(bevy::ui_render::render_pass::ui_pass)
                        .before(bevy::core_pipeline::upscaling::upscaling),
                );
        }
    }
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum TextureKey {
    White,
    /// Identity of the shared immutable image, kept unique by its live movie
    /// map leases until this cache entry is retired.
    Bitmap(usize),
    Ramp(Vec<u8>),
    /// A glyph cache page by (id, version).
    Glyphs(u64, u64),
}

enum FillImage<'a> {
    Cached(TextureKey),
    Registered(&'a TextureView),
}

/// Layer and filter render targets kept between frames, by size and format.
#[derive(Default)]
struct TargetPool {
    free: HashMap<(i32, i32, TextureFormat), Vec<(Texture, TextureView)>>,
}

/// Targets kept unused at most (sizes change as layers animate).
const POOL_LIMIT: usize = 32;

/// One canonical renderer/cache shared by display and world movies.
#[derive(Default, Resource)]
struct FlashUiGpu {
    common: FlashCommonGpu,
    screen: MovieGpu,
    worlds: HashMap<FlashWorldKey, world_surfaces::WorldGpu>,
}

#[derive(Default)]
struct FlashCommonGpu {
    targets: std::sync::Mutex<TargetPool>,
    programs: Option<Programs>,
    transfer: Option<TransferPrograms>,
    textures: textures::UiTextures,
    stage_submissions: u64,
    stage_uploads: u64,
}

/// Mutable buffers and mask/canvas attachments belong to one movie. Sharing
/// these across simultaneously encoded movies would overwrite queued draws.
#[derive(Default)]
struct MovieGpu {
    movie: Option<u64>,
    uploaded: Option<(u64, u64)>,
    canvas: Option<(Texture, TextureView, (u32, u32))>,
    vertices: Option<(Buffer, u64)>,
    stage: Option<Buffer>,
    stage_value: Option<[u32; 2]>,
    stencil: Option<(Texture, TextureView, (u32, u32))>,
}

impl Drop for FlashCommonGpu {
    fn drop(&mut self) {
        if self.textures.tracing() {
            eprintln!(
                "MEMORY UI stage uploads: submissions={} uploads={} upload_bytes={}",
                self.stage_submissions,
                self.stage_uploads,
                self.stage_uploads * 16
            );
        }
    }
}

/// What selects a pipeline: additive blend, stencil test, set and clear bits.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct PipelineKey {
    add: bool,
    test: u8,
    set: u8,
    clear: u8,
}

const STENCIL_FORMAT: TextureFormat = TextureFormat::Stencil8;

/// The filter passes' pipelines (tap blur and colour matrix).
struct FilterPrograms {
    layout: BindGroupLayout,
    blur: RenderPipeline,
    matrix: RenderPipeline,
    sampler: Sampler,
}

/// The filter shader's uniform block (`Pass` in dh2_flash_filters.wgsl).
const PASS_BYTES: u64 = 64 + 18 * 16 + 5 * 16;

impl FilterPrograms {
    fn new(device: &RenderDevice, format: TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(
            Some("flash filter"),
            &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::VERTEX_FRAGMENT,
                    count: None,
                    ty: BindingType::Buffer {
                        ty: BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: BufferSize::new(PASS_BYTES),
                    },
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    count: None,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                },
                BindGroupLayoutEntry {
                    binding: 2,
                    visibility: ShaderStages::FRAGMENT,
                    count: None,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                },
            ],
        );
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("flash filter"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("flash filter"),
            source: ShaderSource::Wgsl(FILTER_SHADER_SOURCE.into()),
        });
        let pipeline = |entry: &'static str| {
            crate::rendering::bevy_backend::pipeline_preparation::render(
                device,
                &RawRenderPipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&pipeline_layout),
                    vertex: RawVertexState {
                        module: &module,
                        entry_point: Some("filter_vertex"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(RawFragmentState {
                        module: &module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        targets: &[Some(ColorTargetState {
                            format,
                            blend: None,
                            write_mask: ColorWrites::ALL,
                        })],
                    }),
                    primitive: PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                },
            )
        };
        let sampler = device.create_sampler(&SamplerDescriptor {
            label: Some("flash filter"),
            address_mode_u: AddressMode::ClampToEdge,
            address_mode_v: AddressMode::ClampToEdge,
            min_filter: FilterMode::Linear,
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        FilterPrograms {
            layout,
            blur: pipeline("blur_fragment"),
            matrix: pipeline("matrix_fragment"),
            sampler,
        }
    }
}

/// Moves the display target's colour into the gamma-space canvas and back
/// (`dh2_flash_transfer.wgsl`).
struct TransferPrograms {
    display: TextureFormat,
    layout: BindGroupLayout,
    to_canvas: RenderPipeline,
    to_display: RenderPipeline,
}

impl TransferPrograms {
    fn new(device: &RenderDevice, display: TextureFormat) -> Self {
        let layout = device.create_bind_group_layout(
            Some("flash transfer"),
            &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::FRAGMENT,
                count: None,
                ty: BindingType::Texture {
                    sample_type: TextureSampleType::Float { filterable: false },
                    view_dimension: TextureViewDimension::D2,
                    multisampled: false,
                },
            }],
        );
        let pipeline_layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("flash transfer"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("flash transfer"),
            source: ShaderSource::Wgsl(TRANSFER_SHADER_SOURCE.into()),
        });
        let pipeline = |entry: &'static str, format: TextureFormat| {
            crate::rendering::bevy_backend::pipeline_preparation::render(
                device,
                &RawRenderPipelineDescriptor {
                    label: Some(entry),
                    layout: Some(&pipeline_layout),
                    vertex: RawVertexState {
                        module: &module,
                        entry_point: Some("transfer_vertex"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    fragment: Some(RawFragmentState {
                        module: &module,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        targets: &[Some(ColorTargetState {
                            format,
                            blend: None,
                            write_mask: ColorWrites::ALL,
                        })],
                    }),
                    primitive: PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: None,
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                },
            )
        };
        // An sRGB or floating-point view target holds linear colour that is
        // sRGB-encoded on output; only a plain UNORM target holds it as shown.
        let linear = !matches!(
            display,
            TextureFormat::Rgba8Unorm | TextureFormat::Bgra8Unorm
        );
        TransferPrograms {
            display,
            to_canvas: pipeline(
                if linear {
                    "encode_fragment"
                } else {
                    "copy_fragment"
                },
                UI_FORMAT,
            ),
            to_display: pipeline(
                if linear {
                    "decode_fragment"
                } else {
                    "copy_fragment"
                },
                display,
            ),
            layout,
        }
    }

    fn run(
        &self,
        device: &RenderDevice,
        encoder: &mut CommandEncoder,
        pipeline: &RenderPipeline,
        source: &TextureView,
        destination: &TextureView,
    ) {
        let group = device.create_bind_group(
            Some("flash transfer"),
            &self.layout,
            &BindGroupEntries::single(source),
        );
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("flash transfer"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

struct Programs {
    format: TextureFormat,
    filters: FilterPrograms,
    stage_layout: BindGroupLayout,
    texture_layout: BindGroupLayout,
    layout: PipelineLayout,
    module: ShaderModule,
    /// Created when first used (GDraw also caches its stencil states).
    pipelines: HashMap<PipelineKey, RenderPipeline>,
    /// Samplers by (repeat, smooth).
    samplers: [Sampler; 4],
}

fn vertex_layout() -> RawVertexBufferLayout<'static> {
    const ATTRIBUTES: [VertexAttribute; 6] = [
        VertexAttribute {
            format: VertexFormat::Float32x2,
            offset: 0,
            shader_location: 0,
        },
        VertexAttribute {
            format: VertexFormat::Float32x2,
            offset: 8,
            shader_location: 1,
        },
        VertexAttribute {
            format: VertexFormat::Float32x4,
            offset: 16,
            shader_location: 2,
        },
        VertexAttribute {
            format: VertexFormat::Float32x4,
            offset: 32,
            shader_location: 3,
        },
        VertexAttribute {
            format: VertexFormat::Float32x2,
            offset: 48,
            shader_location: 4,
        },
        VertexAttribute {
            format: VertexFormat::Float32,
            offset: 56,
            shader_location: 5,
        },
    ];
    RawVertexBufferLayout {
        array_stride: std::mem::size_of::<Vertex>() as u64,
        step_mode: VertexStepMode::Vertex,
        attributes: &ATTRIBUTES,
    }
}

impl Programs {
    fn new(device: &RenderDevice, format: TextureFormat) -> Self {
        let stage_layout = device.create_bind_group_layout(
            Some("flash stage"),
            &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX,
                count: None,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: BufferSize::new(16),
                },
            }],
        );
        let texture_layout = device.create_bind_group_layout(
            Some("flash fill texture"),
            &[
                BindGroupLayoutEntry {
                    binding: 0,
                    visibility: ShaderStages::FRAGMENT,
                    count: None,
                    ty: BindingType::Texture {
                        sample_type: TextureSampleType::Float { filterable: true },
                        view_dimension: TextureViewDimension::D2,
                        multisampled: false,
                    },
                },
                BindGroupLayoutEntry {
                    binding: 1,
                    visibility: ShaderStages::FRAGMENT,
                    count: None,
                    ty: BindingType::Sampler(SamplerBindingType::Filtering),
                },
            ],
        );
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            label: Some("flash ui"),
            bind_group_layouts: &[Some(&stage_layout), Some(&texture_layout)],
            immediate_size: 0,
        });
        let module = device.create_and_validate_shader_module(ShaderModuleDescriptor {
            label: Some("flash ui"),
            source: ShaderSource::Wgsl(SHADER_SOURCE.into()),
        });
        let sampler = |repeat: bool, smooth: bool| {
            let address = if repeat {
                AddressMode::Repeat
            } else {
                AddressMode::ClampToEdge
            };
            let filter = if smooth {
                FilterMode::Linear
            } else {
                FilterMode::Nearest
            };
            device.create_sampler(&SamplerDescriptor {
                label: Some("flash fill"),
                address_mode_u: address,
                address_mode_v: address,
                // GDraw 1402dfd40: smooth=0x15 (all linear), otherwise
                // 0x10 (linear minification, point magnification/mips).
                min_filter: FilterMode::Linear,
                mag_filter: filter,
                mipmap_filter: if smooth {
                    MipmapFilterMode::Linear
                } else {
                    MipmapFilterMode::Nearest
                },
                ..Default::default()
            })
        };
        Programs {
            format,
            filters: FilterPrograms::new(device, format),
            stage_layout,
            texture_layout,
            layout,
            module,
            pipelines: HashMap::new(),
            samplers: [
                sampler(false, false),
                sampler(false, true),
                sampler(true, false),
                sampler(true, true),
            ],
        }
    }

    fn pipeline(&mut self, device: &RenderDevice, key: PipelineKey) -> &RenderPipeline {
        let (format, layout, module) = (self.format, &self.layout, &self.module);
        self.pipelines.entry(key).or_insert_with(|| {
            // GDraw's blend states (table at `+0xc30`, FUN_1402e0900): add is
            // ONE/ONE, normal ONE/INV_SRC_ALPHA, the same for alpha.
            let blend = if key.add {
                BlendState {
                    color: BlendComponent {
                        src_factor: BlendFactor::One,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                    alpha: BlendComponent {
                        src_factor: BlendFactor::One,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                }
            } else {
                BlendState::PREMULTIPLIED_ALPHA_BLENDING
            };
            // Mask and clear draws write no colour (the zeroed blend state).
            let write_mask = if key.set != 0 || key.clear != 0 {
                ColorWrites::empty()
            } else {
                ColorWrites::ALL
            };
            let face = StencilFaceState {
                compare: CompareFunction::Equal,
                fail_op: StencilOperation::Keep,
                depth_fail_op: StencilOperation::Keep,
                pass_op: StencilOperation::Replace,
            };
            let stencil = if key.clear != 0 {
                StencilState {
                    front: face,
                    back: face,
                    read_mask: 0,
                    write_mask: key.clear as u32,
                }
            } else if key.test != 0 || key.set != 0 {
                StencilState {
                    front: face,
                    back: face,
                    read_mask: key.test as u32,
                    write_mask: key.set as u32,
                }
            } else {
                StencilState::default()
            };
            crate::rendering::bevy_backend::pipeline_preparation::render(
                device,
                &RawRenderPipelineDescriptor {
                    label: Some("flash ui"),
                    layout: Some(layout),
                    vertex: RawVertexState {
                        module,
                        entry_point: Some("flash_vertex"),
                        compilation_options: Default::default(),
                        buffers: &[vertex_layout()],
                    },
                    fragment: Some(RawFragmentState {
                        module,
                        entry_point: Some("flash_fragment"),
                        compilation_options: Default::default(),
                        targets: &[Some(ColorTargetState {
                            format,
                            blend: Some(blend),
                            write_mask,
                        })],
                    }),
                    primitive: PrimitiveState {
                        cull_mode: None,
                        ..Default::default()
                    },
                    depth_stencil: Some(DepthStencilState {
                        format: STENCIL_FORMAT,
                        depth_write_enabled: None,
                        depth_compare: None,
                        stencil,
                        bias: Default::default(),
                    }),
                    multisample: Default::default(),
                    multiview_mask: None,
                    cache: None,
                },
            )
        })
    }
}

fn upload(
    device: &RenderDevice,
    queue: &RenderQueue,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> (Texture, TextureView) {
    upload_format(
        device,
        queue,
        width,
        height,
        TextureFormat::Rgba8Unorm,
        rgba,
    )
}

fn upload_format(
    device: &RenderDevice,
    queue: &RenderQueue,
    width: u32,
    height: u32,
    format: TextureFormat,
    pixels: &[u8],
) -> (Texture, TextureView) {
    upload_mips(device, queue, width, height, 1, format, pixels)
}

fn upload_mips(
    device: &RenderDevice,
    queue: &RenderQueue,
    width: u32,
    height: u32,
    mip_count: u32,
    format: TextureFormat,
    pixels: &[u8],
) -> (Texture, TextureView) {
    let texture = device.create_texture_with_data(
        queue,
        &TextureDescriptor {
            label: Some("flash bitmap"),
            size: Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: mip_count,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
            view_formats: &[],
        },
        TextureDataOrder::MipMajor,
        pixels,
    );
    let view = texture.create_view(&TextureViewDescriptor::default());
    (texture, view)
}

fn vertex_bytes(vertices: &[Vertex]) -> &[u8] {
    // SAFETY: `Vertex` is `repr(C)` and holds only `f32` arrays (no padding,
    // every bit pattern valid); the host and the GPU are little-endian.
    unsafe {
        std::slice::from_raw_parts(
            vertices.as_ptr().cast::<u8>(),
            std::mem::size_of_val(vertices),
        )
    }
}

fn render_flash_ui(
    frame: Res<FlashUiFrame>,
    device: Res<RenderDevice>,
    queue: Res<RenderQueue>,
    mut gpu: ResMut<FlashUiGpu>,
    images: Res<bevy::render::render_asset::RenderAssets<bevy::render::texture::GpuImage>>,
    mut context: RenderContext,
    view: ViewQuery<&ViewTarget>,
) {
    let FlashUiGpu { common, screen, .. } = &mut *gpu;
    let Some(frame) = &frame.0 else {
        let before = common.textures.len();
        common.textures.retire_unowned(&[]);
        if screen.movie.take().is_some() {
            screen.uploaded = None;
            // Hidden movies and world-surface frames retain their real leases.
            common.textures.begin_frame();
            common.textures.trim();
            common.textures.report("closed");
            if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
                println!(
                    "MEMORY UI closed: released_textures={} retained_shared={}",
                    before - common.textures.len(),
                    common.textures.len()
                );
            }
        }
        return;
    };
    let target = view.into_inner();
    render_frame(
        frame,
        &device,
        &queue,
        common,
        screen,
        &images,
        context.command_encoder(),
        target.main_texture().size(),
        target.main_texture_view(),
        Some(target.main_texture_format()),
    );
}

/// One GDraw implementation for display composition and 4b0bc0's world target.
/// The latter writes a raw UNORM view (31a600) of an SRGB-sampled image and
/// has no display transfer pass.
fn render_frame(
    frame: &FlashFrame,
    device: &RenderDevice,
    queue: &RenderQueue,
    gpu: &mut FlashCommonGpu,
    state: &mut MovieGpu,
    images: &bevy::render::render_asset::RenderAssets<bevy::render::texture::GpuImage>,
    encoder: &mut CommandEncoder,
    size: Extent3d,
    destination: &TextureView,
    display: Option<TextureFormat>,
) -> bool {
    gpu.textures.begin_frame();
    // Vertex data is movie-specific. Bitmap and glyph ownership is tracked
    // independently, since another still-live movie may use the same image.
    if state
        .movie
        .is_some_and(|generation| generation != frame.generation)
    {
        state.uploaded = None;
    }
    state.movie = Some(frame.generation);
    if frame.list.batches.is_empty() {
        gpu.textures.retire_unowned(&frame.list.glyph_pages);
        gpu.textures.trim();
        if display.is_none() {
            clear_world_target(encoder, destination);
            return true;
        }
        return false;
    }
    let format = UI_FORMAT;
    if gpu.programs.is_none() {
        gpu.programs = Some(Programs::new(&device, format));
    }
    if let Some(display) = display {
        if gpu.transfer.as_ref().is_none_or(|t| t.display != display) {
            gpu.transfer = Some(TransferPrograms::new(&device, display));
        }
    }
    // Library bitmaps use shared immutable image identity; gradient ramps use content.
    let key_started = gpu.textures.tracing().then(std::time::Instant::now);
    let mut fills = Vec::with_capacity(frame.list.batches.len());
    for batch in &frame.list.batches {
        let key = match &batch.texture {
            FillTexture::White => TextureKey::White,
            FillTexture::Bitmap(c) => TextureKey::Bitmap(
                frame
                    .images
                    .get(c)
                    .map_or(0, |image| Arc::as_ptr(image) as usize),
            ),
            FillTexture::Game(name) => {
                let Some(image) = frame
                    .game_images
                    .get(name)
                    .and_then(|handle| images.get(handle.id()))
                else {
                    gpu.textures.retire_unowned(&frame.list.glyph_pages);
                    gpu.textures.trim();
                    return false; // Keep the movie covered until its image is prepared.
                };
                // 1410150f0 binds the named wrapper's image. The frame's
                // asset handle keeps this snapshot alive across scene replacement.
                fills.push(FillImage::Registered(&image.texture_view));
                continue;
            }
            FillTexture::Ramp(i) => TextureKey::Ramp(frame.list.ramps[*i].to_vec()),
            FillTexture::Glyphs(i) => TextureKey::Glyphs(
                frame.list.glyph_pages[*i].id,
                frame.list.glyph_pages[*i].version,
            ),
        };
        fills.push(FillImage::Cached(key));
    }
    if let Some(started) = key_started {
        gpu.textures.record_key_build(started.elapsed());
    }
    // The outgoing map may have died after this incoming movie acquired the
    // same image. Register its live lease before retiring obsolete owners.
    let track_started = gpu.textures.tracing().then(std::time::Instant::now);
    for (fill, batch) in fills.iter().zip(&frame.list.batches) {
        let FillImage::Cached(key) = fill else {
            continue;
        };
        if let FillTexture::Bitmap(character) = &batch.texture {
            if let Some(image) = frame.images.get(character) {
                gpu.textures.track_bitmap(key, &frame.images, image);
            }
        }
        if let TextureKey::Glyphs(id, version) = key {
            if let Some(page) = frame
                .list
                .glyph_pages
                .iter()
                .find(|p| p.id == *id && p.version == *version)
            {
                gpu.textures.track_glyph(key, page);
            }
        }
    }
    if let Some(started) = track_started {
        gpu.textures.record_owner_tracking(started.elapsed());
    }
    gpu.textures.retire_unowned(&frame.list.glyph_pages);
    for (fill, batch) in fills.iter().zip(&frame.list.batches) {
        let FillImage::Cached(key) = fill else {
            continue;
        };
        if gpu.textures.touch(key) {
            continue;
        }
        let uploaded = match key {
            TextureKey::White => upload(&device, &queue, 1, 1, &[255; 4]),
            TextureKey::Ramp(bytes) => upload(&device, &queue, 64, 1, bytes),
            TextureKey::Bitmap(identity) => match match &batch.texture {
                FillTexture::Bitmap(character) => frame.images.get(character),
                _ => None,
            } {
                Some(image) => {
                    if gpu.textures.tracing() {
                        eprintln!(
                            "MEMORY UI bitmap upload: image={identity:x} bytes={}",
                            image.bytes.len()
                        );
                    }
                    upload_mips(
                        &device,
                        &queue,
                        image.width,
                        image.height,
                        image.mip_count,
                        super::image_formats::gpu_image_format(image.format).remove_srgb_suffix(),
                        &image.bytes,
                    )
                }
                None => continue,
            },
            TextureKey::Glyphs(id, version) => match frame
                .list
                .glyph_pages
                .iter()
                .find(|p| p.id == *id && p.version == *version)
            {
                Some(page) => {
                    let started = std::time::Instant::now();
                    let uploaded = {
                        let previous = gpu.textures.keys().find(|key| matches!(key, TextureKey::Glyphs(previous_id, _) if previous_id == id)).cloned();
                        if let Some(TextureKey::Glyphs(_, old_version)) = previous {
                            let old_key = TextureKey::Glyphs(*id, old_version);
                            let texture = gpu.textures.remove(&old_key).unwrap();
                            // 14107b7e0 creates the page once; 14107b2d0 updates
                            // the bordered glyph rectangle through GDraw+a8.
                            // Queue writes stay ordered after previous frames.
                            let [x, y, right, bottom] = if old_version >= page.dirty_base {
                                page.dirty
                            } else {
                                [0, 0, page.width, page.height]
                            };
                            queue.write_texture(
                                TexelCopyTextureInfo {
                                    texture: &texture.0,
                                    mip_level: 0,
                                    origin: Origin3d { x, y, z: 0 },
                                    aspect: TextureAspect::All,
                                },
                                &page.coverage,
                                TexelCopyBufferLayout {
                                    offset: u64::from(y * page.width + x),
                                    bytes_per_row: Some(page.width),
                                    rows_per_image: Some(bottom - y),
                                },
                                Extent3d {
                                    width: right - x,
                                    height: bottom - y,
                                    depth_or_array_layers: 1,
                                },
                            );
                            if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
                                println!(
                                    "MEMORY glyph page update: bytes={} full_bytes={}",
                                    (right - x) * (bottom - y),
                                    page.coverage.len()
                                );
                            }
                            texture
                        } else {
                            if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
                                println!("MEMORY glyph page create: bytes={}", page.coverage.len());
                            }
                            upload_format(
                                &device,
                                &queue,
                                page.width,
                                page.height,
                                TextureFormat::R8Unorm,
                                &page.coverage,
                            )
                        }
                    };
                    if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
                        println!(
                            "PERF glyph page acquisition: cpu_ms={:.3}",
                            started.elapsed().as_secs_f64() * 1000.0
                        );
                    }
                    uploaded
                }
                None => continue,
            },
        };
        gpu.textures.insert(key.clone(), uploaded);
        if let FillTexture::Bitmap(character) = &batch.texture {
            if let Some(image) = frame.images.get(character) {
                gpu.textures.track_bitmap(key, &frame.images, image);
            }
        }
        if let TextureKey::Glyphs(id, version) = key {
            if let Some(page) = frame
                .list
                .glyph_pages
                .iter()
                .find(|p| p.id == *id && p.version == *version)
            {
                gpu.textures.track_glyph(key, page);
            }
        }
    }
    gpu.textures.trim();
    if state.stage.is_none() {
        state.stage = Some(device.create_buffer(&BufferDescriptor {
            label: Some("flash stage"),
            size: 16,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }));
        state.stage_value = None;
    }
    let value = [frame.list.stage.0.to_bits(), frame.list.stage.1.to_bits()];
    if gpu.textures.tracing() {
        gpu.stage_submissions += 1;
    }
    if state.stage_value != Some(value) {
        let words = [
            2.0 / frame.list.stage.0,
            -2.0 / frame.list.stage.1,
            -1.0,
            1.0,
        ];
        let mut bytes = [0; 16];
        for (slot, word) in bytes.chunks_exact_mut(4).zip(words) {
            slot.copy_from_slice(&word.to_le_bytes());
        }
        queue.write_buffer(state.stage.as_ref().unwrap(), 0, &bytes);
        if gpu.textures.tracing() {
            gpu.stage_uploads += 1;
            if state.stage_value != Some(value) {
                eprintln!(
                    "MEMORY UI stage value: size_bits={value:?} words={:?}",
                    words.map(f32::to_bits)
                );
            }
        }
        state.stage_value = Some(value);
    }
    if state
        .stencil
        .as_ref()
        .is_none_or(|s| s.2 != (size.width, size.height))
    {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("flash stencil"),
            size: Extent3d {
                width: size.width,
                height: size.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: STENCIL_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        state.stencil = Some((texture, view, (size.width, size.height)));
    }
    if display.is_some()
        && state
            .canvas
            .as_ref()
            .is_none_or(|c| c.2 != (size.width, size.height))
    {
        let texture = device.create_texture(&TextureDescriptor {
            label: Some("flash canvas"),
            size: Extent3d {
                width: size.width,
                height: size.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: UI_FORMAT,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        state.canvas = Some((texture, view, (size.width, size.height)));
    }
    // The layers' render targets and composite quads.
    let target_size = (size.width as i32, size.height as i32);
    let main_affine = [
        2.0 / frame.list.stage.0,
        -2.0 / frame.list.stage.1,
        -1.0,
        1.0,
    ];
    let plans: Vec<LayerPlan> = frame
        .list
        .layers
        .iter()
        .map(|l| plan_layer(l, main_affine, target_size))
        .collect();
    // The list's vertices, then the composite quads. An unchanged list (the
    // same frame shown again) keeps the uploaded vertices.
    let mut quads = Vec::new();
    let composite_first: Vec<u32> = plans
        .iter()
        .zip(&frame.list.layers)
        .map(|(plan, layer)| {
            let first = (frame.list.vertices.len() + quads.len()) as u32;
            quads.extend(composite_quad(plan.rect, main_affine, target_size, layer));
            first
        })
        .collect();
    let list_bytes = vertex_bytes(&frame.list.vertices);
    let needed = (list_bytes.len() + std::mem::size_of_val(quads.as_slice())) as u64;
    let identity = (frame.generation, frame.serial);
    if state
        .vertices
        .as_ref()
        .is_none_or(|(_, size)| *size < needed)
    {
        let size = needed.next_power_of_two().max(4096);
        let buffer = device.create_buffer(&BufferDescriptor {
            label: Some("flash vertices"),
            size,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        state.vertices = Some((buffer, size));
        state.uploaded = None;
    }
    if state.uploaded != Some(identity) && !list_bytes.is_empty() {
        queue.write_buffer(&state.vertices.as_ref().unwrap().0, 0, list_bytes);
        state.uploaded = Some(identity);
    }
    if !quads.is_empty() {
        queue.write_buffer(
            &state.vertices.as_ref().unwrap().0,
            list_bytes.len() as u64,
            vertex_bytes(&quads),
        );
    }
    let mut keys_by_batch: Vec<PipelineKey> = frame
        .list
        .batches
        .iter()
        .map(|b| PipelineKey {
            add: b.blend == 7,
            test: b.stencil_test,
            set: b.stencil_set,
            clear: b.stencil_clear,
        })
        .collect();
    let composite_keys: Vec<PipelineKey> = frame
        .list
        .layers
        .iter()
        .map(|l| PipelineKey {
            add: l.blend == 7,
            test: l.stencil_test,
            set: 0,
            clear: 0,
        })
        .collect();
    {
        let programs = gpu.programs.as_mut().unwrap();
        for key in keys_by_batch.iter().chain(&composite_keys) {
            programs.pipeline(&device, *key);
        }
    }
    keys_by_batch.shrink_to_fit();

    let gpu = &*gpu;
    let programs = gpu.programs.as_ref().unwrap();
    let stage_group = device.create_bind_group(
        Some("flash stage"),
        &programs.stage_layout,
        &BindGroupEntries::single(state.stage.as_ref().unwrap().as_entire_binding()),
    );
    let groups: Vec<Option<BindGroup>> = frame
        .list
        .batches
        .iter()
        .zip(&fills)
        .map(|(b, fill)| {
            let view = match fill {
                FillImage::Cached(key) => &gpu.textures.get(key)?.1,
                FillImage::Registered(view) => *view,
            };
            let sampler = &programs.samplers[(b.repeat as usize) * 2 + b.smooth as usize];
            Some(device.create_bind_group(
                Some("flash fill texture"),
                &programs.texture_layout,
                &BindGroupEntries::sequential((view, sampler)),
            ))
        })
        .collect();
    let draw = Draw {
        device: &device,
        programs,
        vertices: &state.vertices.as_ref().unwrap().0,
        batches: &frame.list.batches,
        groups: &groups,
        keys: &keys_by_batch,
        layers: &frame.list.layers,
        plans: &plans,
        composite_first: &composite_first,
        composite_keys: &composite_keys,
        format,
        targets: &gpu.targets,
    };
    if display.is_some() {
        let transfer = gpu.transfer.as_ref().unwrap();
        let canvas = &state.canvas.as_ref().unwrap().1;
        transfer.run(&device, encoder, &transfer.to_canvas, destination, canvas);
        let main = TargetViews {
            color: canvas,
            stencil: &state.stencil.as_ref().unwrap().1,
            stage: &stage_group,
            clear: false,
        };
        draw.range(encoder, &main, 0, frame.list.batches.len() as u32, None);
        transfer.run(&device, encoder, &transfer.to_display, canvas, destination);
    } else {
        let main = TargetViews {
            color: destination,
            stencil: &state.stencil.as_ref().unwrap().1,
            stage: &stage_group,
            clear: true,
        };
        draw.range(encoder, &main, 0, frame.list.batches.len() as u32, None);
    }
    true
}

fn clear_world_target(encoder: &mut CommandEncoder, target: &TextureView) {
    let _pass = encoder.begin_render_pass(&RenderPassDescriptor {
        label: Some("flash world empty"),
        color_attachments: &[Some(RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: LoadOp::Clear(LinearRgba::NONE.into()),
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    });
}

/// A layer's render target: its rectangle in display-target pixels, the
/// stage mapping into it, its content rectangle and its filter passes.
struct LayerPlan {
    rect: [i32; 4],
    affine: [f32; 4],
    passes: Vec<FilterPass>,
}

enum FilterPass {
    Taps(TapPass),
    Matrix([f32; 20]),
}

/// Display-target pixels of a stage point.
fn to_pixels(p: [f32; 2], affine: [f32; 4], target: (i32, i32)) -> [f32; 2] {
    let ndc = [p[0] * affine[0] + affine[2], p[1] * affine[1] + affine[3]];
    [
        (ndc[0] + 1.0) * 0.5 * target.0 as f32,
        (1.0 - ndc[1]) * 0.5 * target.1 as f32,
    ]
}

/// The blur passes of `filters` over `content` in a target of `size`.
fn filter_passes(
    filters: &[FilterRecord],
    scale: [f32; 2],
    size: (i32, i32),
    mut content: [i32; 4],
) -> Vec<FilterPass> {
    let mut clamp = [
        (content[0] - 1).max(0),
        (content[1] - 1).max(0),
        (content[2] + 1).min(size.0),
        (content[3] + 1).min(size.1),
    ];
    let mut out = Vec::new();
    for filter in filters {
        match filter {
            FilterRecord::Blur { blur, passes } => {
                let (bx, by) = (
                    blur_pixels(blur[0], scale[0]),
                    blur_pixels(blur[1], scale[1]),
                );
                // `FUN_1402e48c0`: per pass, the horizontal then the vertical axis.
                for _ in 0..*passes {
                    out.extend(
                        blur_axis(0, bx, size, &mut content, &mut clamp)
                            .into_iter()
                            .map(FilterPass::Taps),
                    );
                    out.extend(
                        blur_axis(1, by, size, &mut content, &mut clamp)
                            .into_iter()
                            .map(FilterPass::Taps),
                    );
                }
            }
            FilterRecord::ColourMatrix(m) => out.push(FilterPass::Matrix(*m)),
            // Shadows through the render target (`FUN_14109b310`) are not ported.
            FilterRecord::DropShadow { .. } | FilterRecord::Unsupported => {}
        }
    }
    out
}

fn plan_layer(layer: &Layer, affine: [f32; 4], target: (i32, i32)) -> LayerPlan {
    let a = to_pixels([layer.bounds[0], layer.bounds[1]], affine, target);
    let b = to_pixels([layer.bounds[2], layer.bounds[3]], affine, target);
    let content = [
        a[0].min(b[0]).floor() as i32,
        a[1].min(b[1]).floor() as i32,
        a[0].max(b[0]).ceil() as i32,
        a[1].max(b[1]).ceil() as i32,
    ];
    // Stage pixels per display pixel (`P+0x1f54` / `P+0x1f58`).
    let scale = [
        affine[0].abs() * 0.5 * target.0 as f32,
        affine[1].abs() * 0.5 * target.1 as f32,
    ];
    // How far the passes grow the content: plan them in an unbounded target.
    let big = (1 << 20, 1 << 20);
    let mid = [
        big.0 / 2,
        big.1 / 2,
        big.0 / 2 + (content[2] - content[0]),
        big.1 / 2 + (content[3] - content[1]),
    ];
    let grown = filter_passes(&layer.filters, scale, big, mid)
        .iter()
        .fold(mid, |r, p| match p {
            FilterPass::Taps(t) => [
                r[0].min(t.destination[0]),
                r[1].min(t.destination[1]),
                r[2].max(t.destination[2]),
                r[3].max(t.destination[3]),
            ],
            FilterPass::Matrix(_) => r,
        });
    let margin = [
        mid[0] - grown[0] + 2,
        mid[1] - grown[1] + 2,
        grown[2] - mid[2] + 2,
        grown[3] - mid[3] + 2,
    ];
    let rect = [
        (content[0] - margin[0]).max(0),
        (content[1] - margin[1]).max(0),
        (content[2] + margin[2])
            .min(target.0)
            .max(content[0].max(0) + 1),
        (content[3] + margin[3])
            .min(target.1)
            .max(content[1].max(0) + 1),
    ];
    let size = (rect[2] - rect[0], rect[3] - rect[1]);
    let local = [
        content[0] - rect[0],
        content[1] - rect[1],
        content[2] - rect[0],
        content[3] - rect[1],
    ];
    // ndc_rt = (ndc_main + 1)·W/w − 2·x0/w − 1 (and mirrored for y).
    let (w, h, tw, th) = (
        size.0 as f32,
        size.1 as f32,
        target.0 as f32,
        target.1 as f32,
    );
    let layer_affine = [
        affine[0] * tw / w,
        affine[1] * th / h,
        (affine[2] + 1.0) * tw / w - 2.0 * rect[0] as f32 / w - 1.0,
        1.0 - (1.0 - affine[3]) * th / h + 2.0 * rect[1] as f32 / h,
    ];
    LayerPlan {
        rect,
        affine: layer_affine,
        passes: filter_passes(&layer.filters, scale, size, local),
    }
}

/// The composite quad of a layer in stage coordinates: the render target's
/// premultiplied texture (sampling mode 3) with the layer's colour transform.
fn composite_quad(
    rect: [i32; 4],
    affine: [f32; 4],
    target: (i32, i32),
    layer: &Layer,
) -> [Vertex; 6] {
    let stage = |px: f32, py: f32| {
        let ndc = [
            px / target.0 as f32 * 2.0 - 1.0,
            1.0 - py / target.1 as f32 * 2.0,
        ];
        [
            (ndc[0] - affine[2]) / affine[0],
            (ndc[1] - affine[3]) / affine[1],
        ]
    };
    let corner = |x: i32, y: i32, u: f32, v: f32| Vertex {
        position: stage(x as f32, y as f32),
        uv: [u, v],
        mul: layer.mul,
        add: layer.add,
        params: [crate::flash::render::mode::LINEAR_RAMP as f32, 0.0],
        w: 1.0,
    };
    let (a, b, c, d) = (
        corner(rect[0], rect[1], 0.0, 0.0),
        corner(rect[2], rect[1], 1.0, 0.0),
        corner(rect[2], rect[3], 1.0, 1.0),
        corner(rect[0], rect[3], 0.0, 1.0),
    );
    [a, b, c, a, c, d]
}

struct TargetViews<'a> {
    color: &'a TextureView,
    stencil: &'a TextureView,
    stage: &'a BindGroup,
    /// A fresh layer target: the first pass clears it.
    clear: bool,
}

struct Draw<'a> {
    device: &'a RenderDevice,
    programs: &'a Programs,
    vertices: &'a Buffer,
    batches: &'a [Batch],
    groups: &'a [Option<BindGroup>],
    keys: &'a [PipelineKey],
    layers: &'a [Layer],
    plans: &'a [LayerPlan],
    composite_first: &'a [u32],
    composite_keys: &'a [PipelineKey],
    format: TextureFormat,
    targets: &'a std::sync::Mutex<TargetPool>,
}

impl Draw<'_> {
    /// A target from the pool, else a new one; [`Draw::release`] returns it.
    fn render_target(
        &self,
        size: (i32, i32),
        format: TextureFormat,
        label: &'static str,
    ) -> (Texture, TextureView) {
        if let Some(target) = self
            .targets
            .lock()
            .unwrap()
            .free
            .get_mut(&(size.0, size.1, format))
            .and_then(Vec::pop)
        {
            return target;
        }
        let usage = if format == STENCIL_FORMAT {
            TextureUsages::RENDER_ATTACHMENT
        } else {
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING
        };
        let texture = self.device.create_texture(&TextureDescriptor {
            label: Some(label),
            size: Extent3d {
                width: size.0.max(1) as u32,
                height: size.1.max(1) as u32,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        });
        let view = texture.create_view(&TextureViewDescriptor::default());
        (texture, view)
    }

    /// Return a target to the pool once the recorded passes no longer write
    /// it (later passes are recorded after the reads of earlier ones).
    fn release(&self, size: (i32, i32), format: TextureFormat, target: (Texture, TextureView)) {
        let mut pool = self.targets.lock().unwrap();
        if pool.free.values().map(Vec::len).sum::<usize>() >= POOL_LIMIT {
            pool.free.clear();
        }
        pool.free
            .entry((size.0, size.1, format))
            .or_default()
            .push(target);
    }

    /// Draw batches `first..end` into `target`, layers included; `inside` is
    /// the layer being drawn (its nested layers only).
    fn range(
        &self,
        encoder: &mut CommandEncoder,
        target: &TargetViews,
        first: u32,
        end: u32,
        inside: Option<usize>,
    ) {
        let mut at = first;
        let mut clear = target.clear;
        //1402e5b80 begins each movie render with clean stencil bits. The
        //main target retains scene colour, but must not retain last frame's
        //mask coverage (a shrinking gauge would otherwise only add coverage).
        let mut clear_stencil = true;
        let mut index = inside.map_or(0, |i| i + 1);
        while index < self.layers.len() {
            let layer = &self.layers[index];
            if layer.first >= end {
                break;
            }
            if layer.first < at {
                index += 1;
                continue;
            }
            self.batches_pass(
                encoder,
                target,
                at,
                layer.first,
                &mut clear,
                &mut clear_stencil,
            );
            self.layer(encoder, target, index, &mut clear, &mut clear_stencil);
            at = layer.end;
            // Skip the layers nested in this one.
            index += 1;
            while index < self.layers.len() && self.layers[index].first < layer.end {
                index += 1;
            }
        }
        self.batches_pass(encoder, target, at, end, &mut clear, &mut clear_stencil);
    }

    fn batches_pass(
        &self,
        encoder: &mut CommandEncoder,
        target: &TargetViews,
        first: u32,
        end: u32,
        clear: &mut bool,
        clear_stencil: &mut bool,
    ) {
        if first >= end && !*clear {
            return;
        }
        let colour_load = if *clear {
            LoadOp::Clear(LinearRgba::NONE.into())
        } else {
            LoadOp::Load
        };
        let stencil_load = if *clear || *clear_stencil {
            LoadOp::Clear(0)
        } else {
            LoadOp::Load
        };
        *clear = false;
        *clear_stencil = false;
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("flash ui"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target.color,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: colour_load,
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: target.stencil,
                depth_ops: None,
                stencil_ops: Some(Operations {
                    load: stencil_load,
                    store: StoreOp::Store,
                }),
            }),
            ..Default::default()
        });
        pass.set_vertex_buffer(0, *self.vertices.slice(..));
        pass.set_bind_group(0, target.stage, &[]);
        for i in first as usize..end as usize {
            let (batch, Some(group)) = (&self.batches[i], &self.groups[i]) else {
                continue;
            };
            pass.set_pipeline(&self.programs.pipelines[&self.keys[i]]);
            // GDraw draws with reference 0xff; its clear draw with 0.
            pass.set_stencil_reference(if batch.stencil_clear != 0 { 0 } else { 0xff });
            pass.set_bind_group(1, group, &[]);
            pass.draw(batch.first..batch.first + batch.count, 0..1);
        }
    }

    fn layer(
        &self,
        encoder: &mut CommandEncoder,
        target: &TargetViews,
        index: usize,
        clear: &mut bool,
        clear_stencil: &mut bool,
    ) {
        let (layer, plan) = (&self.layers[index], &self.plans[index]);
        let size = (plan.rect[2] - plan.rect[0], plan.rect[3] - plan.rect[1]);
        if size.0 <= 0 || size.1 <= 0 {
            return;
        }
        let (colour_texture, colour) = self.render_target(size, self.format, "flash layer");
        let (stencil_texture, stencil) =
            self.render_target(size, STENCIL_FORMAT, "flash layer stencil");
        let stage_buffer = self.device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("flash layer stage"),
            contents: &plan.affine.map(f32::to_le_bytes).concat(),
            usage: BufferUsages::UNIFORM,
        });
        let stage = self.device.create_bind_group(
            Some("flash layer stage"),
            &self.programs.stage_layout,
            &BindGroupEntries::single(stage_buffer.as_entire_binding()),
        );
        self.range(
            encoder,
            &TargetViews {
                color: &colour,
                stencil: &stencil,
                stage: &stage,
                clear: true,
            },
            layer.first,
            layer.end,
            Some(index),
        );
        self.release(size, STENCIL_FORMAT, (stencil_texture, stencil));
        // The filter passes, each into another target.
        let mut source = (colour_texture, colour);
        for pass in &plan.passes {
            let destination = self.render_target(size, self.format, "flash filter");
            self.filter_pass(encoder, pass, &source.1, &destination.1, size);
            self.release(
                size,
                self.format,
                std::mem::replace(&mut source, destination),
            );
        }
        // Draw the result back.
        let group = self.device.create_bind_group(
            Some("flash layer composite"),
            &self.programs.texture_layout,
            &BindGroupEntries::sequential((&source.1, &self.programs.samplers[1])),
        );
        let colour_load = if *clear {
            LoadOp::Clear(LinearRgba::NONE.into())
        } else {
            LoadOp::Load
        };
        let stencil_load = if *clear || *clear_stencil {
            LoadOp::Clear(0)
        } else {
            LoadOp::Load
        };
        *clear = false;
        *clear_stencil = false;
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("flash ui"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: target.color,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: colour_load,
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: target.stencil,
                depth_ops: None,
                stencil_ops: Some(Operations {
                    load: stencil_load,
                    store: StoreOp::Store,
                }),
            }),
            ..Default::default()
        });
        pass.set_vertex_buffer(0, *self.vertices.slice(..));
        pass.set_bind_group(0, target.stage, &[]);
        pass.set_pipeline(&self.programs.pipelines[&self.composite_keys[index]]);
        pass.set_stencil_reference(0xff);
        pass.set_bind_group(1, &group, &[]);
        let first = self.composite_first[index];
        pass.draw(first..first + 6, 0..1);
        drop(pass);
        self.release(size, self.format, source);
    }

    fn filter_pass(
        &self,
        encoder: &mut CommandEncoder,
        pass: &FilterPass,
        source: &TextureView,
        destination: &TextureView,
        size: (i32, i32),
    ) {
        let ndc = |r: [i32; 4]| {
            [
                r[0] as f32 / size.0 as f32 * 2.0 - 1.0,
                1.0 - r[1] as f32 / size.1 as f32 * 2.0,
                r[2] as f32 / size.0 as f32 * 2.0 - 1.0,
                1.0 - r[3] as f32 / size.1 as f32 * 2.0,
            ]
        };
        let mut data = Vec::with_capacity(PASS_BYTES as usize);
        let mut floats = |v: &[f32]| {
            for f in v {
                data.extend_from_slice(&f.to_le_bytes());
            }
        };
        let (pipeline, count) = match pass {
            FilterPass::Taps(t) => {
                floats(&ndc(t.destination));
                floats(&t.uv);
                floats(&t.clamp);
                (&self.programs.filters.blur, t.taps.len().min(18) as u32)
            }
            FilterPass::Matrix(_) => {
                floats(&ndc([0, 0, size.0, size.1]));
                floats(&[0.0, 0.0, 1.0, 1.0]);
                floats(&[0.0, 0.0, 1.0, 1.0]);
                (&self.programs.filters.matrix, 0)
            }
        };
        for v in [count, 0, 0, 0] {
            data.extend_from_slice(&v.to_le_bytes());
        }
        let mut taps = [0.0f32; 18 * 4];
        let mut rows = [0.0f32; 20];
        match pass {
            FilterPass::Taps(t) => {
                for (i, tap) in t.taps.iter().take(18).enumerate() {
                    taps[i * 4..i * 4 + 3].copy_from_slice(tap);
                }
            }
            FilterPass::Matrix(m) => rows = *m,
        }
        for f in taps.iter().chain(&rows) {
            data.extend_from_slice(&f.to_le_bytes());
        }
        let buffer = self.device.create_buffer_with_data(&BufferInitDescriptor {
            label: Some("flash filter pass"),
            contents: &data,
            usage: BufferUsages::UNIFORM,
        });
        let group = self.device.create_bind_group(
            Some("flash filter pass"),
            &self.programs.filters.layout,
            &BindGroupEntries::sequential((
                buffer.as_entire_binding(),
                source,
                &self.programs.filters.sampler,
            )),
        );
        let mut render = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("flash filter"),
            color_attachments: &[Some(RenderPassColorAttachment {
                view: destination,
                depth_slice: None,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(LinearRgba::NONE.into()),
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        render.set_pipeline(pipeline);
        render.set_bind_group(0, &group, &[]);
        render.draw(0..6, 0..1);
    }
}
