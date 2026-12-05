//! World FX event-graph declarations. Loading a graph does not activate its
//! effects: the event runtime must reach the authored Start input first.
use hashbrown::HashMap;

use super::{
    event_graph::{parse_node, Node},
    field, scope, Document, Value,
};
pub mod actors;
pub mod declarations;

/// 79e100/17debb0: arkKisculeNodeFxParameters, before graph-input overrides.
#[derive(Clone, Debug)]
pub struct FxNodeParameters<E = String> {
    pub effect: Option<String>,
    pub location: Option<E>,
    pub tag: String,
    pub target: Option<E>,
    pub target_tag: String,
    pub duration_ms: i32,
    pub update_position: bool,
    pub dont_spawn_if_culled: bool,
    pub stop_on_target_removal: bool,
    pub stop_on_parent_removal: bool,
}
impl<E> Default for FxNodeParameters<E> {
    fn default() -> Self {
        Self {
            effect: None,
            location: None,
            tag: String::new(),
            target: None,
            target_tag: String::new(),
            duration_ms: -1,
            update_position: false,
            dont_spawn_if_culled: false,
            stop_on_target_removal: false,
            stop_on_parent_removal: true,
        }
    }
}
impl<E> FxNodeParameters<E> {
    pub fn map_entities<U>(self, mut map: impl FnMut(E) -> U) -> FxNodeParameters<U> {
        FxNodeParameters {
            effect: self.effect,
            location: self.location.map(&mut map),
            tag: self.tag,
            target: self.target.map(map),
            target_tag: self.target_tag,
            duration_ms: self.duration_ms,
            update_position: self.update_position,
            dont_spawn_if_culled: self.dont_spawn_if_culled,
            stop_on_target_removal: self.stop_on_target_removal,
            stop_on_parent_removal: self.stop_on_parent_removal,
        }
    }
}
impl FxNodeParameters {
    pub fn parse(fields: &[(String, Value)]) -> Result<Self, String> {
        let mut result = Self::default();
        for (name, value) in fields {
            let Value::Atom(value) = value else {
                return Err(format!("FX node parameter {name} requires an atom"));
            };
            let value = value.trim_matches('"');
            let reference = || {
                (!value.is_empty() && !value.eq_ignore_ascii_case("NULL")).then(|| value.to_owned())
            };
            let boolean = || match value {
                "true" => Ok(true),
                "false" => Ok(false),
                _ => Err(format!("invalid FX node boolean {name}")),
            };
            match name.as_str() {
                "m_fx" => result.effect = reference(),
                "m_location" => result.location = reference(),
                "m_tagName" => result.tag = value.to_owned(),
                "m_target" => result.target = reference(),
                "m_targetTagName" => result.target_tag = value.to_owned(),
                "m_duration" => {
                    result.duration_ms = value
                        .parse()
                        .map_err(|e| format!("FX node duration: {e}"))?
                }
                "m_updatePosition" => result.update_position = boolean()?,
                "m_dontSpawnIfCulled" => result.dont_spawn_if_culled = boolean()?,
                "m_stopOnTargetRemoval" => result.stop_on_target_removal = boolean()?,
                "m_stopOnParentRemoval" => result.stop_on_parent_removal = boolean()?,
                _ => return Err(format!("unknown FX node parameter {name}")),
            }
        }
        Ok(result)
    }
}

#[derive(Clone)]
pub struct FxGraph {
    pub owner: String,
    pub nodes: Vec<Node>,
    pub effects: HashMap<u32, FxNodeParameters>,
    pub variables: Vec<declarations::GraphVariable>,
}
impl FxGraph {
    pub fn node(&self, id: u32) -> Result<&Node, String> {
        self.nodes
            .iter()
            .find(|node| node.id == id)
            .ok_or_else(|| format!("missing node {id}"))
    }
}
fn child<'a>(fields: &'a [(String, Value)], name: &str) -> &'a [(String, Value)] {
    scope(field(fields, name)).unwrap_or(&[])
}
pub(super) fn parse_graph(owner: String, fields: &[(String, Value)]) -> Result<FxGraph, String> {
    let nodes = child(fields, "m_nodes")
        .iter()
        .filter(|(name, _)| name.starts_with("item["))
        .filter_map(|(_, value)| scope(Some(value)))
        .map(parse_node)
        .collect::<Result<Vec<_>, _>>()?;
    let effects = nodes
        .iter()
        .filter(|node| node.class == "arkKisculeNodeFx")
        .map(|node| FxNodeParameters::parse(&node.params).map(|parameters| (node.id, parameters)))
        .collect::<Result<HashMap<_, _>, _>>()?;
    let variables = super::event_graph::items(child(fields, "m_variables"))
        .map(|variable| declarations::GraphVariable {
            class: super::event_graph::atom(variable, "m_class")
                .unwrap_or("")
                .to_owned(),
            parameters: child(variable, "m_object").to_vec(),
        })
        .collect();
    Ok(FxGraph {
        owner,
        nodes,
        effects,
        variables,
    })
}

