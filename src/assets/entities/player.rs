//! The player character's component declarations, resolved from the
//! installed entity def (`models/characters/player/<character>/body.def`)
//! the way the entity spawns them: `m_componentDecls` entries merged by key
//! (`item_add` then `item_override`), `inheritedDecl` with its inheritance
//! chain, then `inlineDecl`.
use super::components::{atom, component_fields, overlay, Fields};
use super::{field, scope, Value};
use std::collections::HashMap;

#[derive(Clone, Debug, Default)]
pub struct PlayerDeclarations {
    pub ai_tampering_declared: bool,
    pub pickup_components: PickupComponents,
    pub physics: Vec<(String, Value)>,
    pub audio: Vec<(String, Value)>,
    /// Optional listener resolved in the same ordered entity/source pass.
    /// Retain errors for the listener consumer, matching the previous lazy read.
    pub audio_listener: Option<Result<crate::gameplay::sound::listener::Settings, String>>,
    pub camera: Vec<(String, Value)>,
    pub controller: Vec<(String, Value)>,
    pub attributes: Vec<(String, Value)>,
    pub autocrouch_sensor: Vec<(String, Value)>,
    pub lean_sensor: Vec<(String, Value)>,
    pub mantle_sensor: Vec<(String, Value)>,
    pub ranged_target_sensor: Vec<(String, Value)>,
    pub rune_charms_sensor: Vec<(String, Value)>,
    pub blink_mantle_sensor: Vec<(String, Value)>,
    pub grapple_sensor: Vec<(String, Value)>,
    pub grapple_to_mantle_sensor: Vec<(String, Value)>,
    pub health: Vec<(String, Value)>,
    pub mana: Vec<(String, Value)>,
    pub chaos: Vec<(String, Value)>,
    /// Shared power-system and mark inputs, resolved with the player's other
    /// components; consumers project typed runtime data before source release.
    pub powers: Vec<(String, Value)>,
    pub outsider_mark: Vec<(String, Value)>,
    pub adrenaline: Vec<(String, Value)>,
    pub breath: Vec<(String, Value)>,
    pub body: Vec<(String, Value)>,
    /// The character's inherited player FX manager, including swimming FX.
    pub fx: Vec<(String, Value)>,
    /// The state machine's startup mode.
    pub mode: Vec<(String, Value)>,
    /// The mode's `m_states`: (decl kind, resolved fields).
    pub states: Vec<(String, Vec<(String, Value)>)>,
    /// Swimming is a separate authored player mode, with its own state decls.
    pub swimming_mode: Vec<(String, Value)>,
    pub swimming_states: Vec<(String, Vec<(String, Value)>)>,
    /// The body model's `locomotionDecl`.
    pub locomotion: Vec<(String, Value)>,
    /// The body model's `animBasicDecl` (the additives node's list).
    pub additives: Vec<(String, Value)>,
    pub body_model: String,
}

/// Only these values survive player declaration preparation. The crafting
/// component's presence enables 4362a0. NewGamePlus supplies 6156e0's price.
#[derive(Clone, Copy, Debug, Default)]
pub struct PickupComponents {
    pub crafting: bool,
    pub duplicate_blueprint_coins: i32,
}

