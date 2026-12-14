//! Single admission point for rewrite render-pipeline creation.
//!
//! Pipeline owners still describe their own layouts and variants, but they no
//! longer call the render backend directly. This module is the boundary used by
//! both immediate render-world pipelines and Bevy's queued pipeline cache.

use bevy::render::{
    render_resource::{
        CachedComputePipelineId, CachedRenderPipelineId, ComputePipeline,
        ComputePipelineDescriptor, PipelineCache, RawComputePipelineDescriptor,
        RawRenderPipelineDescriptor, RenderPipeline, RenderPipelineDescriptor,
    },
    renderer::RenderDevice,
};

pub(crate) fn render(
    device: &RenderDevice,
    descriptor: &RawRenderPipelineDescriptor,
) -> RenderPipeline {
    device.create_render_pipeline(descriptor)
}

pub(crate) fn compute(
    device: &RenderDevice,
    descriptor: &RawComputePipelineDescriptor,
) -> ComputePipeline {
    device.create_compute_pipeline(descriptor)
}

pub(crate) fn queue_render(
    cache: &PipelineCache,
    descriptor: RenderPipelineDescriptor,
) -> CachedRenderPipelineId {
    cache.queue_render_pipeline(descriptor)
}

pub(crate) fn queue_compute(
    cache: &PipelineCache,
    descriptor: ComputePipelineDescriptor,
) -> CachedComputePipelineId {
    cache.queue_compute_pipeline(descriptor)
}

/// A permanent failure is terminal for this pass. Bevy logs its cause once
/// and SetItemPipeline skips that draw. Never park the entire level waiting
/// for a pipeline that will not be retried.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum DrawState {
    Pending,
    Available,
    Failed,
}

pub(crate) fn draw_state(cache: &PipelineCache, id: CachedRenderPipelineId) -> DrawState {
    use bevy::{render::render_resource::CachedPipelineState as State, shader::ShaderCacheError};
    match cache.get_render_pipeline_state(id) {
        State::Ok(_) => DrawState::Available,
        State::Err(
            ShaderCacheError::ShaderNotLoaded(_) | ShaderCacheError::ShaderImportNotYetAvailable,
        )
        | State::Queued
        | State::Creating(_) => DrawState::Pending,
        State::Err(_) => DrawState::Failed,
    }
}
