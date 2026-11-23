//! Receiver transport for the original directional depth-shadow algorithm.
//!
//! Original row vectors are stored as WGSL columns (the shader dots each row).
//! This is a stable shared ShaderBuffer, not one buffer per mesh/material/frame.
//! It transports SampleDirectionalShadowMap(ComputeShadowOffset(...)); the
//! atmosphere/cloud attenuation path remains separate and is not substituted.

use bevy::{
    app::App,
    asset::Handle,
    ecs::prelude::Resource,
    image::Image,
    math::{IVec4, Mat4, UVec4, Vec4},
    render::{
        extract_resource::ExtractResource, render_resource::ShaderType, storage::ShaderBuffer,
    },
    shader::Shader,
};

const SHADOW_SHADER: Handle<Shader> =
    bevy::asset::uuid_handle!("1d67e2c0-a515-4bfe-9b55-276e82430c06");
const RECEIVER_SHADER: Handle<Shader> =
    bevy::asset::uuid_handle!("8351debf-491b-4d7d-ad83-b03a15260af9");
const LOCAL_RECEIVER_SHADER: Handle<Shader> =
    bevy::asset::uuid_handle!("833663b0-dcef-4acd-ad9b-399058840ba1");

pub fn register_shaders(app: &mut App) {
    super::surface_gpu::register_shaders(app);
    bevy::asset::load_internal_asset!(
        app,
        LOCAL_RECEIVER_SHADER,
        "../../../assets/shaders/dh2_local_receiver.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        SHADOW_SHADER,
        "../../../assets/shaders/dh2_shadow.wgsl",
        |source: &str, path| Shader::from_wgsl(
            format!("#define_import_path dh2_shadow\n{source}"),
            path
        )
    );
    bevy::asset::load_internal_asset!(
        app,
        RECEIVER_SHADER,
        "../../../assets/shaders/dh2_parallel_receiver.wgsl",
        Shader::from_wgsl
    );
}

/// Resolved original shadowCommon compile options and render parameters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowOffsetParameters {
    pub sun_direction: [f32; 3],
    pub use_normal_offset: bool,
    pub use_slope_scale: bool,
    pub use_slope_bias: bool,
    pub slope_post_projection: bool,
    /// The original omitted-argument UV-normal-offset caller is still untraced.
    pub use_uv_normal_offset: bool,
    pub normal_offset: f32,
    pub bias: f32,
    pub slope_bias: f32,
}

/// Authored GPU transport layout, not a claim about the original constant-buffer ABI.
#[derive(Clone, Debug, ShaderType)]
pub struct ParallelSamplingUniform {
    pub world_to_shadow: [Mat4; 5],
    pub view_row2: Vec4,
    pub cascade_fars: Vec4,
    pub sun_direction: Vec4,
    pub shadow_size: Vec4,
    pub bias: Vec4,
    /// Path: 0=unavailable, 1=direct atlas, 2=screen producer; sun index, options, matrix count.
    pub config: UVec4,
    /// Light quality, shadowFilteringQuality, current AO availability, unused.
    pub quality: IVec4,
    /// Shared native cloud owner, populated by the same-frame screen pass.
    pub cloud_motion: Vec4,
    pub cloud_density: Vec4,
    pub camera_time: Vec4,
}

impl Default for ParallelSamplingUniform {
    fn default() -> Self {
        Self {
            world_to_shadow: [Mat4::ZERO; 5],
            view_row2: Vec4::ZERO,
            cascade_fars: Vec4::ZERO,
            sun_direction: Vec4::ZERO,
            shadow_size: Vec4::ZERO,
            bias: Vec4::ZERO,
            config: UVec4::ZERO,
            quality: IVec4::ZERO,
            cloud_motion: Vec4::ZERO,
            cloud_density: Vec4::ZERO,
            camera_time: Vec4::ZERO,
        }
    }
}

impl ParallelSamplingUniform {
    /// Atlas production is shared by the original direct and screen-space
    /// consumers. Route the receiver explicitly; a ScreenSpace frame must not
    /// enable the direct forward hook or be rejected before producing its atlas.
    pub fn from_owner_receiver(
        receiver: &crate::shadow_pass::ParallelReceiverVars,
    ) -> Result<Self, String> {
        match receiver.path {
            crate::render_shadow::ParallelShadowReceiverPath::ScreenSpace => {
                Self::from_screen_receiver(receiver)
            }
            _ => Self::from_receiver(receiver),
        }
    }

