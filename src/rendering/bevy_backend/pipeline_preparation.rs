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
