//! Constraint row construction and angular motor solver arithmetic.
use super::machinery::{ConstraintMotor, MotorStep};
pub mod angular;
pub mod ball_socket;
pub mod linear;
pub mod motion;
pub mod atom_stack;
pub(crate) mod joint;
pub(crate) mod joint_atoms;
pub mod step;

pub fn inverse_length(squared: f32) -> f32 {
    if squared <= 0. {
        return 0.;
    }
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_mm_cvtss_f32, _mm_rsqrt_ss, _mm_set_ss};
        let estimate = unsafe { _mm_cvtss_f32(_mm_rsqrt_ss(_mm_set_ss(squared))) };
        (3. - estimate * squared * estimate) * (estimate * 0.5)
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        1. / squared.sqrt()
    }
}

/// RCPPS followed by the game's single Newton refinement.
pub fn reciprocal(value: f32) -> f32 {
    #[cfg(target_arch = "x86_64")]
    {
        use std::arch::x86_64::{_mm_cvtss_f32, _mm_rcp_ss, _mm_set_ss};
        let estimate = unsafe { _mm_cvtss_f32(_mm_rcp_ss(_mm_set_ss(value))) };
        (2. - estimate * value) * estimate
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        1. / value
    }
}

/// 140a9f2b0/140a9f380; the original packed polynomial rather than libm atan2.
pub fn hinge_angle(y: f32, x: f32) -> f32 {
    let half_pi = f32::from_bits(0x3fc9_0fdb);
    let sign = y.to_bits() & 0x8000_0000;
    let correction = if x == 0. {
        if y == 0. {
            0.
        } else {
            f32::from_bits(half_pi.to_bits() ^ sign)
        }
    } else {
        f32::from_bits(
            (if x < 0. {
                std::f32::consts::PI.to_bits()
            } else {
                0
            }) ^ sign,
        )
    };
    if x == 0. || y == 0. {
        return correction;
    }
    let ratio = y / x;
    let invert = ratio.abs() > 1.;
    let v = if invert { -reciprocal(ratio) } else { ratio };
    let square = v * v;
    let c = |bits| f32::from_bits(bits);
    let polynomial = square
        * v
        * (c(0x3b3b_d74a) * square + c(0xbbeb_7f9e))
        * ((c(0x3fda_2291) + square) * square + c(0x400f_22d2))
        * ((c(0xbf80_9ff7) + square) * square + c(0x4071_2d99))
        * ((c(0xc075_3eb3) + square) * square + c(0x40b0_19ca));
    correction + ((polynomial + if invert { half_pi.copysign(ratio) } else { 0. }) + v)
}

pub type Basis = [[f32; 4]; 3];

pub(super) fn schema_axis(value: f32, kind: u8) -> f32 {
    f32::from_bits((value + f32::from_bits(0x34000000)).to_bits() & !0xff | u32::from(kind))
}

#[derive(Clone, Copy, Debug)]
pub struct ConstraintBody {
    pub principal: Basis,
    pub center: [f32; 3],
    pub inverse_inertia: [f32; 3],
    pub inverse_mass: f32,
}

pub(super) fn project(basis: Basis, axis: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| (axis[1] * basis[1][i] + axis[0] * basis[0][i]) + axis[2] * basis[2][i])
}

fn angular_inverse_mass(
    a: ConstraintBody,
    b: ConstraintBody,
    axis_a: [f32; 3],
    axis_b: [f32; 3],
) -> [f32; 3] {
    std::array::from_fn(|i| {
        axis_b[i] * axis_b[i] * b.inverse_inertia[i] + axis_a[i] * axis_a[i] * a.inverse_inertia[i]
    })
}

#[derive(Clone, Copy, Debug)]
pub struct AngularLockRow {
    pub axis_a: [f32; 3],
    pub axis_b: [f32; 3],
    pub effective_mass: f32,
    pub correction: f32,
}

