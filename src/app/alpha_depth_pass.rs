//! Associate admitted alpha-depth materials with the actual rendered instances.
use std::sync::Arc;

use bevy::{
    prelude::*,
    render::{sync_world::MainEntity, Extract, ExtractSchedule, RenderApp},
};

use super::{material_loading::alpha::AlphaDepthMaterials, RenderModelSurface, SceneRenderQueue};
use crate::rendering::bevy_backend::{
    alpha_depth_scene::{AlphaDepthSources, AlphaSurface},
    camera_scene::FxPublication,
    particle_meshes::ParticleMeshProxy,
};
pub(super) struct AlphaDepthPassPlugin;
impl Plugin for AlphaDepthPassPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<AlphaDepthMaterials>();
        if let Some(render) = app.get_sub_app_mut(RenderApp) {
            render.add_systems(ExtractSchedule, extract);
        }
    }
}
fn extract(
    mut sources: ResMut<AlphaDepthSources>,
    scene: Extract<Option<Res<SceneRenderQueue>>>,
    materials: Extract<Res<AlphaDepthMaterials>>,
    particles: Extract<
        Query<(
            Entity,
            &ParticleMeshProxy,
            &super::particle_surface::ParticleSurfaceAlpha,
        )>,
    >,
    effects: Extract<Res<FxPublication>>,
    mut candidates: Local<(usize, usize, Vec<usize>)>,
) {
    let Some(scene) = scene.as_ref() else {
        if sources.0.capacity() != 0 {
            sources.0 = Default::default();
        }
        if candidates.2.capacity() != 0 {
            *candidates = Default::default();
        }
        return;
    };
    sources.0.clear();
    if scene.is_added() {
        *candidates = Default::default();
    }
    // An instance's material never changes; instances are only appended and
    // the material table (blended materials only) is replaced whole. Index the
    // instances with a table entry once per (table, instance count) instead of
    // walking and hashing every scene instance each frame.
    let key = (Arc::as_ptr(&materials.0) as usize, scene.instances.len());
    if (candidates.0, candidates.1) != key {
        let indices: Vec<usize> = scene
            .instances
            .iter()
            .enumerate()
            .filter(|(_, instance)| materials.0.contains_key(&instance.material))
            .map(|(index, _)| index)
            .collect();
        info!(
            candidates = indices.len(),
            instances = scene.instances.len(),
            "Alpha-depth candidate instances indexed"
        );
        *candidates = (key.0, key.1, indices);
    }
    for &index in &candidates.2 {
        let instance = &scene.instances[index];
        let Some(entity) = instance.entity.filter(|_| instance.visible) else {
            continue;
        };
        let Some(routes) = materials.0.get(&instance.material) else {
            continue;
        };
        let source = surface_for(instance, routes);
        sources.0.insert(MainEntity::from(entity), source);
    }
    let Some((_, draws)) = effects
        .world_meshes()
        .filter(|(_, draws)| !draws.is_empty())
    else {
        return;
    };
    for (entity, proxy, surface) in &particles {
        if draws.iter().any(|draw| {
            !draw.instances.is_empty()
                && draw.source == proxy.source
                && draw.material == proxy.material
        }) {
            sources
                .0
                .insert(MainEntity::from(entity), (*surface.0).clone());
        }
    }
}

///One source-bank policy for actual draws and program-only admission.
pub(super) fn surface_for(
    instance: &super::RenderInstance,
    routes: &[AlphaSurface; 3],
) -> AlphaSurface {
    let unresolved = |error: &str| AlphaSurface {
        depth: Err(error.into()),
        hair: routes[0].hair,
        lit: Err(error.into()),
    };
    let source = match instance.source.map(|s| s.surface) {
        Some(RenderModelSurface::World { .. }) => routes[2].clone(),
        Some(RenderModelSurface::Bmodel { .. }) => routes[0].clone(),
        Some(RenderModelSurface::Bmd6 {
            skin_influences: 0, ..
        }) => routes[0].clone(),
        Some(RenderModelSurface::Bmd6 { .. }) if routes[0] == routes[1] => routes[0].clone(),
        Some(RenderModelSurface::Bmd6 { .. }) => {
            unresolved("alpha-depth optional mesh bank association unresolved")
        }
        None => unresolved("alpha-depth instance source unavailable"),
    };
    source
}
