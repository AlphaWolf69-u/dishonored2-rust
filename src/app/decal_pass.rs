//! Host submission for ordinary decals: preserve their blending and batching,
//! but draw them in the game's opaque interval, before atmosphere composition.
use hashbrown::{HashMap, HashSet};
use super::DecalMaterial;
use bevy::{
    camera::{MainPassResolutionOverride, Viewport},
    core_pipeline::{
        core_3d::{main_opaque_pass_3d, main_transparent_pass_3d, Transparent3d},
        Core3d, Core3dSystems,
    },
    prelude::*,
    render::{
        camera::ExtractedCamera,
        render_phase::{SortedRenderPhase, ViewSortedRenderPhases},
        render_resource::{RenderPassDescriptor, StoreOp},
        renderer::{RenderContext, ViewQuery},
        sync_world::MainEntity,
        view::{ExtractedView, RetainedViewEntity, ViewDepthTexture, ViewTarget},
        Extract, ExtractSchedule, Render, RenderApp, RenderSystems,
    },
};
use std::collections::{};

pub(super) struct DecalPassPlugin;
impl Plugin for DecalPassPlugin {
    fn build(&self, app: &mut App) {
        let Some(render) = app.get_sub_app_mut(RenderApp) else {
            return;
        };
        render
            .init_resource::<DecalEntities>()
            .init_resource::<DecalPhases>()
            .add_systems(ExtractSchedule, extract)
            .add_systems(
                Render,
                partition.in_set(RenderSystems::PrepareBindGroups).before(
                    crate::rendering::bevy_backend::alpha_depth_scene::AlphaDepthPreparation,
                ),
            )
            .add_systems(Render, restore.in_set(RenderSystems::Cleanup))
            .add_systems(
                Core3d,
                draw.in_set(Core3dSystems::MainPass)
                    .after(main_opaque_pass_3d)
                    .before(main_transparent_pass_3d)
                    .before(crate::rendering::bevy_backend::fog_scene::AtmosphereDepthPass),
            );
    }
}

#[derive(Resource, Default)]
struct DecalEntities(HashSet<MainEntity>);
#[derive(Resource, Default)]
struct DecalPhases(HashMap<RetainedViewEntity, SortedRenderPhase<Transparent3d>>);

fn extract(
    mut decals: ResMut<DecalEntities>,
    entities: Extract<Query<(Entity, &MeshMaterial3d<DecalMaterial>)>>,
    materials: Extract<Res<Assets<DecalMaterial>>>,
) {
    decals.0.clear();
    decals
        .0
        .extend(entities.iter().filter_map(|(entity, handle)| {
            materials
                .get(&handle.0)
                .is_some_and(|m| m.extension.surface.misc.w & (1 << 9) != 0)
                .then_some(MainEntity::from(entity))
        }));
}

fn copy_item(item: &Transparent3d) -> Transparent3d {
    Transparent3d {
        sorting_info: item.sorting_info,
        distance: item.distance,
        pipeline: item.pipeline,
        entity: item.entity,
        draw_function: item.draw_function,
        batch_range: item.batch_range.clone(),
        extra_index: item.extra_index.clone(),
        indexed: item.indexed,
    }
}

fn partition(
    decals: Res<DecalEntities>,
    mut early: ResMut<DecalPhases>,
    mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>,
) {
    early.0.clear();
    for (view, phase) in phases.iter_mut() {
        let mut selected = SortedRenderPhase::default();
        let mut index = 0;
        while index < phase.items.len() {
            let item = &phase.items[index];
            let count = item.batch_range.len().max(1);
            if !item.batch_range.is_empty() && decals.0.contains(&item.entity.1) {
                // Keep every batch member so SortedRenderPhase's instance-count
                // skip remains valid. The pipeline key separates decal routes.
                for member in index..index + count {
                    let item = &mut phase.items[member];
                    selected.add_retained(copy_item(item));
                    item.batch_range = 0..0;
                }
            }
            index += count;
        }
        if !selected.items.is_empty() {
            early.0.insert(*view, selected);
        }
    }
}

fn restore(mut phases: ResMut<ViewSortedRenderPhases<Transparent3d>>, early: Res<DecalPhases>) {
    // The host phase retains items across frames. Restore only the per-frame
    // draw ranges after submission; visibility and material ownership stay there.
    for (view, selected) in &early.0 {
        if let Some(phase) = phases.get_mut(view) {
            for (key, item) in &selected.items {
                if let Some(retained) = phase.items.get_mut(key) {
                    retained.batch_range = item.batch_range.clone();
                }
            }
        }
    }
}

fn draw(
    world: &World,
    view: ViewQuery<(
        &ExtractedCamera,
        &ExtractedView,
        &ViewTarget,
        &ViewDepthTexture,
        Option<&MainPassResolutionOverride>,
    )>,
    decals: Res<DecalPhases>,
    mut context: RenderContext,
) {
    let entity = view.entity();
    let (camera, extracted, target, depth, resolution_override) = view.into_inner();
    let Some(phase) = decals.0.get(&extracted.retained_view_entity) else {
        return;
    };
    let mut pass = context.begin_tracked_render_pass(RenderPassDescriptor {
        label: Some("opaque decals before atmosphere"),
        color_attachments: &[Some(target.get_color_attachment())],
        depth_stencil_attachment: Some(depth.get_attachment(StoreOp::Store)),
        ..Default::default()
    });
    if let Some(viewport) =
        Viewport::from_viewport_and_override(camera.viewport.as_ref(), resolution_override)
    {
        pass.set_camera_viewport(&viewport);
    }
    if let Err(error) = phase.render(&mut pass, world, entity) {
        error!("Decal submission failed: {error:?}");
    }
}

