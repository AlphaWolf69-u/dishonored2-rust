//! World and trigger winds sampled by camera fog, physics and vegetation:
//! 77edf0, 77fbc0, 77fec0, 780010/90/b0, and the wind manager's 7b7be0.
use crate::noise::PERMUTATION;
use bevy_math::Vec3;

pub use crate::assets::entities::wind::WindSettings;

#[derive(Clone)]
pub struct Wind {
    settings: WindSettings,
    direction: Vec3,
    main_speed: f32,
    speed_variation: f32,
    pub previous_phase: f32,
    pub phase: f32,
}
impl Wind {
    pub fn new(settings: WindSettings) -> Self {
        let d = settings.direction;
        let squared = (d.y * d.y + d.x * d.x + d.z * d.z).max(f32::from_bits(0x00800000));
        let direction = d * (1. / squared.sqrt());
        Self {
            settings,
            direction,
            main_speed: settings.main_speed,
            speed_variation: settings.speed_variation,
            previous_phase: 0.,
            phase: 0.,
        }
    }
    pub fn set_speeds(&mut self, main: f32, variation: f32) {
        self.main_speed = main;
        self.speed_variation = variation;
    }
    pub fn reset_speeds(&mut self) {
        self.set_speeds(self.settings.main_speed, self.settings.speed_variation);
    }
    pub fn advance(&mut self, actor_delta: f32) {
        self.previous_phase = self.phase;
        self.phase = actor_delta * self.main_speed + self.phase;
    }
    pub fn velocity(&self, position: Vec3) -> Vec3 {
        let d = self.direction;
        let coordinate = (position.y * d.y + d.x * position.x + position.z * d.z) - self.phase;
        let noise = fractal_noise(
            self.settings.octaves,
            self.settings.persistence,
            self.settings.frequency,
            coordinate,
        );
        let speed = noise * self.speed_variation + self.main_speed;
        let mut seed = (speed * 1000.) as i64 as u32;
        let mut random = || {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            ((seed >> 10) & 0x7fff) as f32 * f32::from_bits(0x38000100) * 2. - 1.
        };
        let x = random();
        let y = random();
        let z = random();
        Vec3::new(
            (x * self.settings.noise_ratio + d.x) * speed,
            (y * self.settings.noise_ratio + d.y) * speed,
            (z * self.settings.noise_ratio + d.z) * speed,
        )
    }
}

impl Wind {
    /// 77fbc0: one vegetation windInfo record, `[previousWind, wind]` at
    /// +0/+0x10. Each half is the speed-scaled direction normalized again,
    /// with its length in w; the noise ratio's random jitter is not used.
    pub fn center_wind(&self, center: Vec3) -> [[f32; 4]; 2] {
        let d = self.direction;
        let sample = |offset: f32| {
            let coordinate = (center.x * d.x + d.y * center.y + center.z * d.z) - offset;
            let noise = fractal_noise(
                self.settings.octaves,
                self.settings.persistence,
                self.settings.frequency,
                coordinate,
            );
            let speed = noise * self.speed_variation + self.main_speed;
            let v = d * speed;
            let squared = v.y * v.y + v.x * v.x + v.z * v.z;
            let scale = 1. / squared.max(f32::from_bits(0x00800000)).sqrt();
            [v.x * scale, v.y * scale, scale * v.z, scale * squared]
        };
        [sample(self.previous_phase), sample(self.phase)]
    }
}

/// The wind component a center points at (world+0x248 in 339160).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum WindOwner {
    /// The registered world wind (882630, world+0x4e8): the same component
    /// that drives camera fog, not a copy.
    World,
    /// `WindManager::triggers[index]`.
    Trigger(usize),
}

/// Immutable phases/settings copied from the canonical owners after component
/// think. This samples the same fields; it never advances another wind clock.
#[derive(Default)]
pub struct WindSnapshot {
    world: Option<Wind>,
    triggers: std::collections::BTreeMap<String, (i32, Wind)>,
}
impl WindSnapshot {
    pub fn capture(world: Option<&Wind>, manager: Option<&WindManager>) -> Result<Self, String> {
        let mut triggers = std::collections::BTreeMap::new();
        if let Some(manager) = manager {
            if manager.trigger_entities.len() != manager.triggers.len()
                || manager.trigger_shapes.len() != manager.triggers.len()
            {
                return Err("wind owner identities do not match canonical wind payloads".into());
            }
            for ((entity, wind), (priority, _, _)) in manager
                .trigger_entities
                .iter()
                .zip(&manager.triggers)
                .zip(&manager.trigger_shapes)
            {
                triggers.insert(entity.clone(), (*priority, wind.clone()));
            }
        }
        Ok(Self {
            world: world.cloned(),
            triggers,
        })
    }

