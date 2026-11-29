//! Shared component declaration inheritance and inline field overlays.
use super::{field, parse_declaration, scope, Definition, Value};
use hashbrown::HashMap;
pub(crate) type Fields = Vec<(String, Value)>;

///Canonical serialized uint identifier, also retained by arkAreaTag's4-byte
///value. Keep one six-digit codec for declaration IDs and typed tag fields.
pub(crate) fn decode_identifier(value: &str) -> Result<u32, String> {
    super::processed_decl::decode_edit_id(value)
}

/// Common scheduling for a component class, using its resolved declaration and
/// inline overlays. Payload readers and lifecycle composition share this path.
pub fn scheduling_bindings(
    document: &super::Document,
    kind: &str,
    defaults: crate::gameplay::component_state::declaration::DeclarationScheduling,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<
    Vec<(
        String,
        String,
        crate::gameplay::component_state::declaration::DeclarationScheduling,
    )>,
    String,
> {
    let declarations = document
        .definitions
        .iter()
        .filter(|d| d.kind == "component")
        .map(|d| (d.id.as_str(), d))
        .collect::<HashMap<_, _>>();
    let mut cache = HashMap::new();
    let mut result = Vec::new();
    for entity in document.definitions.iter().filter(|d| d.kind == "entity") {
        let Some(entries) =
            scope(field(&entity.fields, "edit")).and_then(|e| scope(field(e, "m_componentDecls")))
        else {
            continue;
        };
        for (slot, value) in entries.iter().filter(|(k, _)| k.starts_with("item_add[")) {
            let Some(entry) = scope(Some(value)) else {
                continue;
            };
            if let Some(fields) = entry_fields(entry, kind, &declarations, &mut cache, &mut read)? {
                result.push((
                    entity.id.clone(),
                    slot.clone(),
                    scheduling(&fields, defaults.clone())?,
                ));
            }
        }
    }
    Ok(result)
}

/// Common declaration fields from1414fc060, with enum values from1419fa950
/// and141a017b0. Apply after the concrete declaration constructor's defaults.
pub(crate) fn scheduling(
    fields: &[(String, Value)],
    mut value: crate::gameplay::component_state::declaration::DeclarationScheduling,
) -> Result<crate::gameplay::component_state::declaration::DeclarationScheduling, String> {
    if let Some(text) = atom(fields, "m_flags") {
        value.update_mask = text
            .parse::<i32>()
            .map_err(|_| "invalid component m_flags")? as u32;
    }
    if let Some(text) = atom(fields, "m_startOnEntitySpawn") {
        value.set_start_on_spawn(match text {
            "true" => true,
            "false" => false,
            _ => return Err("invalid component m_startOnEntitySpawn".into()),
        });
    }
    if let Some(text) = atom(fields, "m_entityContext") {
        value.start_phases = 0;
        for flag in text.split_whitespace() {
            value.start_phases |= match flag {
                "ENT_CONTEXT_FLAG_ALIVE" => 1,
                "ENT_CONTEXT_FLAG_ASLEEP" => 2,
                "ENT_CONTEXT_FLAG_DEAD" => 4,
                "ENT_CONTEXT_FLAG_HACKED" => 8,
                "ENT_CONTEXT_FLAG_POSSESSED" => 16,
                "ENT_CONTEXT_FLAG_TAMPERING_GHOST" => 32,
                "ENT_CONTEXT_FLAG_ANY" => 63,
                "ENT_CONTEXT_FLAG_ANY_EXCEPT_GHOST" => 31,
                _ => flag
                    .parse::<u32>()
                    .map_err(|_| format!("unknown entity context {flag}"))?,
            };
        }
    }
    if let Some(text) = atom(fields, "m_autoPauseLODLevel") {
        value.priority = match text {
            "LOD_LEVEL_0" => 0,
            "LOD_LEVEL_1" => 1,
            "LOD_LEVEL_2" => 2,
            "LOD_LEVEL_3" => 3,
            "LOD_LEVEL_4" => 4,
            "LOD_LEVEL_4_FAR" | "LOD_LEVEL_MODEL_MAX" => 5,
            "LOD_LEVEL_HIDDEN" => 6,
            "LOD_LEVEL_HIDDEN_FAR" => 7,
            "LOD_LEVEL_MAX" => 8,
            _ => text
                .parse()
                .map_err(|_| format!("unknown component LOD level {text}"))?,
        };
    }
    Ok(value)
}

pub(crate) fn entry_class(
    entry: &[(String, Value)],
    declarations: &HashMap<&str, &Definition>,
) -> Result<Option<String>, String> {
    if let Some(name) = atom(entry, "mapComponentDecl") {
        return declarations
            .get(name)
            .map(|declaration| Some(declaration.class.to_ascii_lowercase()))
            .ok_or_else(|| format!("map component declaration missing: {name}"));
    }
    Ok(atom(entry, "inheritedDecl")
        .and_then(|name| name.rsplit_once('.'))
        .map(|(_, kind)| kind.to_ascii_lowercase()))
}

/// Resolve one binding using the same inheritance and overlays as the other
/// component readers. The caller keeps a cache for this component class.
pub(crate) fn entry_fields(
    entry: &[(String, Value)],
    kind: &str,
    declarations: &HashMap<&str, &Definition>,
    cache: &mut HashMap<String, Fields>,
    read: &mut impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Option<Fields>, String> {
    let class = entry_class(entry, declarations)?;
    // Native type registration retains underscores which declaration filename
    // extensions omit (Pickable, AI sensors/reasoners, ReferenceFramePlayer).
    if !class.as_deref().is_some_and(|class| {
        class
            .bytes()
            .filter(|byte| *byte != b'_')
            .eq(kind.bytes().filter(|byte| *byte != b'_'))
    }) {
        return Ok(None);
    }
    let mut resolved = if let Some(name) = atom(entry, "mapComponentDecl") {
        let declaration = declarations[name];
        let mut fields = match atom(&declaration.fields, "inherit") {
            Some(parent) => component_fields(kind, parent, 0, cache, read)?,
            None => Vec::new(),
        };
        overlay(
            &mut fields,
            scope(field(&declaration.fields, "edit")).unwrap_or(&[]),
        );
        fields
    } else {
        component_fields(
            kind,
            atom(entry, "inheritedDecl").ok_or("component declaration has no inheritedDecl")?,
            0,
            cache,
            read,
        )?
    };
    // 14000c710 normalizes mapComponentDecl entries by removing sibling
    // inherited/inline fields before declaration lookup. Those fields are
    // alternative serialized forms, not an overlay on a selected map decl.
    if atom(entry, "mapComponentDecl").is_none() {
        if let Some(inline) = scope(field(entry, "inlineDecl")) {
            overlay(&mut resolved, inline);
        }
    }
    Ok(Some(resolved))
}

pub(in crate::assets) fn atom<'a>(fields: &'a [(String, Value)], key: &str) -> Option<&'a str> {
    match field(fields, key)? {
        Value::Atom(value) => Some(value.trim_matches('"')),
        _ => None,
    }
}

