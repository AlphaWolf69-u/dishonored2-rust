//! Trigger declarations and their owning entities, before physics allocation.
use super::{
    components::{atom, entry_class, entry_fields},
    field, scope, Document,
};
use crate::gameplay::trigger_body::{
    trigger_shape_request, TriggerCollisionSettings, TriggerShapeRequest,
};
use hashbrown::HashMap;
#[path = "triggers/resources.rs"]
mod resources;
pub use resources::{TriggerAssets, TriggerShapeAsset};

pub struct TriggerBinding {
    pub entity_id: String,
    pub slot: String,
    pub collision: TriggerCollisionSettings,
    pub water_component: bool,
    pub wind_component: bool,
    pub scheduling: crate::gameplay::component_state::declaration::DeclarationScheduling,
}

pub struct TriggerPlacement {
    pub binding: TriggerBinding,
    pub position: [f32; 3],
    pub shape: TriggerShapeRequest,
}

/// Resolve every trigger's authored pose and resource recipe before allocating
/// a runtime body. `map` is the world's map name, without the `maps/` prefix.
pub fn trigger_placements(
    document: &Document,
    map: &str,
    read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<TriggerPlacement>, String> {
    let entities: HashMap<_, _> = document
        .definitions
        .iter()
        .filter(|d| d.kind == "entity")
        .map(|d| (d.id.as_str(), d))
        .collect();
    trigger_bindings(document, read)?
        .into_iter()
        .map(|binding| {
            let entity = entities
                .get(binding.entity_id.as_str())
                .ok_or_else(|| format!("trigger entity {} is absent", binding.entity_id))?;
            let edit = scope(field(&entity.fields, "edit"))
                .ok_or_else(|| format!("trigger entity {} has no edit scope", entity.id))?;
            let frame = super::spawn_frame(entity)?;
            // The scale is absent from 779530's shape recipe.
            let model = scope(field(edit, "renderModelInfo"))
                .and_then(|info| atom(info, "model"))
                .unwrap_or("");
            let shape = trigger_shape_request(model, map, &entity.id, frame.basis);
            Ok(TriggerPlacement {
                binding,
                position: frame.position,
                shape,
            })
        })
        .collect()
}

pub fn trigger_bindings(
    document: &Document,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<TriggerBinding>, String> {
    let declarations = document
        .definitions
        .iter()
        .filter(|d| d.kind == "component")
        .map(|d| (d.id.as_str(), d))
        .collect::<HashMap<_, _>>();
    let mut cache = HashMap::new();
    let mut result = Vec::new();
    for entity in document.definitions.iter().filter(|d| d.kind == "entity") {
        let Some(edit) = scope(field(&entity.fields, "edit")) else {
            continue;
        };
        let Some(components) = scope(field(edit, "m_componentDecls")) else {
            continue;
        };
        let entries: Vec<_> = components
            .iter()
            .filter(|(key, _)| key.starts_with("item_add["))
            .filter_map(|(key, value)| scope(Some(value)).map(|fields| (key, fields)))
            .collect();
        let classes: Vec<_> = entries
            .iter()
            .map(|(_, entry)| entry_class(entry, &declarations))
            .collect::<Result<_, _>>()?;
        let water_component = classes
            .iter()
            .any(|class| class.as_deref() == Some("cpntwater"));
        let wind_component = classes
            .iter()
            .any(|class| class.as_deref() == Some("cpntwind"));
        for (slot, entry) in entries {
            let Some(fields) =
                entry_fields(entry, "cpnttrigger", &declarations, &mut cache, &mut read)?
            else {
                continue;
            };
            let defaults = TriggerCollisionSettings::default();
            let flag = |name, default| -> Result<bool, String> {
                match atom(&fields, name) {
                    None => Ok(default),
                    Some("true") => Ok(true),
                    Some("false") => Ok(false),
                    Some(value) => Err(format!("{}: invalid trigger {name}={value}", entity.id)),
                }
            };
            result.push(TriggerBinding {
                entity_id: entity.id.clone(),
                slot: slot.clone(),
                water_component,
                wind_component,
                scheduling: super::components::scheduling(&fields,
                    crate::gameplay::component_state::declaration::DeclarationScheduling::from_base_flags(0))?,
                collision: TriggerCollisionSettings {
                    debris: flag("m_triggeredByDebris", defaults.debris)?,
                    rigid_bodies: flag("m_triggeredByRigidBodies", defaults.rigid_bodies)?,
                    npc_ragdolls: flag("m_triggeredByNpcRagdolls", defaults.npc_ragdolls)?,
                    npc_capsules: flag("m_triggeredByNpcCapsules", defaults.npc_capsules)?,
                    keyframed: flag("m_isKeyframed", defaults.keyframed)?,
                },
            });
        }
    }
    Ok(result)
}

