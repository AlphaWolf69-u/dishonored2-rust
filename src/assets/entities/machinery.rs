//! Authored hinge motor bindings. Positions and basis vectors remain Z-up.
use hashbrown::HashMap;

use super::{
    components::{atom, component_fields, overlay},
    field, scope, vector, Document,
};
pub mod recipes;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotorMode {
    Velocity,
    Position,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AngularMotorSettings {
    pub mode: MotorMode,
    pub target_velocity: f32,
    pub target_acceleration: f32,
    pub force: f32,
}

#[derive(Clone, Debug)]
pub struct WindmillSettings {
    pub entity: String,
    pub constraint: String,
    pub speed_degrees: f32,
}

/// 742e90/742970: generator-owned rotors initialize from m_helixSpeed (150
/// degrees/s by default), before loading scripts can override their motor.
pub fn windmills(
    document: &Document,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<WindmillSettings>, String> {
    let declarations: HashMap<_, _> = document
        .definitions
        .iter()
        .filter(|d| d.kind == "component" && d.class == "cpntWindMill")
        .map(|d| (d.id.as_str(), d))
        .collect();
    let mut cache = HashMap::new();
    let mut result = Vec::new();
    for entity in document.definitions.iter().filter(|d| d.kind == "entity") {
        let Some(edit) = scope(field(&entity.fields, "edit")) else {
            continue;
        };
        let Some(components) = scope(field(edit, "m_componentDecls")) else {
            continue;
        };
        for (_, entry) in components
            .iter()
            .filter(|(k, _)| k.starts_with("item_add["))
        {
            let Some(entry) = scope(Some(entry)) else {
                continue;
            };
            let mut fields = if let Some(name) = atom(entry, "mapComponentDecl") {
                let Some(decl) = declarations.get(name) else {
                    continue;
                };
                let mut fields = if let Some(parent) = atom(&decl.fields, "inherit") {
                    component_fields("cpntwindmill", parent, 0, &mut cache, &mut read)?
                } else {
                    Vec::new()
                };
                overlay(
                    &mut fields,
                    scope(field(&decl.fields, "edit")).unwrap_or(&[]),
                );
                fields
            } else if let Some(name) =
                atom(entry, "inheritedDecl").filter(|n| n.ends_with(".cpntwindmill"))
            {
                component_fields("cpntwindmill", name, 0, &mut cache, &mut read)?
            } else {
                continue;
            };
            if let Some(inline) = scope(field(entry, "inlineDecl")) {
                overlay(&mut fields, inline);
            }
            let Some(constraint) =
                atom(&fields, "m_constraint").filter(|s| !s.is_empty() && *s != "NULL")
            else {
                continue;
            };
            let speed = atom(&fields, "m_helixSpeed")
                .unwrap_or("150")
                .parse::<f32>()
                .map_err(|_| format!("{}: invalid windmill speed", entity.id))?;
            if !speed.is_finite() {
                return Err(format!("{}: non-finite windmill speed", entity.id));
            }
            result.push(WindmillSettings {
                entity: entity.id.clone(),
                constraint: constraint.into(),
                speed_degrees: speed,
            });
        }
    }
    Ok(result)
}

#[derive(Debug, Clone)]
pub struct ConstraintSettings {
    pub constraint_id: String,
    pub entity_a: Option<String>,
    pub entity_b: Option<String>,
    pub joint_a: Option<String>,
    pub joint_b: Option<String>,
    pub pivot: [f32; 3],
    pub axis: [f32; 3],
    pub basis: [[f32; 3]; 3],
    pub angular_axis: usize,
    pub angular_constraint: String,
    pub angular_minimum: f32,
    pub angular_maximum: f32,
    pub angular_cone: f32,
    pub started: bool,
    pub target_position: f32,
    pub linear_constraint: String,
    pub angular_friction: f32,
    /// m_angularLimitsTauFactor (declaration +0xe0, default 1).
    pub angular_limits_tau_factor: f32,
    pub motor: Option<AngularMotorSettings>,
}

/// Resolve map-local, inherited-declaration and inline constraint settings.
pub fn constraints(
    document: &Document,
    mut read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<ConstraintSettings>, String> {
    let declarations: HashMap<_, _> = document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "component" && definition.class == "cpntConstraint")
        .map(|definition| (definition.id.as_str(), definition))
        .collect();
    let mut cache = HashMap::new();
    let mut result = Vec::new();
    for entity in document
        .definitions
        .iter()
        .filter(|definition| definition.kind == "entity")
    {
        let Some(edit) = scope(field(&entity.fields, "edit")) else {
            continue;
        };
        let Some(components) = scope(field(edit, "m_componentDecls")) else {
            continue;
        };
        for (_key, entry) in components
            .iter()
            .filter(|(key, _)| key.starts_with("item_add["))
        {
            let Some(entry) = scope(Some(entry)) else {
                continue;
            };
            let mut fields = if let Some(name) = atom(entry, "mapComponentDecl") {
                let Some(declaration) = declarations.get(name) else {
                    continue;
                };
                let mut fields = match atom(&declaration.fields, "inherit") {
                    Some(parent) => {
                        component_fields("cpntconstraint", parent, 0, &mut cache, &mut read)?
                    }
                    None => Vec::new(),
                };
                overlay(
                    &mut fields,
                    scope(field(&declaration.fields, "edit")).unwrap_or(&[]),
                );
                fields
            } else if let Some(name) = atom(entry, "inheritedDecl") {
                if !name.ends_with(".cpntconstraint") {
                    continue;
                }
                component_fields("cpntconstraint", name, 0, &mut cache, &mut read)?
            } else {
                continue;
            };
            if let Some(inline) = scope(field(entry, "inlineDecl")) {
                overlay(&mut fields, inline);
            }
            let basis = scope(field(edit, "spawnOrientation")).and_then(|v| scope(field(v, "mat")));
            let mut rotation = [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
            for (index, axis) in rotation.iter_mut().enumerate() {
                if let Some(values) = basis.and_then(|v| scope(field(v, &format!("mat[{index}]"))))
                {
                    *axis = vector(values, *axis)
                        .ok_or_else(|| format!("{}: invalid constraint basis", entity.id))?;
                }
            }
            let pivot = scope(field(edit, "spawnPosition"))
                .and_then(|v| vector(v, [0.; 3]))
                .ok_or_else(|| format!("{}: missing hinge pivot", entity.id))?;
            result.push(read_constraint_fields(
                &fields, &entity.id, pivot, rotation,
            )?);
        }
    }
    Ok(result)
}

/// Shared712640/713850 declaration projection; callers supply the actual
/// constraint owner world frame, never a replacement body or render camera.
pub(crate) fn read_constraint_fields(
    fields: &[(String, super::Value)],
    identity: &str,
    pivot: [f32; 3],
    rotation: [[f32; 3]; 3],
) -> Result<ConstraintSettings, String> {
    let mode = match atom(fields, "m_angularMotorType") {
        Some("CONSTRAINT_MOTOR_VELOCITY") => Some(MotorMode::Velocity),
        Some("CONSTRAINT_MOTOR_POSITION") => Some(MotorMode::Position),
        None | Some("CONSTRAINT_MOTOR_NONE") => None,
        Some(value) => return Err(format!("{} constraint: unknown motor {value}", identity)),
    };
    let number = |key: &str, default: f32| -> Result<f32, String> {
        let Some(value) = atom(fields, key) else {
            return Ok(default);
        };
        value
            .parse::<f32>()
            .ok()
            .filter(|value| value.is_finite())
            .ok_or_else(|| format!("{}: invalid {key}={value}", identity))
    };
    let axis_index = match atom(fields, "m_angularAxis").unwrap_or("AXIS_FORWARD") {
        "AXIS_FORWARD" => 0,
        "AXIS_LEFT" => 1,
        "AXIS_UP" => 2,
        value => return Err(format!("{}: unknown hinge axis {value}", identity)),
    };
    let axis = rotation[axis_index];
    // 140712640 defaults; conversion coefficient read by 140713850.
    let radians = f32::from_bits(0x3c8e_fa35);
    let velocity = number("m_angularTargetVelocity", 360.)? * radians;
    let acceleration = (number("m_angularTargetAcceleration", 360.)? * radians).abs();
    let force = number("m_angularMotorForce", 1_000_000.)?;
    let started = match atom(fields, "m_angularMotorStarted").unwrap_or("true") {
        "true" => true,
        "false" => false,
        value => return Err(format!("{}: invalid motor started {value}", identity)),
    };
    let endpoint = |key| {
        atom(fields, key)
            .filter(|value| !value.is_empty() && *value != "NULL")
            .map(str::to_owned)
    };
    Ok(ConstraintSettings {
        constraint_id: identity.to_owned(),
        entity_a: endpoint("m_entityA"),
        entity_b: endpoint("m_entityB"),
        joint_a: endpoint("m_jointIdA"),
        joint_b: endpoint("m_jointIdB"),
        pivot,
        axis,
        basis: rotation,
        angular_axis: axis_index,
        angular_constraint: atom(fields, "m_angularConstraintType")
            .unwrap_or("ANGULAR_CONSTRAINT_FIXED")
            .to_owned(),
        angular_minimum: number("m_angularMinAngle", -45.)? * radians,
        angular_maximum: number("m_angularMaxAngle", 45.)? * radians,
        angular_cone: number("m_angularConeAngle", 90.)? * radians,
        started,
        target_position: number("m_angularTargetPosition", 0.)? * radians,
        linear_constraint: atom(fields, "m_linearConstraintType")
            .unwrap_or("LINEAR_CONSTRAINT_FIXED")
            .to_owned(),
        angular_friction: number("m_angularFriction", -1.)?,
        angular_limits_tau_factor: number("m_angularLimitsTauFactor", 1.)?,
        motor: mode.map(|mode| AngularMotorSettings {
            mode,
            target_velocity: if mode == MotorMode::Position {
                velocity.abs()
            } else {
                velocity
            },
            target_acceleration: acceleration,
            force,
        }),
    })
}
/// Physical material density at declaration +0x58, selected by 14080951a.
/// 14008b640 initializes it to 1000; inherited declarations override m_Density.
pub fn material_density(
    name: &str,
    read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<f32, String> {
    super::physics_material::physics_material(name, read)?.positive_density()
}

/// Convenience selection for the ambient motor audit; passive supporting
/// constraints are retained by `constraints` and participate in simulation.
pub fn hinge_motors(
    document: &Document,
    read: impl FnMut(&str) -> Result<Option<String>, String>,
) -> Result<Vec<ConstraintSettings>, String> {
    constraints(document, read).map(|all| {
        all.into_iter()
            .filter(|c| c.angular_constraint == "ANGULAR_CONSTRAINT_HINGE" && c.motor.is_some())
            .collect()
    })
}
