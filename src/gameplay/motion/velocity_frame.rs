use super::Motion;
impl Motion {
    /// ca71b0, used to preserve world angular velocity across mass-frame changes.
    /// The fourth lane follows the source arithmetic rather than being cleared.
    pub fn world_angular_velocity(&self) -> [f32; 4] {
        let [x, y, z, w] = self.pose.orientation;
        let [vx, vy, vz, vw] = self.angular_velocity;
        let dot = (vy * y + vx * x) + vz * z;
        let factor = w * w - 0.5;
        [
            (dot * x + factor * vx) + (vz * y - z * vy) * w,
            (dot * y + factor * vy) + (vx * z - x * vz) * w,
            (dot * z + factor * vz) + (vy * x - y * vx) * w,
            (dot * w + factor * vw) + (vw * w - w * vw) * w,
        ]
        .map(|v| v + v)
    }
    /// ca76c0 is the shared aa07e0 inverse rotation with a motion destination.
    pub fn set_world_angular_velocity(&mut self, velocity: [f32; 4]) {
        self.angular_velocity = self.pose.inverse_rotate_vector(velocity);
    }
}
