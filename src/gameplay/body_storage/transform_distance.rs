//! c88440 accumulates movement over a body's live attachment ring.
use super::BodyStorage;
use crate::float::{add, multiply, truncate_i32};

fn distance(value: f32) -> u16 {
    // MAXPS(value,0), MINPS(value,65535), CVTTPS2DQ, then low16.
    let value = if value > 0. { value } else { 0. };
    let value = if value < 65535. { value } else { 65535. };
    truncate_i32(value) as u16
}

pub(crate) struct TransformDistanceCursor {
    current: u32,
    visited: usize,
}
impl TransformDistanceCursor {
    pub(crate) fn new(first: u32) -> Self {
        Self {
            current: first,
            visited: 0,
        }
    }
}

impl BodyStorage {
    /// Refresh12816e0 is a required world operation and may change each body
    /// before its counters and next link are read. Distances use lane0, as the
    /// source's packed counters do; scale comes from world+730.
    pub fn accumulate_transform_distance(
        &mut self,
        first: u32,
        linear: [f32; 4],
        angular: [f32; 4],
        scale: [f32; 4],
        refresh: impl FnMut(&mut Self, u32) -> Result<(), String>,
    ) -> Result<(), String> {
        let mut cursor = TransformDistanceCursor::new(first);
        self.accumulate_transform_distance_resumable(
            first,
            linear,
            angular,
            scale,
            &mut cursor,
            refresh,
        )
    }

    pub(crate) fn accumulate_transform_distance_resumable(
        &mut self,
        first: u32,
        linear: [f32; 4],
        angular: [f32; 4],
        scale: [f32; 4],
        cursor: &mut TransformDistanceCursor,
        mut refresh: impl FnMut(&mut Self, u32) -> Result<(), String>,
    ) -> Result<(), String> {
        let linear = distance(multiply(linear[0], scale[0]));
        let angle = truncate_i32(add(
            multiply(angular[0], f32::from_bits(0x4722_f8e0)),
            f32::from_bits(0x3f7f_f972),
        ))
        .clamp(0, 65535) as u16;
        loop {
            if cursor.visited >= self.bodies.len() {
                return Err(
                    "transform-distance attachment ring does not return to its first body".into(),
                );
            }
            refresh(self, cursor.current)?;
            let body = self
                .bodies
                .get_mut((cursor.current & 0xffffff) as usize)
                .ok_or("transform-distance body index exceeds storage")?;
            let radius = f32::from_bits(u32::from(body.packed_radius) << 16);
            let rotation = distance(multiply(multiply(radius, angular[0]), scale[0]));
            body.max_tim_distance =
                (u32::from(body.max_tim_distance) + u32::from(linear) + u32::from(rotation))
                    .min(65535) as u16;
            body.angular_tim_distance = body.angular_tim_distance.saturating_add(rotation);
            body.tim_angle = body.tim_angle.saturating_add(angle);
            body.status |= 4;
            cursor.current = body.next_attached_body_id;
            cursor.visited += 1;
            if cursor.current == first {
                return Ok(());
            }
        }
    }
}
