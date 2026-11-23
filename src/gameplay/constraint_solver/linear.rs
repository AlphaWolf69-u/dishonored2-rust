//! Bilateral linear row consumer, schema5 in 14129af90.
use super::{ball_socket::SolverVelocities, LinearLockRow};
impl LinearLockRow {
    pub fn solve(self, a: &mut SolverVelocities, b: &mut SolverVelocities) -> f32 {
        let velocity: [f32; 3] = std::array::from_fn(|i| {
            (self.angular_b[i] * b.angular[i] + a.angular[i] * self.angular_a[i])
                + (a.linear[i] - b.linear[i]) * self.axis[i]
        });
        let impulse =
            (self.correction - ((velocity[1] + velocity[0]) + velocity[2])) * self.effective_mass;
        let linear_a = impulse * a.inverse_mass[3];
        let linear_b = impulse * b.inverse_mass[3];
        for i in 0..3 {
            a.angular[i] += impulse * a.inverse_mass[i] * self.angular_a[i];
            b.angular[i] += self.angular_b[i] * impulse * b.inverse_mass[i];
            a.linear[i] += linear_a * self.axis[i];
            b.linear[i] -= linear_b * self.axis[i];
        }
        impulse
    }
}