    /// 677ec0 queries ordinary trigger layer16. 678070 replaces only a strictly
    /// lower priority; completed absence falls back to the registered world wind.
    pub(crate) fn velocity(
        &self,
        geometry: &super::world_point_query::level::LevelPointQueries,
        query: &mut super::world_point_query::WorldPointQuery,
        point: [f32; 3],
    ) -> Result<[f32; 3], String> {
        let mut selected: Option<&(i32, Wind)> = None;
        for entity in geometry.wind_entities(query, point)? {
            let wind = self
                .triggers
                .get(entity)
                .ok_or_else(|| format!("wind payload was not published for {entity}"))?;
            if selected.is_none_or(|previous| previous.0 < wind.0) {
                selected = Some(wind);
            }
        }
        Ok(selected
            .map(|(_, wind)| wind)
            .or(self.world.as_ref())
            .map_or([0.; 3], |wind| {
                wind.velocity(Vec3::from_array(point)).to_array()
            }))
    }
}

/// arkWindManager (game+0x30f110) after PostLoadMap 7b7be0: the wind owning
/// each shared wind center (FUN_140295e40's list, world+0x240/+0x248).
pub struct WindManager {
    pub triggers: Vec<Wind>,
    /// Stable entity identities for immutable point-query publications.
    pub trigger_entities: Vec<String>,
    /// Each trigger wind's 1405ff500 priority, start state and shape, for
    /// rigid bodies that track the triggers they overlap.
    pub trigger_shapes: Vec<(i32, bool, super::trigger_volume::TriggerVolume)>,
    /// Per center; None where no world wind is registered (a null pointer).
    assignments: Vec<Option<WindOwner>>,
    /// Centers whose top-priority triggers differ only by physics query order.
    pub ambiguous_centers: usize,
}

/// A trigger-linked wind and its arkCpntWind lifecycle state at PostLoadMap.
pub struct TriggerWindSource {
    pub entity: String,
    pub settings: WindSettings,
    pub priority: i32,
    pub volume: super::trigger_volume::TriggerVolume,
    /// Component state +0x1c bits 2..3 >= 2 (started, or stop pending).
    pub started: bool,
}

/// Trigger winds of a level with their installed shapes. Spawned map
/// components are started before PostLoadMap: every wind in the live
/// madinventor_p capture had state 2 (+0x1c = 0x2000000a).
pub fn trigger_wind_sources(
    catalog: &crate::archive::Catalog,
    document: &crate::entities::Document,
) -> Result<Vec<TriggerWindSource>, String> {
    trigger_wind_sources_with_sources(catalog, document, &mut crate::physworld::source::ShapeSources::uncached(catalog))
}

pub(crate) fn trigger_wind_sources_with_sources(
    catalog: &crate::archive::Catalog, document: &crate::entities::Document,
    sources: &mut crate::physworld::source::ShapeSources,
) -> Result<Vec<TriggerWindSource>, String> {
    let read = |name: &str| {
        catalog
            .read(name)
            .map(|bytes| bytes.map(crate::entities::owned_declaration_text))
            .map_err(|error| error.to_string())
    };
    let result: Vec<_> = crate::entities::wind::trigger_winds(document, read)?
        .into_iter()
        .map(|trigger| {
            let model = trigger.model.as_deref().ok_or_else(|| {
                format!("{}: trigger wind has no renderModelInfo shape", trigger.entity)
            })?;
            Ok(TriggerWindSource {
                entity: trigger.entity.clone(),
                settings: trigger.wind.settings,
                priority: trigger.wind.priority,
                volume: super::trigger_volume::TriggerVolume::load_with_sources(
                    catalog,
                    &trigger.entity,
                    model,
                    trigger.position,
                    trigger.rotation,
                    sources,
                    crate::physworld::source::ShapeUse::Wind,
                )?,
                started: true,
            })
        })
        .collect::<Result<_, String>>()?;
    if std::env::var("DH2_DEBUG_TRIGGER_SOURCES").as_deref() == Ok("1") {
        let mut crc = flate2::Crc::new();
        for source in &result {
            crc.update(source.entity.as_bytes());
            crc.update(format!("{:?}{:?}{:?}", source.priority, source.started, source.volume).as_bytes());
            crc.update(&[0]);
        }
        eprintln!("MEMORY wind trigger geometry: count={} signature={:08x}", result.len(), crc.sum());
    }
    Ok(result)
}

