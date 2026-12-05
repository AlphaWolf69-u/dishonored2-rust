//! Publish an independently evaluated MD6 pose to the scene and shadow paths.
use std::sync::Arc;

use bevy::prelude::*;

use super::{
    apply_rest_pose,
    shadow_updates::{ModelShadowSource, ModelShadowSources, RestSkinning},
    view_geometry::Bounds,
    Aabb, RenderModelSurface, RenderSourcePlacements, SceneRenderQueue, ShaderBuffer,
};

pub(super) type Affine = [[f32; 4]; 3];

/// Bindings and last submitted pose belong to one independently animated placement.
#[derive(Default)]
pub(super) struct SkinPublication {
    bound: Option<(std::ops::Range<usize>, Handle<ShaderBuffer>)>,
    posed: Option<Arc<RestSkinning>>,
}

/// The caller computes the model-local palette; this publishes the same pose
/// to colour, shadow, mesh bounds and the placement's GPU palette.
#[allow(clippy::too_many_arguments)]
pub(super) fn publish_skin(
    placement_index: usize,
    model: &crate::bmd6::SkinModel,
    palette: Vec<Affine>,
    publication: &mut SkinPublication,
    meshes: &mut Assets<Mesh>,
    buffers: &mut Assets<ShaderBuffer>,
    queue: &mut SceneRenderQueue,
    sources: &mut ModelShadowSources,
    placements: &RenderSourcePlacements,
) {
    let Some(placement) = placements.0.get(placement_index) else {
        return;
    };
    let Some(source) = sources
        .0
        .iter_mut()
        .find(|s| s.placement == placement_index)
    else {
        return;
    };
    publish_target(
        placement,
        source,
        model.surfaces(),
        palette,
        publication,
        meshes,
        buffers,
        queue,
    );
}

/// Existing physics callers already have these references before evaluating a
/// pose, so they do not perform a second lookup or pose an absent source.
#[allow(clippy::too_many_arguments)]
pub(super) fn publish_target(
    placement: &crate::entities::PlacedModel,
    source: &mut ModelShadowSource,
    surfaces: &[crate::bmd6::SurfaceInfo],
    palette: Vec<Affine>,
    publication: &mut SkinPublication,
    meshes: &mut Assets<Mesh>,
    buffers: &mut Assets<ShaderBuffer>,
    queue: &mut SceneRenderQueue,
) {
    if publication.bound.is_some()
        && source.skinning.is_some()
        && publication
            .posed
            .as_ref()
            .is_some_and(|pose| pose.matrices == palette)
    {
        return;
    }
    let gpu_palette = || {
        ShaderBuffer::from(
            palette
                .iter()
                .map(|matrix| matrix.map(Vec4::from_array))
                .collect::<Vec<_>>(),
        )
    };
    let first_pose = publication.bound.is_none();
    let (instances, buffer) = publication
        .bound
        .get_or_insert_with(|| (source.instances.clone(), buffers.add(gpu_palette())));
    let mut bounds = Bounds::empty();
    for index in instances.clone() {
        let instance = &mut queue.instances[index];
        let handle = instance.mesh.clone();
        let Some(RenderModelSurface::Bmd6 { surface, .. }) = instance.source.map(|s| s.surface)
        else {
            continue;
        };
        let Some(info) = surfaces.get(surface) else {
            continue;
        };
        if info.skin_influences == 0 {
            continue;
        }
        let baked = instance.source.is_some_and(|s| s.world_baked);
        if let Some(mut mesh) = meshes.get_mut(&handle) {
            if apply_rest_pose(
                &mut mesh,
                info,
                &palette,
                info.skin_influences,
                placement,
                baked,
            )
            .is_ok()
            {
                if let Some(bevy::mesh::VertexAttributeValues::Float32x3(p)) =
                    mesh.attribute(Mesh::ATTRIBUTE_POSITION)
                {
                    let mut instance_bounds = Bounds::empty();
                    for &point in p {
                        let local = Vec3::from_array(point);
                        let world = if baked {
                            local
                        } else {
                            instance.transform.transform_point(local)
                        };
                        instance_bounds.add(world);
                        bounds.add(world);
                    }
                    instance.bounds = Aabb::from_min_max(instance_bounds.low, instance_bounds.high);
                }
            }
        }
    }
    if !first_pose {
        if let Some(mut gpu) = buffers.get_mut(&*buffer) {
            *gpu = gpu_palette();
        }
    }
    let posed = Arc::new(RestSkinning {
        palette: buffer.clone(),
        matrices: palette,
    });
    if bounds.points != 0 {
        source.bounds = game_bounds(Aabb::from_min_max(bounds.low, bounds.high));
    }
    publication.posed = Some(posed.clone());
    source.skinning = Some(Ok(posed));
}

fn game_bounds(bounds: Aabb) -> [[f32; 3]; 2] {
    let a = super::view_to_game(Vec3::from(bounds.min()));
    let b = super::view_to_game(Vec3::from(bounds.max()));
    [
        std::array::from_fn(|i| a[i].min(b[i])),
        std::array::from_fn(|i| a[i].max(b[i])),
    ]
}

///The same already-admitted owners that will publish CPU-skinned streams.
///No declaration/model acquisition or future scene/animation prediction.
pub(super) fn deformed_placements(
    machinery: Option<&super::machinery::AmbientMachinery>,
    interactions: Option<&super::interactions::Interactions>,
    placements: &[crate::entities::PlacedModel],
) -> hashbrown::HashSet<usize> {
    let mut deformed = machinery
        .map(|m| m.deformed_placements())
        .unwrap_or_default();
    if let Some(interactions) = interactions {
        for (index, placement) in placements.iter().enumerate() {
            if crate::bmd6::declaration_path(&placement.resource_path).is_some()
                && interactions
                    .actor_by_entity
                    .get(&placement.id)
                    .is_some_and(|&actor| {
                        interactions.actors[actor]
                            .definition
                            .steps
                            .iter()
                            .any(|step| {
                                step.animation.is_some() || step.transition_animation.is_some()
                            })
                    })
            {
                deformed.insert(index);
            }
        }
    }
    deformed
}