pub fn load(document: &Document) -> Result<Vec<std::sync::Arc<FxGraph>>, String> {
    load_with_entities(document, None)
}

/// Entity-owned graphs are admitted from the real spawned roster. Other map
/// roots retain the pre-existing FX projection until their entity is hosted.
pub(crate) fn load_with_entities(
    document: &Document,
    live: Option<&crate::gameplay::entity_lifetime::LiveEntities>,
) -> Result<Vec<std::sync::Arc<FxGraph>>, String> {
    let _tag = crate::platform::allocation_tags::tag("FX graph definitions");
    let mut result = Vec::new();
    for entity in document.definitions.iter().filter(|d| d.kind == "entity") {
        let fields = child(child(&entity.fields, "edit"), "m_kiscule");
        let relevant = super::event_graph::items(child(fields, "m_nodes")).any(|node|
            matches!(super::event_graph::atom(node, "m_name"),
                Some("arkKisculeNodeFx" | "arkKisculeNodeDeclInstance" | "arkKisculeNodeActionUsable" | "arkKisculeNodeActionInteractable" | "arkKisculeNodeChangePhysicsBehavior" | "arkKisculeNodeActionDamage" |
                    //63fa90 startup writers can live on componentless script
                    //actors. Retain their actual program before filtering its
                    //executable paths; current StoryFlag getters share its
                    //canonical world variable owner (5134e0/926e60).
                    "arkKisculeNodeStoryFlagBool" | "arkKisculeNodeStoryFlagInt" |
                    "arkKisculeNodeActionGameflowMission" | "arkKisculeNodeActionGameflowObjective" |
                    "arkKisculeNodeActionGameflowTask" | "arkKisculeNodeActionGameflowMarkerControl")));
        let managed = live.is_some_and(|live| {
            live.find(&entity.id).is_some_and(|id| {
                live.stage(id) == Some(crate::gameplay::entity_lifetime::Stage::Spawned)
            })
        });
        if relevant
            || (managed
                && (super::event_graph::items(child(fields, "m_nodes"))
                    .next()
                    .is_some()
                    || super::event_graph::items(child(fields, "m_variables"))
                        .next()
                        .is_some()))
        {
            result.push(std::sync::Arc::new(parse_graph(entity.id.clone(), fields)?));
        }
    }
    Ok(result)
}

///6cb0d0 resolves the actual entity header before its program variable. Only
///literal source-qualified names are demands; unknown runtime values cannot
///create a stand-in actor or a name-only program alias.
pub(crate) fn named_actor_targets<'a>(
    graphs: impl IntoIterator<Item = &'a FxGraph>,
) -> hashbrown::HashSet<String> {
    let mut targets = hashbrown::HashSet::new();
    for node in graphs.into_iter().flat_map(|graph| &graph.nodes) {
        if !matches!(
            node.class.as_str(),
            "arkKisculeNodeNamedVariableBool"
                | "arkKisculeNodeNamedVariableInt"
                | "arkKisculeNodeNamedVariableFloat"
                | "arkKisculeNodeNamedVariableVec3"
                | "arkKisculeNodeNamedVariableEntityReference"
        ) {
            continue;
        }
        if let Some((entity, name)) = super::event_graph::atom(&node.params, "m_variableName")
            .and_then(|name| name.split_once('/'))
        {
            if !entity.is_empty() && !name.is_empty() {
                targets.insert(entity.to_ascii_lowercase());
            }
        }
    }
    targets
}
pub(crate) fn actor_program(
    document: &Document,
    name: &str,
) -> Result<Option<std::sync::Arc<FxGraph>>, String> {
    let Some(entity) = document
        .definitions
        .iter()
        .find(|definition| definition.kind == "entity" && definition.id.eq_ignore_ascii_case(name))
    else {
        return Ok(None);
    };
    let fields = child(child(&entity.fields, "edit"), "m_kiscule");
    if super::event_graph::items(child(fields, "m_nodes"))
        .next()
        .is_none()
        && super::event_graph::items(child(fields, "m_variables"))
            .next()
            .is_none()
    {
        return Ok(None);
    }
    parse_graph(entity.id.clone(), fields).map(|graph| Some(std::sync::Arc::new(graph)))
}
