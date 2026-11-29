//! Shared initial-velocity rotation and cone sampling (1f86c0/1dcc70/1dcf60).
use super::{orientation::normalize, parameters::VectorParameter, space::ParticleSpace};
use crate::{
    float::{add, multiply, subtract},
    gameplay::reference_frame::{axis_angle_basis, basis_product},
};

/// The cached linear/center/angular record at stage+160 (1db610/1db630).
/// The owner must publish its real velocity before enabling inheritance.
#[derive(Clone, Copy, Default)]
pub struct SpawnVelocity {
    pub linear: [f32; 3],
    pub center: [f32; 3],
    pub angular: [f32; 3],
    pub angular_enabled: bool,
}
impl SpawnVelocity {
    /// 1db7b0 samples linear before angular using the caller's cycle-seed copy.
    pub fn sample(
        source: &Self,
        definition: &crate::assets::fx::particle_declaration::ParticleVelocityInheritance,
        fraction: f32,
        seed: &mut u32,
    ) -> Result<Self, String> {
        let linear = definition.linear.sample(fraction, seed)?;
        let linear = source.linear.map(|value| multiply(linear, value));
        let angular = definition.angular.sample(fraction, seed)?;
        let angular = source.angular.map(|value| multiply(angular, value));
        Ok(Self {
            linear,
            center: source.center,
            angular,
            angular_enabled: angular.iter().fold(0, |bits, value| bits | value.to_bits())
                & 0x7fff_ffff
                != 0,
        })
    }

    /// 1db6e0 uses geometric axis dot products for angular velocity, subtracts
    /// the system origin from the center, and explicitly clears linear motion.
    pub fn make_local(&mut self, pose: crate::gameplay::reference_frame::ReferenceFrame) {
        self.center = std::array::from_fn(|i| subtract(self.center[i], pose.position[i]));
        let angular = self.angular;
        self.angular = std::array::from_fn(|i| {
            let axis = pose.basis[i];
            let pair = if i == 0 {
                add(multiply(angular[1], axis[1]), multiply(angular[0], axis[0]))
            } else {
                add(multiply(angular[0], axis[0]), multiply(angular[1], axis[1]))
            };
            add(pair, multiply(angular[2], axis[2]))
        });
        self.linear = [0.; 3];
    }

    pub fn at_point(&self, position: [f32; 3]) -> [f32; 3] {
        if !self.angular_enabled {
            return self.linear;
        }
        let delta: [f32; 3] = std::array::from_fn(|i| subtract(position[i], self.center[i]));
        [
            add(
                subtract(
                    multiply(self.angular[1], delta[2]),
                    multiply(self.angular[2], delta[1]),
                ),
                self.linear[0],
            ),
            add(
                subtract(
                    multiply(self.angular[2], delta[0]),
                    multiply(self.angular[0], delta[2]),
                ),
                self.linear[1],
            ),
            add(
                subtract(
                    multiply(self.angular[0], delta[1]),
                    multiply(self.angular[1], delta[0]),
                ),
                self.linear[2],
            ),
        ]
    }
}

pub struct SpawnOrientation {
    pub angles: VectorParameter,
    pub worldspace: bool,
    pub order: usize,
}
impl Default for SpawnOrientation {
    /// 1f8940 initializes zero angles, local axes and order0.
    fn default() -> Self {
        Self {
            angles: VectorParameter::constant([0.; 3]),
            worldspace: false,
            order: 0,
        }
    }
}
impl SpawnOrientation {
    pub fn sample(
        &self,
        age: f32,
        space: &ParticleSpace,
        seed: &mut u32,
    ) -> Result<[[f32; 3]; 3], String> {
        let angles = self.angles.sample(age, seed)?;
        let basis = space.basis(self.worldspace);
        rotation_basis(angles, self.order, basis)
    }
}