fn resize_inherited_items(base: &mut Fields, local: &[(String, Value)]) {
    // 140022fd0 copies the parent before child edits; 14098c270 resizes
    // reflected lists before reading their items. Remove inherited slots
    // beyond an explicitly reduced count before merging the item fields.
    if let Some(count) = atom(local, "num").and_then(|count| count.parse::<usize>().ok()) {
        base.retain(|(name, _)| {
            name.strip_prefix("item[")
                .and_then(|name| name.strip_suffix(']'))
                .and_then(|index| index.parse::<usize>().ok())
                .is_none_or(|index| index < count)
        });
    }
}

pub(super) fn overlay(base: &mut Fields, local: &[(String, Value)]) {
    resize_inherited_items(base, local);
    for (key, value) in local {
        if let Some((_, previous)) = base.iter_mut().find(|(name, _)| name == key) {
            if let (Value::Scope(previous), Value::Scope(local)) = (&mut *previous, value) {
                overlay(previous, local);
            } else {
                *previous = value.clone();
            }
        } else {
            base.push((key.clone(), value.clone()));
        }
    }
}

/// Owned declaration layers need no cloned staging tree after the reader
/// transfers them. Borrowed component/inline overlays keep their existing API.
pub(crate) fn overlay_owned(base: &mut Fields, local: Fields) {
    resize_inherited_items(base, &local);
    for (key, value) in local {
        if let Some((_, previous)) = base.iter_mut().find(|(name, _)| *name == key) {
            match (previous, value) {
                (Value::Scope(previous), Value::Scope(local)) => overlay_owned(previous, local),
                (previous, value) => *previous = value,
            }
        } else {
            base.push((key, value));
        }
    }
}

pub(super) fn component_fields(
    kind: &str,
    name: &str,
    _depth: usize,
    cache: &mut HashMap<String, Fields>,
    read: &mut impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Fields, String> {
    // 0607f0 looks up a name in its declaration-type manager. Key the
    // preparation cache by that same type and name, not the name alone.
    // Walk iteratively so valid long chains do not consume the call stack.
    let first_key = format!("generated/decls/{kind}/{name}.decl")
        .replace('\\', "/")
        .to_ascii_lowercase();
    if let Some(fields) = cache.get(&first_key) {
        return Ok(fields.clone());
    }
    let mut layers = Vec::new();
    let mut active = hashbrown::HashSet::new();
    let mut next = Some(name.to_owned());
    let mut resolved = loop {
        let Some(current) = next.take() else {
            break Vec::new();
        };
        let path = format!("generated/decls/{kind}/{current}.decl");
        let key = path.replace('\\', "/").to_ascii_lowercase();
        if let Some(fields) = cache.get(&key) {
            break fields.clone();
        }
        if !active.insert(key.clone()) {
            return Err(format!("component declaration inheritance cycle at {path}"));
        }
        let source =
            read(&path)?.ok_or_else(|| format!("component declaration missing: {path}"))?;
        let fields = parse_declaration(&source).map_err(|error| format!("{path}: {error}"))?;
        next = atom(&fields, "inherit").map(str::to_owned);
        layers.push((key, fields));
    };
    for (key, fields) in layers.into_iter().rev() {
        overlay(
            &mut resolved,
            scope(field(&fields, "edit")).unwrap_or(&fields),
        );
        cache.insert(key, resolved.clone());
    }
    Ok(resolved)
}

//Shared processed edit-list projection used by runtime and metadata owners.
pub(crate) use super::processed_decl::normalize_edit_fields;
pub(crate) use super::processed_decl::ComponentList;
