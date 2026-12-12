//! Authored player screen quads, after camera effects and before exposure.
pub(super) mod dark_vision_wave;
mod fullscreen;
pub(super) mod passes;
mod sources;
mod state;
use std::sync::Arc;

use bevy::{
    prelude::*,
    render::{
        extract_resource::ExtractResource,
        render_resource::*,
        renderer::{RenderDevice, RenderQueue},
    },
};
pub use sources::ScreenEffectSources;
pub(super) use state::ScreenEffectState;

pub(super) use super::particle_system::ParticleDrawContext;
use crate::{
    assets::fx::screen_quad::ScreenQuadStage,
    gameplay::effects::environment::EnvironmentBlendEffect,
};

#[derive(Resource, Clone, Default, ExtractResource)]
pub struct ScreenEffectMaterials(pub Option<Arc<ScreenEffectSources>>);

pub struct QuadDraw {
    material: usize,
    blend: f32,
    stage: ScreenQuadStage,
}

#[derive(Clone, Copy)]
pub(super) struct FullscreenInputs<'a> {
    pub frame: &'a crate::gameplay::effects::screen_distortion::Frame,
    pub dark_vision: Option<crate::gameplay::powers::dark_vision::DarkVisionRecord>,
    pub matrices: &'a crate::rendering::view_history::ViewMatrixFrame,
    pub shader_time: f32,
    pub local_time: f32,
}
impl FullscreenInputs<'_> {
    pub fn active(self) -> bool {
        self.frame.enabled()
    }
}
struct PlayingQuad {
    material: usize,
    stage: ScreenQuadStage,
    leaving: bool,
    blend: EnvironmentBlendEffect,
}
#[derive(Default)]
pub(super) struct ScreenEffects {
    gpu: Option<(
        ScreenConfig,
        passes::DistortionPasses,
        super::water_hdr::WaterHdr,
    )>,
    completed: bool,
    fullscreen_recorded: bool,
}
#[derive(Clone, Copy, PartialEq, Eq)]
struct ScreenConfig {
    extent: [u32; 2],
    downsample: u32,
    compressed: bool,
    format: TextureFormat,
}
impl ScreenEffects {
    pub(super) fn clear_frame(&mut self) {
        self.completed = false;
        self.fullscreen_recorded = false;
    }
    /// Command recording only: device execution and pixels need a capture.
    pub(super) fn fullscreen_recorded(&self) -> bool {
        self.fullscreen_recorded
    }
    pub(super) fn release_level(&mut self) {
        // 1400410f0 ends ownership of the world's effect materials. These
        // passes contain their uploaded images, not just viewport scratch;
        // matching dimensions cannot make them valid for a different world.
        let released = self.gpu.take().is_some();
        self.clear_frame();
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!("MEMORY screen-effect release: material_owner={released}");
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        device: &RenderDevice,
        queue: &RenderQueue,
        encoder: &mut CommandEncoder,
        sources: &ScreenEffectSources,
        draws: &[QuadDraw],
        fullscreen: FullscreenInputs<'_>,
        local_time: f32,
        colour: &TextureView,
        depth: &TextureView,
        extent: [u32; 2],
        downsample: u32,
        compressed: bool,
        format: TextureFormat,
        camera_exposure: f32,
        white_level: f32,
        adaptation: &Buffer,
        inverse_z: [f32; 3],
        quads: &mut super::screen_quads::ScreenQuads,
        quad_frame: &crate::gameplay::effects::screen_quad::Frame,
    ) -> Result<(), String> {
        self.completed = false;
        self.fullscreen_recorded = false;
        let wave_record = dark_vision_wave::DarkVisionWave::active(fullscreen.dark_vision);
        // 3222f0 tests DAT14397a8f8, registered at 14397a8d0 as
        // r_skipDistortionSurfaces. Its scope includes quads and UberMV.
        if crate::platform::console::shared()
            .read()
            .cvars
            .int("r_skipDistortionSurfaces")
            .unwrap_or(0)
            != 0
            && std::env::var_os("DH2_SHADER_LOADING_COMPLETE").is_some()
        {
            return Ok(());
        }
        let no_effects = draws.is_empty()
            && !fullscreen.active()
            && wave_record.is_none()
            && !quad_frame.iter().any(|draw| {
                matches!(
                    draw.asset.stage,
                    ScreenQuadStage::MotionVectorBegin | ScreenQuadStage::MotionVectorEnd
                )
            });
        if no_effects && std::env::var_os("DH2_SHADER_LOADING_COMPLETE").is_some() {
            return Ok(());
        }
        let config = ScreenConfig {
            extent,
            downsample,
            compressed,
            format,
        };
        if self.gpu.as_ref().is_none_or(|g| g.0 != config) {
            let hdr = super::water_hdr::WaterHdr::new(device, queue, extent, compressed, format)?;
            let native_format = if compressed {
                TextureFormat::Rg11b10Ufloat
            } else {
                TextureFormat::Rgba16Float
            };
            self.gpu = Some((
                config,
                passes::DistortionPasses::new(
                    device,
                    queue,
                    sources,
                    extent,
                    downsample,
                    native_format,
                )?,
                hdr,
            ));
        }
        if no_effects {
            if std::env::var_os("DH2_SHADER_LOADING_COMPLETE").is_none() {
                self.gpu
                    .as_mut()
                    .expect("screen effect GPU state was just initialized")
                    .1
                    .prepare_loading_pipelines(device, sources)?;
            }
            return Ok(());
        }
        let (_, passes, hdr) = self.gpu.as_mut().unwrap();
        let wave = wave_record.map(|record| dark_vision_wave::WaveFrame {
            record,
            view_projection: fullscreen.matrices.current.view_projection,
            local_time,
            target_extent: extent,
            full_height: extent[1],
            host_units: 139.26 * camera_exposure,
            depth,
            adaptation,
        });
        passes.record_vectors(
            device,
            queue,
            encoder,
            sources,
            draws,
            Some(fullscreen),
            local_time,
            depth,
            inverse_z,
            Some(passes::QuadInputs {
                gpu: quads,
                frame: quad_frame,
                exposure: adaptation,
                shader_time: fullscreen.shader_time,
            }),
            wave.as_ref(),
        )?;
        // 140327270 adds the sonar wave colour to the scene before its
        // distortion resolves.
        if let Some(wave) = &wave {
            passes
                .dark_vision
                .as_mut()
                .ok_or("dark vision wave pipelines absent")?
                .record_colour(
                    device,
                    queue,
                    encoder,
                    &sources.dark_vision,
                    wave,
                    colour,
                    format,
                )?;
        }
        let hdr = hdr.prepare(
            device,
            queue,
            encoder,
            colour,
            extent,
            camera_exposure,
            white_level,
            adaptation,
        )?;
        passes.record_resolve(device, encoder, hdr.source(), hdr.colour());
        hdr.finish_source(encoder);
        self.completed = true;
        self.fullscreen_recorded = fullscreen.active();
        Ok(())
    }
    pub(super) fn capture_planes(&self) -> Vec<(&'static str, &Texture)> {
        if !self.completed {
            return Vec::new();
        }
        self.gpu.as_ref().map_or_else(Vec::new, |(_, p, _)| {
            vec![("screen_distortion_vectors", &p.vectors)]
        })
    }
}