/// Shared six-order Euler composition used by initial velocity and PMODEL
/// emission (1401f96c0, 1401fa400) and mesh publication (1401eaa40): each
/// angle in degrees times -pi/180, the principal-axis rotations of 14010e6a0
/// (rows = axes; X [[1,0,0],[0,c,s],[0,-s,c]], Y [[c,0,-s],[0,1,0],[s,0,c]],
/// Z [[c,s,0],[-s,c,0],[0,0,1]]) multiplied in the order's sequence by
/// 1400a55d0, then applied to the caller's axes (14000dce0, M x basis).
pub fn rotation_basis(
    angles: [f32; 3],
    order: usize,
    basis: [[f32; 3]; 3],
) -> Result<[[f32; 3]; 3], String> {
    // The source stores the six overlapping triples in a thirteen-int table.
    let order = [
        [0, 1, 2],
        [2, 0, 1],
        [1, 2, 0],
        [0, 2, 1],
        [1, 0, 2],
        [2, 1, 0],
    ]
    .get(order)
    .copied()
    .ok_or("particle rotation order exceeds six modes")?;
    let rotation = |axis: usize| -> [[f32; 3]; 3] {
        let angle = multiply(angles[axis], f32::from_bits(0xbc8e_fa35));
        let (s, c) = (crate::float::sinf(angle), crate::float::cosf(angle));
        let n = f32::from_bits(s.to_bits() ^ 0x8000_0000);
        match axis {
            0 => [[1., 0., 0.], [0., c, s], [0., n, c]],
            1 => [[c, 0., n], [0., 1., 0.], [s, 0., c]],
            _ => [[c, s, 0.], [n, c, 0.], [0., 0., 1.]],
        }
    };
    let product = |left: [[f32; 3]; 3], right: [[f32; 3]; 3]| basis_product(left, right);
    Ok(product(
        product(
            product(rotation(order[0]), rotation(order[1])),
            rotation(order[2]),
        ),
        basis,
    ))
}

fn cross(first: [f32; 3], second: [f32; 3]) -> [f32; 3] {
    [
        subtract(multiply(first[1], second[2]), multiply(first[2], second[1])),
        subtract(multiply(first[2], second[0]), multiply(first[0], second[2])),
        subtract(multiply(first[0], second[1]), multiply(first[1], second[0])),
    ]
}

/// 1dcc70 tries up to four random unit vectors to avoid a nearly parallel
/// direction. Its returned cross product is deliberately not normalized.
pub fn perpendicular(direction: [f32; 3], seed: &mut u32) -> [f32; 3] {
    let mut random = [0.; 3];
    for _ in 0..4 {
        random = std::array::from_fn(|_| subtract(multiply(crate::random::lcg_unit(seed), 2.), 1.));
        normalize(&mut random);
        let dot = add(
            add(
                multiply(random[1], direction[1]),
                multiply(random[0], direction[0]),
            ),
            multiply(random[2], direction[2]),
        );
        if dot.abs() < f32::from_bits(0x3f66_6666) {
            break;
        }
    }
    cross(direction, random)
}

/// 111590/0fb7b0's origin-zero vector rotation uses degrees and an already
/// prepared axis. It retains axis length instead of silently normalizing it.
pub fn rotate(value: [f32; 3], axis: [f32; 3], degrees: f32) -> [f32; 3] {
    let basis = axis_angle_basis(axis, multiply(f32::from_bits(0x3c8e_fa35), degrees));
    std::array::from_fn(|i| {
        let pair = if i == 0 {
            add(
                multiply(value[1], basis[1][i]),
                multiply(value[0], basis[0][i]),
            )
        } else {
            add(
                multiply(value[0], basis[0][i]),
                multiply(value[1], basis[1][i]),
            )
        };
        add(pair, multiply(value[2], basis[2][i]))
    })
}

/// 1dcf60 samples an azimuth even for a zero-width cone when velocity has
/// nonzero length. Those random draws affect the subsequent sprite state.
pub fn spray(velocity: [f32; 3], half_angle: f32, seed: &mut u32) -> [f32; 3] {
    let mut direction = velocity;
    if normalize(&mut direction) < f32::from_bits(0x3400_0000) {
        return velocity;
    }
    let side = perpendicular(direction, seed);
    let tangent = cross(side, direction);
    let tangent = rotate(
        tangent,
        direction,
        multiply(crate::random::lcg_unit(seed), 360.),
    );
    rotate(
        velocity,
        tangent,
        f32::from_bits(half_angle.to_bits() ^ 0x8000_0000),
    )
}
