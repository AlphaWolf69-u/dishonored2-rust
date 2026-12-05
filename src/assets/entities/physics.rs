//! Worldspawn bounds passed to the physics initializer, not render/Tome bounds.
use super::{components::atom, field, scope, vector, Document, Value};

/// 882300's idWorldspawn constructor. The map loader passes this member at
/// +490 to physics init (8a9b68/8a9b77); 15e0280 identifies m_havokBroadPhase.
pub const DEFAULT_PHYSICS_BOUNDS: [[f32; 4]; 2] =
    [[-1000., -1000., -1000., 0.], [1000., 1000., 1000., 0.]];

/// All installed worlds provide this override directly. If it is inherited,
/// require the declaration resolver instead of silently using a different box.
/// W is zeroed by 0932d0 when converting the two float3 bounds to world Cinfo.
pub fn world_physics_bounds(document: &Document) -> Result<Option<[[f32; 4]; 2]>, String> {
    let mut worlds = document
        .definitions
        .iter()
        .filter(|d| d.kind == "entity" && atom(&d.fields, "class") == Some("idWorldspawn"));
    let Some(world) = worlds.next() else {
        return Ok(None);
    };
    if worlds.next().is_some() {
        return Err("multiple worldspawn physics owners".into());
    }
    let edit = scope(field(&world.fields, "edit")).ok_or("worldspawn edit fields missing")?;
    let authored = scope(field(edit, "m_havokBroadPhase"))
        .ok_or("worldspawn physics bounds require their authored or resolved inherited fields")?;
    let mut bounds = DEFAULT_PHYSICS_BOUNDS;
    let Some(value) = field(authored, "b") else {
        return Ok(Some(bounds));
    };
    let Value::Scope(sides) = value else {
        return Err("physics bounds b is not a scope".into());
    };
    for (side, output) in bounds.iter_mut().enumerate() {
        let Some(value) = field(sides, &format!("b[{side}]")) else {
            continue;
        };
        let Value::Scope(values) = value else {
            return Err("physics bounds side is not a vector".into());
        };
        let xyz = vector(values, [output[0], output[1], output[2]])
            .ok_or("invalid worldspawn physics bounds vector")?;
        output[..3].copy_from_slice(&xyz);
    }
    Ok(Some(bounds))
}

/// idWorldspawn+4e4, registered by1415e1017 as durationTime_t.
/// 882300 supplies0.3 seconds before authored member overrides are applied.
pub fn world_contact_unbent_duration(document: &Document) -> Result<Option<f32>, String> {
    let mut worlds = document
        .definitions
        .iter()
        .filter(|d| d.kind == "entity" && atom(&d.fields, "class") == Some("idWorldspawn"));
    let Some(world) = worlds.next() else {
        return Ok(None);
    };
    if worlds.next().is_some() {
        return Err("multiple worldspawn time owners".into());
    }
    let default = f32::from_bits(0x3e99_999a);
    let Some(edit) = scope(field(&world.fields, "edit")) else {
        return Ok(Some(default));
    };
    let Some(value) = field(edit, "m_contactUnbentTimeDuration") else {
        return Ok(Some(default));
    };
    let Value::Scope(duration) = value else {
        return Err("worldspawn contact unbent duration is not durationTime_t".into());
    };
    let Some(value) = field(duration, "m_seconds") else {
        return Ok(Some(default));
    };
    let Value::Atom(value) = value else {
        return Err("worldspawn contact unbent seconds is not numeric".into());
    };
    Ok(Some(value.parse().map_err(|_| {
        "invalid worldspawn contact unbent duration"
    })?))
}