/// Complete 140d3d720; the two perpendicular rows in a hinge use this builder.
pub fn angular_lock_row(
    a: ConstraintBody,
    b: ConstraintBody,
    reference: [f32; 3],
    axis: [f32; 3],
    perpendicular: [f32; 3],
    inverse_step_tau: f32,
    damping: f32,
) -> AngularLockRow {
    let mut axis_a = project(a.principal, axis);
    let axis_b = project(b.principal, axis.map(|v| -v));
    let inverse = angular_inverse_mass(a, b, axis_a, axis_b);
    let effective_mass =
        damping * reciprocal((inverse[1] + inverse[0]) + inverse[2] + f32::from_bits(0x34000000));
    let error = (perpendicular[1] * reference[1] + perpendicular[0] * reference[0])
        + perpendicular[2] * reference[2];
    axis_a[0] = schema_axis(axis_a[0], 12);
    AngularLockRow {
        axis_a,
        axis_b,
        effective_mass,
        correction: (0. - error) * inverse_step_tau,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct LinearLockRow {
    pub axis: [f32; 3],
    pub angular_a: [f32; 3],
    pub angular_b: [f32; 3],
    pub effective_mass: f32,
    pub correction: f32,
    pub inverse_effective_mass: f32,
}

/// Complete 140d3d070; a bilateral linear axis through the body's constraint pivot.
pub fn linear_lock_row(
    a: ConstraintBody,
    b: ConstraintBody,
    pivot_a: [f32; 3],
    pivot_b: [f32; 3],
    axis: [f32; 3],
    inverse_step_tau: f32,
    damping: f32,
) -> LinearLockRow {
    let ra: [f32; 3] = std::array::from_fn(|i| pivot_a[i] - a.center[i]);
    let rb: [f32; 3] = std::array::from_fn(|i| pivot_a[i] - b.center[i]);
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let angular_a = project(a.principal, cross(ra, axis));
    let angular_b = project(b.principal, cross(axis, rb));
    let inverse = angular_inverse_mass(a, b, angular_a, angular_b);
    let mass = (b.inverse_mass + a.inverse_mass).max(f32::from_bits(0x28800000));
    let denominator = (inverse[0] + inverse[2]) + (inverse[1] + mass);
    let effective_mass = damping * reciprocal(denominator);
    let gap: [f32; 3] = std::array::from_fn(|i| pivot_b[i] - pivot_a[i]);
    let correction = ((gap[1] * axis[1] + gap[0] * axis[0]) + gap[2] * axis[2]) * inverse_step_tau;
    let mut packed_axis = axis;
    packed_axis[0] = schema_axis(axis[0], 5);
    LinearLockRow {
        axis: packed_axis,
        angular_a,
        angular_b,
        effective_mass,
        correction,
        inverse_effective_mass: denominator,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AngularMotorRow {
    pub axis_a: [f32; 3],
    pub axis_b: [f32; 3],
    pub effective_mass: f32,
    pub initial_impulse: f32,
    pub maximum_impulse: f32,
    pub minimum_impulse: f32,
    pub target_velocity: f32,
    pub tau: f32,
    pub damping: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct HingeHistory {
    pub initialized: bool,
    pub previous_angle: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct AngularVelocityAccumulator {
    pub current: [f32; 3],
    pub initial: [f32; 3],
    pub inverse_inertia: [f32; 3],
}

impl AngularMotorRow {
    /// Schema 15 in 14129af90. The solver keeps its initial velocity separate
    /// from accumulated corrections; dropping that term changes motor speeds.
    /// Returns the applied impulse and the row's saturation scale.
    pub fn solve(
        self,
        a: &mut AngularVelocityAccumulator,
        b: &mut AngularVelocityAccumulator,
        global_tau: f32,
        step_fraction: f32,
    ) -> [f32; 2] {
        let velocity: [f32; 3] = std::array::from_fn(|i| {
            ((a.current[i] - a.initial[i]) * self.axis_a[i]
                + (b.current[i] - b.initial[i]) * self.axis_b[i])
                * self.damping
                + (a.initial[i] * self.axis_a[i] + b.initial[i] * self.axis_b[i])
                    * global_tau
                    * self.tau
        });
        let requested = (((self.target_velocity * step_fraction + self.initial_impulse)
            * self.tau)
            - ((velocity[1] + velocity[0]) + velocity[2]))
            * self.effective_mass;
        let (impulse, saturation) = if requested > self.maximum_impulse {
            (
                self.maximum_impulse,
                reciprocal(requested) * self.maximum_impulse,
            )
        } else if requested < self.minimum_impulse {
            (
                self.minimum_impulse,
                reciprocal(requested) * self.minimum_impulse,
            )
        } else {
            (requested, 1.)
        };
        for i in 0..3 {
            a.current[i] += impulse * a.inverse_inertia[i] * self.axis_a[i];
            b.current[i] += impulse * b.inverse_inertia[i] * self.axis_b[i];
        }
        [impulse, saturation]
    }
}

pub struct HingeRowInput {
    pub axis: usize,
    pub frame_a: Basis,
    pub frame_b: Basis,
    pub principal_a: Basis,
    pub principal_b: Basis,
    pub inverse_inertia_a: [f32; 3],
    pub inverse_inertia_b: [f32; 3],
    pub target_angle: f32,
    pub step: MotorStep,
    pub warm_start_scale: f32,
    pub impulse_seconds: f32,
}

fn dot(a: [f32; 4], b: [f32; 4]) -> f32 {
    (a[1] * b[1] + a[0] * b[0]) + a[2] * b[2]
}

/// 140c4cf70's plain hinge path. Multi-turn limit atoms have a separate
/// runtime layout and are not passed to this constructor.
pub fn hinge_motor_row(
    motor: &mut ConstraintMotor,
    history: &mut HingeHistory,
    input: HingeRowInput,
) -> AngularMotorRow {
    let a = input.frame_a[(input.axis + 1) % 3];
    let b = input.frame_b[(input.axis + 2) % 3];
    let axis_b = input.frame_b[input.axis];
    let cross = [
        axis_b[2] * b[1] - b[2] * axis_b[1],
        axis_b[0] * b[2] - b[0] * axis_b[2],
        axis_b[1] * b[0] - b[1] * axis_b[0],
        0.,
    ];
    let angle = hinge_angle(dot(b, a), dot(cross, a));
    let previous = if history.initialized {
        history.previous_angle
    } else {
        angle
    };
    let world_axis = input.frame_a[input.axis];
    let project = |basis: Basis, sign: f32| {
        std::array::from_fn::<_, 3, _>(|i| {
            ((sign * world_axis[1]) * basis[1][i] + (sign * world_axis[0]) * basis[0][i])
                + (sign * world_axis[2]) * basis[2][i]
        })
    };
    let mut axis_a = project(input.principal_a, 1.);
    let axis_b = project(input.principal_b, -1.);
    let inverse: [f32; 3] = std::array::from_fn(|i| {
        axis_b[i] * axis_b[i] * input.inverse_inertia_b[i]
            + axis_a[i] * axis_a[i] * input.inverse_inertia_a[i]
    });
    let effective_mass =
        reciprocal((inverse[1] + inverse[0]) + inverse[2] + f32::from_bits(0x3400_0000));
    let command = motor.command(MotorStep {
        position_error: input.target_angle - previous,
        previous_position_error: previous - angle,
        ..input.step
    });
    history.initialized = true;
    history.previous_angle = input.target_angle;
    axis_a[0] = schema_axis(axis_a[0], 15);
    AngularMotorRow {
        axis_a,
        axis_b,
        effective_mass,
        initial_impulse: command[0] * input.warm_start_scale,
        maximum_impulse: command[2] * input.impulse_seconds,
        minimum_impulse: command[3] * input.impulse_seconds,
        target_velocity: command[1],
        tau: command[4],
        damping: command[5],
    }
}


pub mod contact;