/// Temporary setup owner for the same immutable player declaration tree.
/// Original resource lookup 1400607f0 reuses acquired declaration identities.
#[derive(Default)]
pub(crate) struct DeclarationSource {
    cached: Option<(u64, String, bool, PlayerDeclarations)>,
}
impl DeclarationSource {
    fn can_share(catalog: &crate::archive::Catalog) -> bool {
        !catalog.has_overlays()
    }
    fn matches(&self, catalog: &crate::archive::Catalog, character: &str, require_full: bool) -> bool {
        Self::can_share(catalog) && self.cached.as_ref().is_some_and(|(id, name, full, _)|
            *id == catalog.identity() && name == character && (!require_full || *full))
    }
    pub(crate) fn full<'a>(&'a mut self, catalog: &crate::archive::Catalog, character: &str)
        -> Result<std::borrow::Cow<'a, PlayerDeclarations>, String>
    {
        if !self.matches(catalog, character, true) {
            let trace = std::env::var_os("DH2_PLAYER_DECL_READ_TRACE").is_some();
            let baseline = std::env::var_os("DH2_PLAYER_DECL_READ_BASELINE").is_some();
            let mut value = player_declarations_with_listener(character, Self::can_share(catalog) && !baseline, |path| {
                if trace && player_listener_trace_path(path) { eprintln!("PLAYER_DECL_READ owner=bundle character={character} path={path}"); }
                Ok(catalog.read(path).map_err(|error| error.to_string())?
                    .map(super::owned_declaration_text))
            })?;
            // Keep the public parser complete, and only compact this private
            // setup copy after every authored declaration has been resolved.
            let state_trace = std::env::var_os("DH2_PLAYER_STATE_RETAIN_TRACE").is_some();
            let state_baseline = std::env::var_os("DH2_PLAYER_STATE_RETAIN_BASELINE").is_some();
            let before = state_trace.then(|| (value.states.len(), state_tree_capacity(&value.states)));
            if !state_baseline {
                value.states.retain(|(kind, _)| crate::gameplay::player::decls::retains_default_state(kind));
            }
            if let Some((before_records, before_bytes)) = before {
                let after_bytes = state_tree_capacity(&value.states);
                eprintln!("PLAYER_STATE_RETAIN character={character} baseline={} before_records={before_records} retained_records={} before_capacity_bytes={before_bytes} retained_capacity_bytes={after_bytes}",
                    u8::from(state_baseline), value.states.len());
            }
            if Self::can_share(catalog) {
                self.cached = Some((catalog.identity(), character.to_owned(), true, value));
            } else {
                self.cached = None;
                return Ok(std::borrow::Cow::Owned(value));
            }
        }
        Ok(std::borrow::Cow::Borrowed(&self.cached.as_ref().unwrap().3))
    }
    pub(crate) fn screen<'a>(&'a mut self, catalog: &crate::archive::Catalog, character: &str)
        -> Result<std::borrow::Cow<'a, PlayerDeclarations>, String>
    {
        if !self.matches(catalog, character, false) { return self.full(catalog, character); }
        Ok(std::borrow::Cow::Borrowed(&self.cached.as_ref().unwrap().3))
    }
    /// After the player/arms consumers finish, the later screen effect only
    /// needs FX and controller fields. Drop every other generic subtree.
    pub(crate) fn keep_screen_inputs(&mut self) {
        let Some((id, name, full, mut value)) = self.cached.take() else { return; };
        if full {
            let fx = std::mem::take(&mut value.fx);
            let controller = std::mem::take(&mut value.controller);
            value = PlayerDeclarations { fx, controller, ..Default::default() };
        }
        self.cached = Some((id, name, false, value));
    }
}

/// Owned capacities for this temporary subtree, including retained vector
/// backing; excludes allocator metadata, shared sources and process RSS.
fn state_tree_capacity(states: &Vec<(String, Vec<(String, Value)>)>) -> usize {
    states.capacity() * std::mem::size_of::<(String, Vec<(String, Value)>)>()
        + states.iter().map(|(kind, fields)| kind.capacity() + super::fields_storage_bytes(fields)).sum::<usize>()
}

/// Narrow setup diagnostic: only the exact sources shared by body and listener.
pub(crate) fn player_listener_trace_path(path: &str) -> bool {
    path.starts_with("generated/decls/entitydef/models/characters/player/") && path.ends_with("/body.def.decl")
        || path.starts_with("generated/decls/cpntaudiolistener/")
}

pub(crate) fn component_entries(chain: &[Fields]) -> Result<Vec<(String, Fields)>, String> {
    let mut list = super::processed_decl::ComponentList::default();
    for (index,fields) in chain.iter().enumerate() {
        list.apply(fields, false, &format!("runtime component layer {index}"))?;
    }
    list.into_components("runtime entity component list")
}

/// Resolve one optional component through entity and component inheritance.
/// Audio owners use this for body and bound arm declarations alike.
pub fn entity_component(entity: &str, kind: &str,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>) -> Result<Option<Fields>, String>
{
    let chain = entity_chain(entity, &mut read)?;
    entity_component_from_chain(&chain, kind, read)
}

