//! The controller's directional hit reaction settings (1407f8910).
use std::sync::Arc;

use bevy_math::{Mat3, Vec3};
use hashbrown::HashMap;

use super::states::StateId;
use crate::assets::entities::Value;

#[derive(Debug, Clone)]
pub struct Reaction {
    pub weight: f32,
    pub impulse: (f32, f32),
    pub stun: f32,
    pub scenes: [Option<Arc<str>>; 4],
}

pub fn read(controller: &[(String, Value)]) -> Result<HashMap<String, Reaction>, String> {
    use super::decls::{atom, number, scope};
    let mut reactions = HashMap::new();
    let Some(types) = scope(controller, "m_hitReact").and_then(|fields| scope(fields, "m_types"))
    else {
        return Ok(reactions);
    };
    for (key, value) in types {
        let (Some(name), Value::Scope(fields)) = (
            key.strip_prefix("enumItem[")
                .and_then(|key| key.strip_suffix(']')),
            value,
        ) else {
            continue;
        };
        let impulse = scope(fields, "m_impulse").unwrap_or_default();
        let weight = number(fields, "m_animWeight", 0.)?;
        let strength = number(impulse, "m_strength", 0.)?;
        let duration = number(
            scope(impulse, "m_duration").unwrap_or_default(),
            "m_seconds",
            0.,
        )?;
        let stun = number(
            scope(fields, "m_stunDuration").unwrap_or_default(),
            "m_seconds",
            0.,
        )?;
        let scenes = [
            "enumItem[A4DIR_FRONT]",
            "enumItem[A4DIR_BACK]",
            "enumItem[A4DIR_LEFT]",
            "enumItem[A4DIR_RIGHT]",
        ]
        .map(|field| {
            scope(fields, "m_midnights")
                .and_then(|scenes| atom(scenes, field))
                .filter(|path| !path.is_empty() && !path.eq_ignore_ascii_case("null"))
                .map(Arc::from)
        });
        reactions.insert(
            name.to_owned(),
            Reaction {
                weight,
                impulse: (strength, duration),
                stun,
                scenes,
            },
        );
    }
    Ok(reactions)
}

/// 780670 negates the hit direction; 6dd170 classifies it in the body plane.
pub(super) fn direction(incoming: Vec3, axis: Mat3) -> usize {
    let toward = -incoming;
    let projected = toward - axis.z_axis * toward.dot(axis.z_axis);
    if projected.length_squared() <= 0.0001 {
        return 0;
    }
    let unit = projected.normalize();
    let forward = unit.dot(axis.x_axis);
    if forward >= std::f32::consts::FRAC_1_SQRT_2 {
        0
    } else if forward <= -std::f32::consts::FRAC_1_SQRT_2 {
        1
    } else if unit.dot(axis.y_axis) > 0. {
        2
    } else {
        3
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Stun {
    pub scene: Option<Arc<str>>,
    pub remaining: f32,
}

impl super::Player {
    pub(super) fn react_to_contact(&mut self, name: &str, direction: Vec3) {
        let Some(reaction) = self.hit_reactions.get(name) else {
            return;
        };
        let side = self::direction(direction, self.physics.axis());
        // 772e40 posts one authored additive index to the body and both arms.
        if reaction.weight > 0. {
            if let Some(index) = self.body.hit_items[side] {
                self.body.hit_additive = Some(super::animation::AnimBasicCommand {
                    idx: index as i32,
                    weight: reaction.weight,
                    mode: super::animation::PlayMode::Once,
                    rate: 1.,
                    start: 0.,
                    play_on_end: false,
                });
            }
        }
        let (strength, duration) = reaction.impulse;
        if strength > 0. && duration > 0. {
            self.physics
                .add_impulse(direction.with_z(0.).normalize_or_zero(), strength, duration);
        }
        // Modes which use the separate Stumble and Knockdown states do not
        // share the navigation Stun state's scene or duration.
        if self.swimming_active
            || matches!(
                name,
                "PLAYER_HITREACT_STUMBLE" | "PLAYER_HITREACT_KNOCKDOWN"
            )
            || self.machine.is_active(StateId::AUTOCROUCH)
            || !self.machine.running_for_hit_reaction()
        {
            return;
        }
        let scene = reaction.scenes[side].clone();
        if reaction.stun > 0. || scene.is_some() {
            self.machine.request_stun(Stun {
                scene,
                remaining: reaction.stun,
            });
        }
    }
}
