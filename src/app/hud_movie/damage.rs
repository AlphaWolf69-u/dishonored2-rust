//! 4598f0/459ba0 and the installed HUD movie's damage feedback pools.
use super::HudMovie;
use crate::flash::avm2::value::Value;

#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Hit {
    pub fraction: f32,
    pub direction: f32,
}

pub(super) struct Slot {
    direction: f32,
    angle: f32,
    locator: Value,
}

impl HudMovie {
    pub(in crate::app) fn damage_hit(&mut self, hit: Hit, heading: f32) -> Result<(), String> {
        let Some(index) = self.damage_slots.iter().position(Option::is_none) else {
            return Ok(());
        };
        self.player
            .call_path_method(
                "_damageFeedback",
                "_C_TakeDamage",
                &[f64::from(hit.fraction).into(), (index as u32).into()],
            )
            .map_err(|e| self.player.describe(&e))?;
        let locator = self
            .player
            .get_value(&format!("_damageFeedback.locatorsPool.active[{index}]"))
            .map_err(|e| self.player.describe(&e))?;
        let splash = self
            .player
            .get_value(&format!("_damageFeedback.hitsPool.active[{index}]"))
            .map_err(|e| self.player.describe(&e))?;
        let angle = relative_angle(hit.direction, heading);
        let (sin, cos) = angle.to_radians().sin_cos();
        let edge = sin.abs().max(cos.abs());
        // 459eb0 positions the actual hit clip on the viewport border.
        let (width, height) = self.screen;
        self.place_damage_clip(
            &splash,
            width * cos / (2. * edge),
            -height * sin / (2. * edge),
            -angle,
        )?;
        self.damage_slots[index] = Some(Slot {
            direction: hit.direction,
            angle: f32::NAN,
            locator,
        });
        self.update_damage_feedback(heading)?;
        self.hud_activity = true;
        self.last = None;
        Ok(())
    }

    pub(in crate::app) fn update_damage_feedback(&mut self, heading: f32) -> Result<(), String> {
        let ry = self.screen.1 * 0.5 * 0.84999996;
        let rx = 815.99994;
        for slot in self.damage_slots.iter_mut().flatten() {
            let angle = relative_angle(slot.direction, heading);
            if slot.angle == angle {
                continue;
            }
            let (sin, cos) = angle.to_radians().sin_cos();
            // 459ba0's ray/ellipse intersection and tangent, without a
            // division by tan at the cardinal directions.
            let scale = (rx * ry) / (rx * sin).hypot(ry * cos);
            let x = cos * scale;
            let y = -sin * scale;
            let t = (-y / ry).atan2(x / rx);
            let (sin_t, cos_t) = t.sin_cos();
            let tangent = (ry * cos_t)
                .atan2(-rx * sin_t)
                .rem_euclid(std::f32::consts::TAU);
            for (member, value) in [("x", x), ("y", y), ("rotation", 90. - tangent.to_degrees())] {
                self.player
                    .set_member(&slot.locator, member, f64::from(value).into())
                    .map_err(|e| self.player.describe(&e))?;
            }
            slot.angle = angle;
            self.last = None;
        }
        Ok(())
    }

    pub(super) fn damage_locator_disabled(&mut self, slot: usize) {
        if let Some(slot) = self.damage_slots.get_mut(slot) {
            *slot = None;
        }
    }

    fn place_damage_clip(
        &mut self,
        clip: &Value,
        x: f32,
        y: f32,
        rotation: f32,
    ) -> Result<(), String> {
        for (member, value) in [("x", x), ("y", y), ("rotation", rotation)] {
            self.player
                .set_member(clip, member, f64::from(value).into())
                .map_err(|e| self.player.describe(&e))?;
        }
        Ok(())
    }
}

fn relative_angle(direction: f32, heading: f32) -> f32 {
    (direction - heading) * 57.295776 + 90.
}