/// Dynamic entity families prepare their actual descriptor once and resolve
/// their component from that same retained chain, without reading it twice.
pub(crate) fn entity_component_from_chain(chain: &[Fields], kind: &str,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>) -> Result<Option<Fields>, String> {
    let entries = component_entries(chain)?;
    let mut result = None;
    let mut cache = HashMap::new();
    for (_, entry) in entries {
        let Some(name) = atom(&entry, "inheritedDecl").filter(|name| kind_of(name) == Some(kind)) else { continue };
        let mut fields = component_fields(kind, name, 0, &mut cache, &mut read)?;
        if let Some(inline) = scope(field(&entry, "inlineDecl")) { overlay(&mut fields, inline); }
        result = Some(fields);
    }
    Ok(result)
}

/// Resolve matching component declarations in their inherited entity slot
/// order, sharing the same component-declaration cache for the whole entity.
pub fn entity_components_with_prefix(entity: &str, prefix: &str,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>) -> Result<Vec<(String, Fields)>, String>
{
    let entries = component_entries(&entity_chain(entity, &mut read)?)?;
    let mut cache = HashMap::new();
    let mut result = Vec::new();
    for (_, entry) in entries {
        let Some(name) = atom(&entry, "inheritedDecl") else { continue };
        let Some(kind) = kind_of(name).filter(|kind| kind.starts_with(prefix)) else { continue };
        let mut fields = component_fields(kind, name, 0, &mut cache, &mut read)?;
        if let Some(inline) = scope(field(&entry, "inlineDecl")) { overlay(&mut fields, inline); }
        result.push((kind.to_owned(), fields));
    }
    Ok(result)
}

/// The components the player locomotion reads.
const PLAYER_COMPONENTS: [&str; 24] = [
    "cpntnewgameplus",
    "cpntplayerphysics",
    "cpntaudio",
    "cpntplayercamera",
    "cpntplayercontroller",
    "cpntattributesplayer",
    "cpntplayerstatemachine",
    "cpntplayersensorautocrouch",
    "cpntplayersensorlean",
    "cpntplayerbody",
    "cpntplayersensormantle",
    "cpntplayersensorrangedtarget",
    "cpntplayersensorrunecharms",
    "cpntplayersensorblinktomantle",
    "cpntplayersensorgrapple",
    "cpntplayersensorgrappletomantle",
    "cpnthealthevolved",
    "cpntmana",
    "cpntplayerchaos",
    "cpntadrenaline",
    "cpntplayerbreath",
    "cpntplayerfxmanager",
    "cpntplayerpowersystem",
    "cpntplayeroutsidermark",
];

fn kind_of(name: &str) -> Option<&str> {
    name.rsplit_once('.').map(|(_, kind)| kind)
}

/// The entity def chain from the root ancestor to `name`.
pub(crate) fn entity_chain(name: &str, read: &mut impl FnMut(&str) -> Result<Option<String>, String>) -> Result<Vec<Fields>, String> {
    let mut chain = Vec::new();
    let mut active = std::collections::HashSet::new();
    let mut next = Some(name.to_owned());
    while let Some(name) = next.take() {
        let path = format!("generated/decls/entitydef/{name}.decl");
        if !active.insert(path.replace('\\', "/").to_ascii_lowercase()) {
            return Err(format!("entity def inheritance cycle at {name}"));
        }
        let source = read(&path)?.ok_or_else(|| format!("entity def missing: {path}"))?;
        let fields = super::parse_declaration(&source).map_err(|error| format!("{path}: {error}"))?;
        next = atom(&fields, "inherit").map(str::to_owned);
        chain.push(fields);
    }
    chain.reverse();
    Ok(chain)
}

fn list_items(fields: &[(String, Value)], name: &str) -> Vec<String> {
    let Some(list) = scope(field(fields, name)) else { return Vec::new() };
    let mut items: Vec<(usize, String)> = list
        .iter()
        .filter_map(|(key, value)| {
            let index = key.strip_prefix("item[")?.strip_suffix(']')?.parse().ok()?;
            match value {
                Value::Atom(text) => Some((index, text.trim_matches('"').to_owned())),
                _ => None,
            }
        })
        .collect();
    items.sort_by_key(|(index, _)| *index);
    items.into_iter().map(|(_, text)| text).collect()
}