    pub fn from_receiver(
        receiver: &crate::shadow_pass::ParallelReceiverVars,
    ) -> Result<Self, String> {
        if receiver.path != crate::render_shadow::ParallelShadowReceiverPath::DirectVisibility {
            return Err(format!(
                "original parallel receiver path {:?} is not implemented by the scalar atlas transport",
                receiver.path,
            ));
        }
        Self::pack_receiver(receiver)
    }

    /// The original screenShadows program calls ComputeParallelShadow with a
    /// ZERO vertex normal and explicitly disables vertex-normal offset. Its
    /// transport must not accidentally enable the direct-atlas opaque hook.
    pub fn from_screen_receiver(
        receiver: &crate::shadow_pass::ParallelReceiverVars,
    ) -> Result<Self, String> {
        if receiver.path != crate::render_shadow::ParallelShadowReceiverPath::ScreenSpace {
            return Err(
                "screen-shadow producer requires the original ScreenSpace receiver path".into(),
            );
        }
        let mut value = Self::pack_receiver(receiver)?;
        value.config.x = 2;
        value.config.z &= !1;
        Ok(value)
    }

    fn pack_receiver(
        receiver: &crate::shadow_pass::ParallelReceiverVars,
    ) -> Result<Self, String> {
        let count = receiver.world_to_shadow.len();
        if count == 0
            || count > 5
            || receiver
                .world_to_shadow
                .iter()
                .flatten()
                .flatten()
                .any(|v| !v.is_finite())
        {
            return Err("parallel receiver needs 1..=5 finite owner matrices".into());
        }
        if receiver.offset.use_uv_normal_offset {
            return Err("original UV-normal-offset compiled caller remains unsupported".into());
        }
        if receiver.offset.sun_direction.iter().any(|v| !v.is_finite())
            || [
                receiver.offset.normal_offset,
                receiver.offset.bias,
                receiver.offset.slope_bias,
            ]
            .iter()
            .any(|v| !v.is_finite())
            || receiver
                .view_row2
                .iter()
                .chain(&receiver.cascade_fars)
                .any(|v| !v.is_finite())
            || receiver
                .shadow_size
                .iter()
                .any(|v| !v.is_finite() || *v <= 0.0)
        {
            return Err(
                "nonfinite native parallel sampling parameters or invalid shadow size".into(),
            );
        }
        let mut value = Self::default();
        for (destination, rows) in value
            .world_to_shadow
            .iter_mut()
            .zip(&receiver.world_to_shadow)
        {
            *destination = Mat4::from_cols_array_2d(rows);
        }
        let flags = u32::from(receiver.offset.use_normal_offset)
            | (u32::from(receiver.offset.use_slope_scale) << 1)
            | (u32::from(receiver.offset.use_slope_bias) << 2)
            | (u32::from(receiver.offset.slope_post_projection) << 3);
        value.view_row2 = Vec4::from_array(receiver.view_row2);
        value.cascade_fars = Vec4::from_array(receiver.cascade_fars);
        value.sun_direction = Vec4::new(
            receiver.offset.sun_direction[0],
            receiver.offset.sun_direction[1],
            receiver.offset.sun_direction[2],
            0.0,
        );
        value.shadow_size = Vec4::new(receiver.shadow_size[0], receiver.shadow_size[1], 0.0, 0.0);
        value.bias = Vec4::new(
            receiver.offset.normal_offset,
            receiver.offset.bias,
            receiver.offset.slope_bias,
            0.0,
        );
        value.config = UVec4::new(1, receiver.directional_light_index, flags, count as u32);
        value.quality = IVec4::new(receiver.light_quality, receiver.filtering_quality, 0, 0);
        Ok(value)
    }
}

#[derive(Resource, Clone, ExtractResource)]
pub struct ParallelSamplingBuffer {
    pub buffer: Handle<ShaderBuffer>,
    pub unavailable_depth: Handle<Image>,
}

/// Shared local receiver transport. The light map follows the renderer's
/// actual entity-to-GPU-index table; shadow records retain the native144-byte
/// layout. Capacity is allocated from the scene registry, never guessed IDs.
#[derive(Resource, Clone, ExtractResource)]
pub struct LocalSamplingBuffer {
    pub buffer: Handle<ShaderBuffer>,
    pub light_capacity: u32,
}

pub fn local_sampling_word_count(light_capacity: u32) -> usize {
    16 + light_capacity as usize * 16 + crate::tiled_lighting::SHADOW_BUFFER_CAPACITY * 36
}

