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
use std::fs::OpenOptions;
use std::io::Write;

/// Build-generated inventory of every renderer pipeline admission site. The
/// offline preparation job owns the records for this inventory. Runtime code
/// may request a registered variant, but it never adds entries to this list.
pub(crate) const VARIANT_INVENTORY: &str =
    include_str!("../../../assets/shaders/shader-variant-manifest.txt");

fn verify_registered_variant(kind: &str, label: Option<&str>) {
    let Some(label) = label else {
        log::error!("{kind} pipeline has no stable inventory label");
        return;
    };
    let registered = VARIANT_INVENTORY.lines().any(|line| {
        let mut fields = line.split('|');
        if fields.next() != Some(kind) {
            return false;
        }
        let source = fields.next();
        let line_number = fields.next();
        let manifest_label = fields.next();
        source.is_some()
            && line_number.is_some()
            && (manifest_label == Some(label)
                || manifest_label.is_some_and(|value| value.starts_with("family:")))
    });
    if !registered {
        log::error!("{kind} pipeline variant is absent from the offline inventory: {label}");
    }
}

fn record_offline_variant(kind: &str, label: Option<&str>) {
    if std::env::var_os("DH2_SHADER_PREPARE").is_none() {
        return;
    }
    let Some(path) = std::env::var_os("DH2_SHADER_PREPARE_MANIFEST") else {
        return;
    };
    let Some(label) = label else {
        return;
    };
    let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) else {
        return;
    };
    let _ = writeln!(file, "{kind}|{label}");
}

pub(crate) fn render(
    device: &RenderDevice,
    descriptor: &RawRenderPipelineDescriptor,
) -> RenderPipeline {
    verify_registered_variant("render", descriptor.label.as_deref());
    record_offline_variant("render", descriptor.label.as_deref());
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
    verify_registered_variant("compute", descriptor.label.as_deref());
    record_offline_variant("compute", descriptor.label.as_deref());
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
    verify_registered_variant("queue_render", descriptor.label.as_deref());
    record_offline_variant("queue_render", descriptor.label.as_deref());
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
    verify_registered_variant("queue_compute", descriptor.label.as_deref());
    record_offline_variant("queue_compute", descriptor.label.as_deref());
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
