//! Authored model material changes (140798e60). Keep the existing model,
//! mesh, texture-streaming and render-queue owners.
use bevy::prelude::*;
use hashbrown::{HashMap, HashSet};

use super::{
    DecalMaterial, MaterialHandle, MaterialResolver, ProbeMaterial, RenderInstance,
    RenderModelSurface, ResolvedMaterial, SceneRenderQueue,
};
use crate::{
    assets::entities::PlacedModel, gameplay::effects::graph::material_change,
    rendering::bevy_backend::world_effects::WorldEffectDefinitions,
};

#[derive(Resource, Default)]
pub(super) struct Bindings {
    materials: HashMap<String, ResolvedMaterial>,
    draws: HashMap<String, Vec<(usize, usize)>>,
}

impl Bindings {
    pub(super) fn prepare(
        graphs: &WorldEffectDefinitions,
        placements: &[PlacedModel],
        draws: &[RenderInstance],
        resolver: &mut MaterialResolver<'_>,
    ) -> Result<Self, String> {
        let mut bindings = Self::default();
        let mut materials = HashSet::new();
        let mut targets = HashSet::new();
        for graph in graphs.graphs.iter().chain(
            graphs
                .declarations
                .declarations
                .iter()
                .filter_map(|value| value.as_ref().ok()),
        ) {
            for node in &graph.nodes {
                let Some(change) = material_change(&graph.nodes, node)? else {
                    continue;
                };
                if let Some((entity, material)) = change.single {
                    materials.insert(material);
                    targets.insert(entity);
                }
                materials.extend(change.overrides.into_iter().flatten());
                targets.extend(change.references.into_iter().flatten());
            }
        }
        if materials.is_empty() {
            return Ok(bindings);
        }
        let mut materials = materials.into_iter().collect::<Vec<_>>();
        materials.sort_unstable();
        for material in materials {
            if let Some(value) = resolver.get(&material, 0, [0.; 3]) {
                bindings.materials.insert(material, value);
            }
        }
        for (index, draw) in draws.iter().enumerate() {
            let (placement, slot) = match draw.source.map(|source| source.surface) {
                Some(RenderModelSurface::Bmodel { placement, surface })
                | Some(RenderModelSurface::Bmd6 {
                    placement, surface, ..
                }) => (placement, surface),
                _ => continue,
            };
            if let Some(model) = placements
                .get(placement)
                .filter(|model| targets.contains(&model.id))
            {
                bindings
                    .draws
                    .entry(model.id.clone())
                    .or_default()
                    .push((index, slot));
            }
        }
        Ok(bindings)
    }
}

pub(super) fn change(
    world: &mut World,
    name: &str,
    materials: &[Option<String>],
) -> Result<(), String> {
    let Some(bindings) = world.get_resource::<Bindings>() else {
        return Ok(());
    };
    let Some(draws) = bindings.draws.get(name) else {
        return Ok(());
    };
    let values = draws
        .iter()
        .filter_map(|&(draw, surface)| {
            let path = materials.get(surface)?.as_ref()?;
            Some(
                bindings
                    .materials
                    .get(path)
                    .map(|material| (draw, material.clone()))
                    .ok_or_else(|| format!("Graph replacement material {path} is not prepared")),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (index, material) in values {
        let front = {
            let mut queue = world.resource_mut::<SceneRenderQueue>();
            let draw = queue
                .instances
                .get_mut(index)
                .ok_or("Graph material draw index is out of range")?;
            if draw.material == material.handle {
                continue;
            }
            if !matches!(
                (&draw.material, &material.handle),
                (MaterialHandle::Probe(_), MaterialHandle::Probe(_))
                    | (MaterialHandle::Decal(_), MaterialHandle::Decal(_))
            ) {
                return Err(format!(
                    "Graph material change for {name} requires a render route change"
                ));
            }
            draw.material = material.handle.clone();
            draw.diffuse_image_slot = material.diffuse_image_slot;
            draw.entity
        };
        if let Some(entity) = front {
            let mut draw = world
                .get_entity_mut(entity)
                .map_err(|_| "Graph material draw retired before publication")?;
            match material.handle {
                MaterialHandle::Probe(handle) => {
                    draw.insert(MeshMaterial3d::<ProbeMaterial>(handle));
                }
                MaterialHandle::Decal(handle) => {
                    draw.insert(MeshMaterial3d::<DecalMaterial>(handle));
                }
                _ => unreachable!("graph material route checked"),
            }
        }
    }
    Ok(())
}