/// A `kind` decl resolved through its `inherit` chain with the `edit`
/// overlays (as the player components are).
pub fn resolved_decl(kind: &str, name: &str, mut read: impl FnMut(&str) -> Result<Option<String>, String>) -> Result<Vec<(String, Value)>, String> {
    component_fields(kind, name, 0, &mut HashMap::new(), &mut read)
}

pub fn player_declarations(
    character: &str,
    read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<PlayerDeclarations, String> {
    player_declarations_with_listener(character, true, read)
}

pub(crate) fn body_definition(character: &str) -> String {
    format!("models/characters/player/{character}/body.def")
}

fn player_declarations_with_listener(
    character: &str, include_listener: bool,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<PlayerDeclarations, String> {
    let entity = body_definition(character);
    let chain = entity_chain(&entity, &mut read)?;
    let entries = component_entries(&chain)?;
    let mut body_model = String::new();
    let ai_tampering_declared = entries.iter().any(|(_, entry)|
        atom(entry, "inheritedDecl").is_some_and(|name| kind_of(name) == Some("cpntaitampering")));
    let crafting = entries.iter().any(|(_, entry)|
        atom(entry, "inheritedDecl").is_some_and(|name| kind_of(name) == Some("cpntbonecharmcrafting")));
    for fields in &chain {
        let Some(edit) = scope(field(fields, "edit")) else { continue };
        if let Some(model) = scope(field(edit, "renderModelInfo")).and_then(|info| atom(info, "model")) {
            body_model = model.to_owned();
        }
    }
    let mut cache = HashMap::new();
    let mut resolved: HashMap<String, Fields> = HashMap::new();
    let mut listener_fields: Option<Result<Fields, String>> = None;
    for (_, entry) in &entries {
        let Some(name) = atom(entry, "inheritedDecl") else { continue };
        if include_listener && kind_of(name) == Some("cpntaudiolistener") {
            if !listener_fields.as_ref().is_some_and(Result::is_err) {
                listener_fields = Some(component_fields("cpntaudiolistener", name, 0, &mut cache, &mut read)
                    .map(|mut fields| {
                        if let Some(inline) = scope(field(entry, "inlineDecl")) { overlay(&mut fields, inline); }
                        fields
                    }));
            }
            continue;
        }
        let Some(kind) = kind_of(name).filter(|kind| PLAYER_COMPONENTS.contains(kind)) else { continue };
        let mut fields = component_fields(kind, name, 0, &mut cache, &mut read)?;
        if let Some(inline) = scope(field(entry, "inlineDecl")) {
            overlay(&mut fields, inline);
        }
        resolved.insert(kind.to_owned(), fields);
    }
    let audio_listener = listener_fields.map(|fields| fields.and_then(|fields|
        crate::gameplay::sound::listener::Settings::read(&fields)));
    let pickup_components = PickupComponents {
        crafting,
        // 4b9550 initializes the declaration price to zero.
        duplicate_blueprint_coins: resolved.remove("cpntnewgameplus")
            .as_ref().and_then(|fields| atom(fields, "m_blueprintCoins"))
            .unwrap_or("0").parse().map_err(|_| "invalid m_blueprintCoins")?,
    };
    let mut take = |kind: &str| resolved.remove(kind).ok_or_else(|| format!("{entity} has no {kind} component"));
    let physics = take("cpntplayerphysics")?;
    let audio = take("cpntaudio")?;
    let camera = take("cpntplayercamera")?;
    let controller = take("cpntplayercontroller")?;
    let attributes = take("cpntattributesplayer")?;
    let autocrouch_sensor = take("cpntplayersensorautocrouch")?;
    let lean_sensor = take("cpntplayersensorlean")?;
    let mantle_sensor = take("cpntplayersensormantle")?;
    let ranged_target_sensor = take("cpntplayersensorrangedtarget")?;
    let rune_charms_sensor = take("cpntplayersensorrunecharms")?;
    let health = take("cpnthealthevolved")?;
    let mana = take("cpntmana")?;
    let chaos = take("cpntplayerchaos")?;
    let powers = take("cpntplayerpowersystem")?;
    let outsider_mark = take("cpntplayeroutsidermark")?;
    let adrenaline = take("cpntadrenaline")?;
    let breath = take("cpntplayerbreath")?;
    let body = take("cpntplayerbody")?;
    let fx = take("cpntplayerfxmanager")?;
    let machine = take("cpntplayerstatemachine")?;
    // Character-specific sensors are optional in the shared player bundle;
    // the actual owned power requires its own sensor before admission.
    let blink_mantle_sensor = resolved.remove("cpntplayersensorblinktomantle").unwrap_or_default();
    let grapple_sensor = resolved.remove("cpntplayersensorgrapple").unwrap_or_default();
    let grapple_to_mantle_sensor = resolved.remove("cpntplayersensorgrappletomantle").unwrap_or_default();
    let startup = atom(&machine, "m_startupModeId").unwrap_or("PLAYER_MODE_DEFAULT").to_owned();
    let mut mode = None;
    let mut swimming_mode = None;
    for name in list_items(&machine, "m_modes") {
        let fields = component_fields("playermode", &name, 0, &mut cache, &mut read)?;
        if atom(&fields, "m_id") == Some(startup.as_str()) {
            mode = Some(fields.clone());
        }
        if atom(&fields, "m_id") == Some("PLAYER_MODE_SWIM") {
            swimming_mode = Some(fields);
        }
        if mode.is_some() && swimming_mode.is_some() {
            break;
        }
    }
    let mode = mode.ok_or_else(|| format!("{entity}: startup mode {startup} not found"))?;
    let mut states = Vec::new();
    for name in list_items(&mode, "m_states") {
        let Some(kind) = kind_of(&name) else { continue };
        states.push((kind.to_owned(), component_fields(kind, &name, 0, &mut cache, &mut read)?));
    }
    let swimming_mode = swimming_mode.unwrap_or_default();
    let mut swimming_states = Vec::new();
    for name in list_items(&swimming_mode, "m_states") {
        let Some(kind) = kind_of(&name) else { continue };
        //8642c0 acquires each mode's actual declarations. SWIM also authors
        //UsePower/Blinking and shared action/equipment states; their typed
        //runtime admission remains the supported-state decoder's decision.
        swimming_states.push((kind.to_owned(), component_fields(kind, &name, 0, &mut cache, &mut read)?));
    }
    let locomotion = match md6_decl(&body_model, "locomotionDecl", &mut read)? {
        Some(name) => component_fields("playerlocomotion", &name, 0, &mut cache, &mut read)?,
        None => Vec::new(),
    };
    let additives = match md6_decl(&body_model, "animBasicDecl", &mut read)? {
        Some(name) => component_fields("animbasic", &name, 0, &mut cache, &mut read)?,
        None => Vec::new(),
    };
    Ok(PlayerDeclarations { ai_tampering_declared, pickup_components, physics, audio, audio_listener, camera, controller, attributes, autocrouch_sensor, lean_sensor, mantle_sensor, ranged_target_sensor, rune_charms_sensor, blink_mantle_sensor, grapple_sensor, grapple_to_mantle_sensor, health, mana, chaos, powers, outsider_mark, adrenaline, breath, body, fx, mode,
 states, swimming_mode, swimming_states, locomotion, additives, body_model })

}

/// What the body component's start puts on screen for the first-person view.
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerViewModels {
    /// The left and right arm entities' `renderModelInfo.model`
    /// (arkDeclCpntPlayerBody m_leftArm / m_rightArm `m_entity`, spawned by
    /// FUN_140770560). None when the part has no entity.
    pub arms: [Option<String>; 2],
    /// Materials restored on the body model while its legs are visible
    /// (FUN_140776e60's decl+0x148 list).
    pub visible_legs_materials: Vec<String>,
    /// `r_playerDepthHack` after FUN_1407724f0: the body decl's m_depthHack
    /// (+0x1f8, ctor 5.0) when positive, otherwise the cvar's default 0.
    pub depth_hack: f32,
}

/// arkDeclCpntPlayerBody m_depthHack constructor value.
const BODY_DEPTH_HACK: f32 = 5.0;

/// The arm models and depth hack from the resolved body component.
pub fn player_view_models(
    body: &[(String, Value)],
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<PlayerViewModels, String> {
    let mut arms = [None, None];
    for (arm, part) in arms.iter_mut().zip(["m_leftArm", "m_rightArm"]) {
        let Some(entity) = scope(field(body, part)).and_then(|part| atom(part, "m_entity")) else {
            continue;
        };
        for fields in entity_chain(entity, &mut read)? {
            if let Some(model) = scope(field(&fields, "edit"))
                .and_then(|edit| scope(field(edit, "renderModelInfo")))
                .and_then(|info| atom(info, "model"))
            {
                *arm = Some(model.to_owned());
            }
        }
    }
    let decl = match atom(body, "m_depthHack") {
        Some(text) => text.parse::<f32>().map_err(|e| format!("body m_depthHack {text}: {e}"))?,
        None => BODY_DEPTH_HACK,
    };
    Ok(PlayerViewModels {
        arms,
        visible_legs_materials: list_items(body, "m_visibleLegsMaterials"),
        depth_hack: if decl > 0.0 { decl } else { 0.0 },
    })
}

/// A decl named by the md6 declaration (`locomotionDecl`, `animBasicDecl`),
/// inherited through `inherit`.
fn md6_decl(model: &str, key: &str, read: &mut impl FnMut(&str) -> Result<Option<String>, String>) -> Result<Option<String>, String> {
    let Some(stem) = model.strip_suffix(".md6") else { return Ok(None) };
    let mut path = format!("generated/decls/md6def/{stem}.md6.decl");
    let mut active = std::collections::HashSet::new();
    loop {
        if !active.insert(path.replace('\\', "/").to_ascii_lowercase()) {
            return Err(format!("{model}: md6 declaration inheritance cycle at {path}"));
        }
        let Some(source) = read(&path)? else { return Ok(None) };
        let tokens = super::declaration_lexemes(&source)?;
        if let Some(i) = tokens.iter().position(|t| *t == key) {
            return Ok(tokens.get(i + 1).map(|t| t.trim_matches('"').to_owned()));
        }
        let Some(i) = tokens.iter().position(|t| *t == "inherit") else { return Ok(None) };
        let Some(parent) = tokens.get(i + 1) else { return Ok(None) };
        path = format!("generated/decls/md6def/{}.md6.decl", parent.trim_matches('"').trim_end_matches(".md6"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arm_models_come_from_the_part_entity_defs() {
        let read = |path: &str| -> Result<Option<String>, String> {
            Ok(match path {
                "generated/decls/entitydef/models/characters/player/base/left_arm.def.decl" => {
                    Some("{ edit = { renderModelInfo = { noShadows = true; } } }".into())
                }
                "generated/decls/entitydef/models/characters/player/corvo/left_arm.def.decl" => Some(
                    "{ inherit = \"models/characters/player/base/left_arm.def\"; edit = { renderModelInfo = { model = \"models/characters/player/corvo/left_arm.md6\"; m_castShadows = false; } } }".into(),
                ),
                _ => None,
            })
        };
        let body = super::super::parse_declaration(
            "{ m_leftArm = { m_entity = \"models/characters/player/corvo/left_arm.def\"; m_bindTag = \"left_arm_attach_tag\"; } m_rightArm = { m_bindTag = \"right_arm_attach_tag\"; } }",
        )
        .unwrap();
        let view = player_view_models(&body, read).unwrap();
        assert_eq!(view.arms, [Some("models/characters/player/corvo/left_arm.md6".into()), None]);
        // An unauthored m_depthHack keeps the constructor's 5.0.
        assert_eq!(view.depth_hack, 5.0);
        let zero = super::super::parse_declaration("{ m_depthHack = 0; }").unwrap();
        assert_eq!(player_view_models(&zero, read).unwrap().depth_hack, 0.0);
    }
}