impl WindManager {
    /// 7b7be0: every center starts on the world wind (882630, world+0x4e8).
    /// Each started trigger wind whose shape contains the center is inserted
    /// before the first candidate of lower-or-equal 1405ff500 priority; the
    /// head of that list replaces the default.
    pub fn post_load_map(
        world_registered: bool,
        triggers: Vec<TriggerWindSource>,
        centers: &[[f32; 3]],
    ) -> Self {
        let mut ambiguous_centers = 0;
        let assignments = centers
            .iter()
            .map(|&center| {
                let mut best: Option<usize> = None;
                let mut tied = false;
                for (index, trigger) in triggers.iter().enumerate() {
                    if !trigger.started || !trigger.volume.contains(center) {
                        continue;
                    }
                    match best {
                        Some(current) if triggers[current].priority > trigger.priority => {}
                        Some(current) if triggers[current].priority == trigger.priority => {
                            tied |= triggers[current].settings != trigger.settings;
                        }
                        _ => {
                            best = Some(index);
                            tied = false;
                        }
                    }
                }
                ambiguous_centers += usize::from(tied);
                best.map(WindOwner::Trigger)
                    .or(world_registered.then_some(WindOwner::World))
            })
            .collect();
        let trigger_entities = triggers.iter().map(|trigger| trigger.entity.clone()).collect();
        let (triggers, trigger_shapes) = triggers
            .into_iter()
            .map(|t| (Wind::new(t.settings), (t.priority, t.started, t.volume)))
            .unzip();
        Self {
            triggers,
            trigger_entities,
            trigger_shapes,
            assignments,
            ambiguous_centers,
        }
    }

    pub fn assignment(&self, center: usize) -> Option<WindOwner> {
        self.assignments.get(center).copied().flatten()
    }

    /// 7800b0 on every trigger wind component, with its owner's actor delta.
    /// The world wind advances with its own owner.
    pub fn advance(&mut self, actor_delta: f32) {
        for wind in &mut self.triggers {
            wind.advance(actor_delta);
        }
    }

    /// 339160 -> 77fbc0 for one center; None for a null wind pointer.
    pub fn center_wind(
        &self,
        world: Option<&Wind>,
        center: usize,
        position: [f32; 3],
    ) -> Option<[[f32; 4]; 2]> {
        let wind = match self.assignment(center)? {
            WindOwner::World => world?,
            WindOwner::Trigger(index) => &self.triggers[index],
        };
        Some(wind.center_wind(Vec3::from_array(position)))
    }
}

/// 10de00: ridged accumulation modulates each next octave by the sum so far.
fn fractal_noise(octaves: i32, persistence: f32, mut frequency: f32, position: f32) -> f32 {
    let mut sum: f32 = 0.;
    let mut amplitude = 1.;
    for _ in 0..octaves {
        let sample = simplex_noise(frequency * position);
        frequency = frequency * 2.;
        let weighted = sample * amplitude;
        amplitude = amplitude * persistence;
        sum = sum + (1. - sum.abs()) * weighted;
    }
    sum
}

/// 10df10: the one-dimensional simplex kernel, including the nonpositive
/// lattice convention. The hash uses the standard Perlin permutation, also
/// published at https://mrl.cs.nyu.edu/~perlin/noise/ .
fn simplex_noise(mut position: f32) -> f32 {
    let mut lattice = position as i32;
    if position <= 0. {
        lattice = lattice.wrapping_sub(1);
    }
    position = position - lattice as f32;
    let next = position - 1.;
    let weight = 1. - position * position;
    let weight = weight * weight;
    let next_weight = 1. - next * next;
    let next_weight = next_weight * next_weight;
    let gradient = |index: i32| {
        let hash = PERMUTATION[(index as u32 & 255) as usize];
        let value = f32::from(hash & 7) + 1.;
        if hash & 8 != 0 {
            -value
        } else {
            value
        }
    };
    (gradient(lattice.wrapping_add(1)) * next * next_weight * next_weight
        + gradient(lattice) * position * weight * weight)
        * f32::from_bits(0x3eca3d71)
}

