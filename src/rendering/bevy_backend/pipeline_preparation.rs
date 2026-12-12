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
    if std::env::var_os("DH2_SHADER_LOADING_COMPLETE").is_some()
        && std::env::var_os("DH2_SHADER_PREPARE").is_none()
    {
        log::warn!(
            "render pipeline admitted after loading: {}",
            descriptor.label.as_deref().unwrap_or("<unnamed>")
        );
    }
    device.create_render_pipeline(descriptor)
}

pub(crate) fn compute(
    device: &RenderDevice,
    descriptor: &RawComputePipelineDescriptor,
) -> ComputePipeline {
    if std::env::var_os("DH2_SHADER_LOADING_COMPLETE").is_some()
        && std::env::var_os("DH2_SHADER_PREPARE").is_none()
    {
        log::warn!(
            "compute pipeline admitted after loading: {}",
            descriptor.label.as_deref().unwrap_or("<unnamed>")
        );
    }
    device.create_compute_pipeline(descriptor)
}

pub(crate) fn queue_render(
    cache: &PipelineCache,
    descriptor: RenderPipelineDescriptor,
) -> CachedRenderPipelineId {
    if std::env::var_os("DH2_SHADER_LOADING_COMPLETE").is_some()
        && std::env::var_os("DH2_SHADER_PREPARE").is_none()
    {
        log::warn!(
            "queued render pipeline admitted after loading: {}",
            descriptor.label.as_deref().unwrap_or("<unnamed>")
        );
    }
    cache.queue_render_pipeline(descriptor)
}

pub(crate) fn queue_compute(
    cache: &PipelineCache,
    descriptor: ComputePipelineDescriptor,
) -> CachedComputePipelineId {
    if std::env::var_os("DH2_SHADER_LOADING_COMPLETE").is_some()
        && std::env::var_os("DH2_SHADER_PREPARE").is_none()
    {
        log::warn!(
            "queued compute pipeline admitted after loading: {}",
            descriptor.label.as_deref().unwrap_or("<unnamed>")
        );
    }
    cache.queue_compute_pipeline(descriptor)
}
