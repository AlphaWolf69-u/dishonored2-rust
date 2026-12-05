//! The player body anim tree subset that places `camera_jnt`
//! (`animtree_player_body.animtree`): the loco node (arkAnimTreeNode_Loco,
//! update FUN_1406f4c70) for the body and the camera bob, their blendarray
//! chains (FUN_1406e7cb0) and the Edge joint blends (lerp FUN_1412e6000,
//! additive FUN_1412e4c70) through the command executor (FUN_14024b600).
//!
//! `locoBobAdditives = body ⊕ bobAmount·bob ⊕ additives`, then the root's
//! lean layers (`body.rs`). Supported AnimBasic additives are implemented
//! here; Midnight playback lives in player::midnight. Paused grapple leaves
//! share this sampler; versus retains its separate input producer.
use hashbrown::HashMap;

use crate::{
    edge_animation::{slerp, EdgeAnimation},
    edge_skeleton::JointRestPose,
};

/// A sampled pose with its per-joint weights (0..255).
#[derive(Clone, Debug, PartialEq)]
pub struct Pose {
    pub joints: Vec<JointRestPose>,
    pub weights: Vec<u8>,
}

/// Paused additive leaves driven by shared frame inputs (776840). Frames
/// belong to the body driver; each receiving tree samples its own clip.
#[derive(Clone, Copy, Debug, Default)]
pub struct PausedAdditives {
    pub clips: [Option<usize>; 2],
    pub frames: [f32; 2],
    pub blend: f32,
}
impl PausedAdditives {
    pub fn apply(
        &self,
        pose: &mut Pose,
        animations: &[EdgeAnimation],
        rest: &[JointRestPose],
    ) -> Result<(), String> {
        if self.blend <= 0.0 {
            return Ok(());
        }
        for (clip, frame) in self.clips.into_iter().zip(self.frames) {
            if let Some(index) = clip {
                let animation = animations
                    .get(index)
                    .ok_or("paused additive clip is not admitted")?;
                let layer = sample(animation, rest, frame / animation.frame_rate)?;
                blend_add(pose, &layer, self.blend);
            }
        }
        Ok(())
    }
}

/// Executor op 2: sample at `time`, remove root motion per the clip's
/// m_flags (bits 1..3 root T, bit 4 root R; always on for the body tree), and
/// take the clip's weight bytes (255 when it has none).
pub fn sample(
    animation: &EdgeAnimation,
    rest: &[JointRestPose],
    time: f32,
) -> Result<Pose, String> {
    let mut joints = animation.sample(rest, time)?;
    if let Some(root) = joints.first_mut() {
        let flags = animation.flags;
        for (bit, axis) in [(1, 0), (2, 1), (3, 2)] {
            if flags & (1 << bit) != 0 {
                root.translation[axis] = 0.0;
            }
        }
        if flags & (1 << 4) != 0 {
            root.rotation = [0.0, 0.0, 0.0, 1.0];
        }
    }
    // Joints past a weighted clip's weight table are not part of its mask.
    let weights = match animation.joint_weights() {
        Some(bytes) => (0..joints.len())
            .map(|i| bytes.get(i).copied().unwrap_or(0))
            .collect(),
        None => vec![255; joints.len()],
    };
    Ok(Pose { joints, weights })
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let [ax, ay, az, aw] = a;
    let [bx, by, bz, bw] = b;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

fn lerp3(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// FUN_1412e6000: per-joint weighted lerp of `b` over `a`.
pub fn blend_lerp(a: &mut Pose, b: &Pose, alpha: f32) {
    for j in 0..a.joints.len().min(b.joints.len()) {
        let (wa, wb) = (a.weights[j] as f32 / 255.0, b.weights[j] as f32 / 255.0);
        let (aw, bw) = (a.weights[j], b.weights[j]);
        let top = wa.max(wb);
        let t = if top > 0.0 {
            (if wa < wb {
                (wb - wa) + wa * alpha
            } else {
                wb * alpha
            }) / top
        } else {
            0.0
        };
        if aw != 0 && bw != 0 {
            let (ja, jb) = (a.joints[j].clone(), &b.joints[j]);
            a.joints[j] = JointRestPose {
                rotation: slerp(ja.rotation, jb.rotation, t),
                translation: lerp3(ja.translation, jb.translation, t),
                scale: lerp3(ja.scale, jb.scale, t),
            };
        } else if bw != 0 {
            a.joints[j] = b.joints[j].clone();
        }
        a.weights[j] = ((t * wb + (1.0 - t) * wa) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
    }
}

/// FUN_1412e4c70 (mode 0): the additive pose is applied as an absolute delta.
pub fn blend_add(a: &mut Pose, b: &Pose, alpha: f32) {
    for j in 0..a.joints.len().min(b.joints.len()) {
        let (aw, bw) = (a.weights[j], b.weights[j]);
        if aw == 0 || bw == 0 {
            continue;
        }
        let t = bw as f32 / 255.0 * alpha;
        let ja = a.joints[j].clone();
        let jb = &b.joints[j];
        a.joints[j] = JointRestPose {
            rotation: slerp(ja.rotation, quat_mul(ja.rotation, jb.rotation), t),
            translation: std::array::from_fn(|i| ja.translation[i] + t * jb.translation[i]),
            scale: std::array::from_fn(|i| ja.scale[i] * (t * jb.scale[i] + (1.0 - t))),
        };
        a.weights[j] = (aw as u16 + bw as u16).min(255) as u8;
    }
}

/// FUN_1401a5b00: wrap to (-180, 180].
pub fn wrap180(mut degrees: f32) -> f32 {
    degrees = degrees.rem_euclid(360.0);
    if degrees > 180.0 {
        degrees -= 360.0;
    }
    degrees
}

/// Integer degrees of `angle + 180` in [0, 360), its quadrant and fraction
/// (q: 0 back, 1 right, 2 front, 3 left).
fn quadrant(angle: f32) -> (usize, f32, bool) {
    let a = ((angle + 180.0).rem_euclid(360.0)) as i32 % 360;
    let q = ((a / 90) as usize).min(3);
    (q, (a % 90) as f32 / 90.0, a % 90 != 0)
}

/// One speed definition: clips and clip speeds for back, right, front, left.
#[derive(Clone, Debug, PartialEq)]
pub struct SpeedSet {
    pub clips: [usize; 4],
    pub speeds: [f32; 4],
}

impl SpeedSet {
    /// FUN_140242210: the set's speed at `angle`.
    fn speed_at(&self, angle: f32) -> f32 {
        let (q, f, between) = quadrant(angle);
        let v = self.speeds[q];
        if between && v >= 0.0 {
            (1.0 - f) * v + f * self.speeds[(q + 1) & 3]
        } else {
            v
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Transition {
    pub clip: usize,
    pub blend_in: f32,
    pub blend_out: f32,
}

/// Compiled loco decl data for one node (body: m_body/transitions; bob:
/// m_bob, no transitions).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LocoData {
    /// stance → speed sets (Idle, Walk, Run, Sprint), `None` when undefined.
    pub stances: HashMap<String, [Option<SpeedSet>; 4]>,
    pub transitions: HashMap<(String, String), Transition>,
    /// The selected arm's authored Swimming idle leaf.
    pub swimming_idle: Option<usize>,
    /// Authored idle leaves, keyed by the same stance/equipment key as stances.
    pub idle_clips: HashMap<String, usize>,
    pub idle_blend: [f32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
struct LocoIdle {
    clip: Option<usize>,
    weight: f32,
    elapsed: f32,
    fade_out: Option<f32>,
}

/// The stance manager (node+0xd08, FUN_1406fcf90/fd5b0/fd760/fd400).
#[derive(Clone, Debug, Default, PartialEq)]
struct StanceManager {
    state: u8,
    blend: f32,
    transition_duration: f32,
    transition_out: f32,
    p: f32,
    p3: f32,
    transition_weight: f32,
    from: Option<String>,
    to: Option<String>,
    transition_from: Option<String>,
    transition: Option<usize>,
    transition_time: f32,
    transition_event_frame: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocoNode {
    pub data: LocoData,
    manager: StanceManager,
    /// +0xe48, normalized phase shared by every clip.
    pub progress: f32,
    /// m_walkAnimAdditionalRateMultiplier (+0xbb8).
    pub rate_multiplier: f32,
    /// (clip, weight, clip speed).
    inputs: Vec<(usize, f32, f32)>,
    transition_input: Option<(usize, f32, f32)>,
    idle: LocoIdle,
    /// None retains the existing scalar host; managed validation alone may
    /// bind a concrete movement-state owner. Do not invent that binding here.
    source_arm_move_state: Option<u32>,
}

impl LocoNode {
    /// Bounded, allocation-free snapshot for the existing hand history.
    pub fn swimming_snapshot(&self) -> SwimSnapshot {
        let mut inputs = [None; 8];
        for (out, &(clip, weight, _)) in inputs.iter_mut().zip(&self.inputs) {
            *out = Some((clip, weight));
        }
        SwimSnapshot {
            idle: self.idle.clip,
            idle_weight: self.idle.weight,
            idle_elapsed: self.idle.elapsed,
            progress: self.progress,
            inputs,
        }
    }
    /// F8-only description; no formatting or allocation during node updates.
    pub fn idle_diagnostic(&self) -> String {
        format!("stance={:?}->{:?} manager={} move_state={:?} clip={:?} weight={} elapsed={} fade_out={:?}",
            self.manager.from, self.manager.to, self.manager.state, self.source_arm_move_state,
            self.idle.clip, self.idle.weight, self.idle.elapsed, self.idle.fade_out)
    }

    pub fn new(data: LocoData) -> Self {
        Self {
            data,
            manager: StanceManager::default(),
            progress: 0.0,
            rate_multiplier: 1.0,
            inputs: Vec::new(),
            transition_input: None,
            idle: LocoIdle::default(),
            source_arm_move_state: None,
        }
    }

    /// Duration of the max-weight input (m_animDuration).
    pub fn dominant_duration(&self, animations: &[EdgeAnimation]) -> f32 {
        self.inputs
            .iter()
            .max_by(|a, b| a.1.total_cmp(&b.1))
            .map_or(0.0, |&(clip, _, _)| animations[clip].duration())
    }

    fn manage(&mut self, dt: f32, target: &str, speed: f32, animations: &[EdgeAnimation]) {
        let m = &mut self.manager;
        if m.from.is_none() {
            m.from = Some(target.to_owned());
            m.to = Some(target.to_owned());
        }
        if m.state == 0 && m.to.as_deref() != Some(target) {
            let from = m.from.clone().unwrap_or_default();
            m.to = Some(target.to_owned());
            let _moving = speed != 0.0;
            match self.data.transitions.get(&(from, target.to_owned())) {
                Some(t) => {
                    m.state = 2;
                    m.blend = t.blend_in;
                    m.transition_out = t.blend_out;
                    m.transition_duration = animations[t.clip].duration();
                    m.transition = Some(t.clip);
                    m.transition_time = 0.0;
                    m.transition_event_frame = -1.;
                }
                // m_defaultTransBlendDuration 0.
                None => {
                    m.state = 1;
                    m.blend = 0.0;
                }
            }
        }
        if m.transition.is_some() {
            m.transition_time += dt;
        }
        match m.state {
            1 | 2 | 4 | 5 => {
                m.p = (m.p + if m.blend > 0.0 { dt / m.blend } else { 1.0 }).min(1.0);
                if m.p >= 1.0 {
                    match m.state {
                        1 => {
                            m.from = m.to.clone();
                            m.state = 0;
                        }
                        2 => {
                            m.transition_from = m.from.clone();
                            m.state = 3;
                            m.p3 = 0.0;
                        }
                        _ => {
                            m.state = 0;
                            m.transition = None;
                        }
                    }
                    m.p = 0.0;
                }
                m.transition_weight = match m.state {
                    2 => m.p,
                    1 => 0.0,
                    _ => 1.0 - m.p,
                };
            }
            3 => {
                m.transition_weight = 1.0;
                let span = m.transition_duration - m.transition_out;
                m.p3 = (m.p3 + dt / span.max(0.1)).min(1.0);
                if m.transition_time >= span {
                    m.blend = m.transition_out;
                    m.from = m.to.clone();
                    // resetProgress = 1 (FUN_140702a50 writes u16 1 at +0x40).
                    m.state = 5;
                    self.progress = 0.0;
                }
            }
            _ => {}
        }
        if m.state == 0 {
            m.transition = None;
        }
    }

    fn stance_list(&self) -> Vec<(String, f32)> {
        let m = &self.manager;
        let from = m.from.clone().unwrap_or_default();
        let to = m.to.clone().unwrap_or_default();
        match m.state {
            1 => vec![(from, 1.0 - m.p), (to, m.p)],
            3 => vec![
                (m.transition_from.clone().unwrap_or_default(), 1.0 - m.p3),
                (to, m.p3),
            ],
            5 => vec![(to, 1.0)],
            _ => vec![(from, 1.0)],
        }
    }

    /// One node update (FUN_1406f4c70): stance manager, speed sets,
    /// direction pairs and the shared progress.
    pub fn update(
        &mut self,
        dt: f32,
        target: &str,
        speed: f32,
        angle: f32,
        animations: &[EdgeAnimation],
    ) {
        let speed = speed.max(0.0);
        let angle = wrap180(angle);
        self.manage(dt, target, speed, animations);
        // 6f9b90: the idle leaf starts when locomotion comes to rest,
        // fades in, and fades out over the declaration's idle blend time.
        // 6f9b90 uses the source stance, switching to the destination during
        // the final transition phase. A non-normal Loco move state clears the
        // idle leaf immediately; validated scalar arms currently bind state 0.
        let idle_stance = if self.manager.state == 5 {
            self.manager.to.as_deref()
        } else {
            self.manager.from.as_deref()
        };
        let selected_idle = idle_stance.and_then(|stance| {
            self.data.idle_clips.get(stance).copied().or_else(|| {
                (stance == "Swimming")
                    .then_some(self.data.swimming_idle)
                    .flatten()
            })
        });
        if self.source_arm_move_state.is_some_and(|state| state != 0) {
            self.idle = LocoIdle::default();
        }
        let stopped = speed <= f32::from_bits(0x3a83_126f);
        if let Some(clip) = self.idle.clip {
            self.idle.elapsed += dt;
            let mut started_fade = false;
            if self.idle.fade_out.is_none() && (!stopped || selected_idle.is_none()) {
                self.idle.fade_out = Some(0.0);
                started_fade = true;
            } else if self.idle.fade_out.is_none() && selected_idle != Some(clip) {
                self.idle.clip = selected_idle;
                self.idle.elapsed = 0.0;
            }
            if let Some(elapsed) = &mut self.idle.fade_out {
                if !started_fade {
                    *elapsed += dt;
                }
                let duration = self.data.idle_blend[1].max(0.001);
                self.idle.weight = self.idle.weight.min(1.0 - (*elapsed / duration).min(1.0));
                if *elapsed >= duration {
                    self.idle = LocoIdle::default();
                }
            } else {
                let duration = self.data.idle_blend[0];
                self.idle.weight = if duration > 0.0 {
                    (self.idle.weight + dt / duration).min(1.0)
                } else {
                    1.0
                };
            }
        } else if stopped && self.source_arm_move_state.is_none_or(|state| state == 0) {
            if let Some(clip) = selected_idle {
                self.idle.clip = Some(clip);
                self.idle.weight = if self.data.idle_blend[0] > 0.0 {
                    0.0
                } else {
                    1.0
                };
            }
        }
        self.inputs.clear();
        let (q, f, between) = quadrant(angle);
        for (stance, weight) in self.stance_list() {
            let Some(sets) = self.data.stances.get(&stance) else {
                continue;
            };
            let ratio = speed;
            let (mut lower, mut upper) = (None, None);
            let mut previous = -1.0f32;
            for set in sets.iter() {
                if ratio <= previous {
                    break;
                }
                let v = set.as_ref().map_or(-1.0, |s| s.speed_at(angle));
                if (0.0..=ratio).contains(&v) {
                    lower = set.as_ref().map(|s| (s, v));
                }
                if v > ratio {
                    upper = set.as_ref().map(|s| (s, v));
                }
                previous = v;
            }
            let w_lower = match (lower, upper) {
                (Some((_, vl)), Some((_, vu))) => 1.0 - (ratio - vl) / (vu - vl),
                _ => 1.0,
            };
            let mut pair = |set: &SpeedSet, w: f32| {
                self.inputs
                    .push((set.clips[q], (1.0 - f) * w, set.speeds[q]));
                if between {
                    self.inputs
                        .push((set.clips[(q + 1) & 3], f * w, set.speeds[(q + 1) & 3]));
                }
            };
            if let Some((set, _)) = lower {
                pair(set, weight * w_lower);
            }
            if let Some((set, _)) = upper {
                pair(set, weight * (1.0 - w_lower));
            }
        }
        self.inputs.truncate(8);
        // FUN_1406f33b0: one phase for every clip.
        let mut stride = 0.0;
        let mut dominant: Option<(f32, f32)> = None;
        for &(clip, w, clip_speed) in &self.inputs {
            if w > 0.0 {
                let duration = animations[clip].duration();
                stride += w * duration * clip_speed;
                if dominant.is_none_or(|(dw, _)| w > dw) {
                    dominant = Some((w, duration));
                }
            }
        }
        if let Some((_, duration)) = dominant.filter(|&(_, d)| d > 0.0) {
            let mut rate = if speed > 0.0 && stride / speed > 0.0 {
                duration / (stride / speed)
            } else {
                1.0
            };
            rate *= self.rate_multiplier;
            self.progress = (self.progress + dt * rate / duration).rem_euclid(1.0);
        }
        self.transition_input = self.manager.transition.map(|clip| {
            (
                clip,
                0.999 * self.manager.transition_weight,
                self.manager.transition_time,
            )
        });
    }

    /// The node's blendarray chain: inputs 6..13 then the transition (2),
    /// folded from the last with raw weights as BLEND (lerp) alphas.
    pub fn evaluate(
        &self,
        animations: &[EdgeAnimation],
        rest: &[JointRestPose],
    ) -> Result<Option<Pose>, String> {
        let mut children: Vec<(Pose, f32)> = Vec::new();
        if let Some(clip) = self.idle.clip.filter(|_| self.idle.weight > 1e-4) {
            let animation = &animations[clip];
            let time = if animation.duration() > 0.0 {
                self.idle.elapsed.rem_euclid(animation.duration())
            } else {
                0.0
            };
            let pose = sample(animation, rest, time)?;
            // The first blend child replaces the entire lower chain at weight
            // one. Keep all update/clock work, but avoid sampling overwritten
            // move and transition poses in that case.
            if self.idle.weight >= 1.0 {
                return Ok(Some(pose));
            }
            children.push((pose, self.idle.weight));
        }
        if let Some((clip, weight, time)) = self.transition_input.filter(|&(_, w, _)| w > 1e-4) {
            let animation = &animations[clip];
            children.push((
                sample(animation, rest, time.min(animation.duration()))?,
                weight,
            ));
        }
        for &(clip, weight, _) in self.inputs.iter().filter(|&&(_, w, _)| w > 1e-4) {
            let animation = &animations[clip];
            // frame = 30 * duration * progress; the executor samples at frame / rate.
            let frame = 30.0 * animation.duration() * self.progress;
            children.push((
                sample(animation, rest, frame / animation.frame_rate)?,
                weight,
            ));
        }
        // children are in index order (transition 2, then 6..13).
        let mut children = children.into_iter().rev();
        let Some((mut pose, _)) = children.next() else {
            return Ok(None);
        };
        for (child, weight) in children {
            if weight >= 1.0 {
                pose = child;
            } else {
                blend_lerp(&mut pose, &child, weight);
            }
        }
        Ok(Some(pose))
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SwimSnapshot {
    pub idle: Option<usize>,
    pub idle_weight: f32,
    pub idle_elapsed: f32,
    pub progress: f32,
    pub inputs: [Option<(usize, f32)>; 8],
}

/// arkAnimBasicPlayMode_t.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMode {
    Once = 0,
    AndStay = 1,
    Loop = 2,
    StayOnFirstFrame = 3,
    StayOnLastFrame = 4,
}

/// arkAnimBasicInputData (the posted command; idx -1 is a stop).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimBasicCommand {
    pub idx: i32,
    pub weight: f32,
    pub mode: PlayMode,
    pub rate: f32,
    pub start: f32,
    pub play_on_end: bool,
}

impl AnimBasicCommand {
    /// FUN_140540a00.
    pub const STOP: Self = Self {
        idx: -1,
        weight: 0.0,
        mode: PlayMode::Once,
        rate: 1.0,
        start: 0.0,
        play_on_end: false,
    };
}

/// One `m_animBasicList` item (arkAnimBasic): its clip and blend times.
#[derive(Clone, Debug, PartialEq)]
pub struct AnimBasicItem {
    pub alias: String,
    pub clip: usize,
    pub blend_in: f32,
    pub blend_out: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Blend {
    None,
    In,
    Out,
}

/// arkAnimTreeNodeBasicProp: one playing clip.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BasicClip {
    item: usize,
    max_weight: f32,
    weight: f32,
    rate: f32,
    time: f32,
    blend_duration: f32,
    mode: PlayMode,
    blend: Blend,
    playing: bool,
}

/// arkAnimTreeNode_AnimBasic (vtable 0x141c4bce8, update FUN_1406e3de0):
/// up to four clips, newest first, each fading linearly, folded as a
/// blendarray of pause leaves.
#[derive(Debug, Default, PartialEq)]
pub struct AnimBasicNode {
    /// Host: model-resolved immutable metadata shared by template/instances.
    /// Playback below remains per node (1406e4af0/1406e51d0).
    pub items: std::sync::Arc<[AnimBasicItem]>,
    /// `m_stopBlendOutDuration`.
    pub stop_blend_out: f32,
    clips: Vec<BasicClip>,
    deferred: Option<AnimBasicCommand>,
}

impl Clone for AnimBasicNode {
    fn clone(&self) -> Self {
        Self {
            items: std::sync::Arc::clone(&self.items),
            stop_blend_out: self.stop_blend_out,
            clips: self.clips.clone(),
            deferred: self.deferred,
        }
    }
}

/// EPS_END (DAT_14231c520).
const END_MARGIN: f32 = 0.001;

/// Evaluated clip identity/frame/weight, bounded by AnimBasic's four leaves.
/// Kept on the caller's stack across the actual update, never a second clock.
#[derive(Clone, Copy, Debug)]
pub struct BasicSoundWitness {
    pub(super) clip: usize,
    resource: usize,
    pub(super) frame: f32,
    pub(super) weight: f32,
}

///242bb0 selects the latest positive predecessor of this exact animation,
///not ahead of its current frame. A seek/restart has no catch-up interval.
pub(super) fn visit_leaf_event_crossings<const N: usize>(
    previous: &[Option<BasicSoundWitness>; N],
    current: &[Option<BasicSoundWitness>; N],
    reverse: bool,
    mut visit: impl FnMut(usize, usize, i32, i32),
) {
    for order in 0..N {
        let index = if reverse { N - 1 - order } else { order };
        let Some(current) = current[index].filter(|leaf| leaf.weight > 0.) else {
            continue;
        };
        let previous = previous
            .iter()
            .rev()
            .flatten()
            .filter(|old| {
                old.weight > 0. && old.resource == current.resource && old.frame <= current.frame
            })
            .max_by(|a, b| a.frame.total_cmp(&b.frame));
        let Some(previous) = previous else { continue };
        let (old, new) = (previous.frame as i32, current.frame as i32);
        if old != new {
            visit(index, current.clip, old, new);
        }
    }
}

impl LocoNode {
    ///6fd6f0 owns transition child2's previous event frame independently
    ///of242bb0.6fd5b0 initializes that frame to-1.
    pub(super) fn transition_event_interval(
        &mut self,
        animations: &[EdgeAnimation],
    ) -> Option<(usize, i32, i32)> {
        let (clip, weight, time) = self.transition_input?;
        if !(weight > 0.) {
            return None;
        }
        let frame = time.min(animations[clip].duration()) * animations[clip].frame_rate;
        let old = self.manager.transition_event_frame;
        self.manager.transition_event_frame = frame;
        ((old as i32) != (frame as i32)).then_some((clip, old as i32, frame as i32))
    }
    ///6f9a90 reads the Loco node's22 input records, independently of
    ///the parent pose. Transition input2 is not an event source. Current
    ///eligibility uses141acd7c8; previous inputs need only positive weight.
    pub(super) fn sound_witnesses(
        &self,
        animations: &[EdgeAnimation],
    ) -> [Option<BasicSoundWitness>; 22] {
        let mut leaves = [None; 22];
        if let Some(clip) = self.idle.clip {
            let animation = &animations[clip];
            let time = if animation.duration() > 0. {
                self.idle.elapsed.rem_euclid(animation.duration())
            } else {
                0.
            };
            leaves[3] = Some(BasicSoundWitness {
                clip,
                resource: std::ptr::from_ref::<crate::edge_animation::AnimationData>(animation)
                    as usize,
                frame: time * animation.frame_rate,
                weight: self.idle.weight,
            });
        }
        if let Some((clip, weight, time)) = self.transition_input {
            leaves[2] = Some(BasicSoundWitness {
                clip,
                resource: std::ptr::from_ref::<crate::edge_animation::AnimationData>(
                    &animations[clip],
                ) as usize,
                frame: time.min(animations[clip].duration()) * animations[clip].frame_rate,
                weight,
            });
        }
        for (index, &(clip, weight, _)) in self.inputs.iter().enumerate() {
            leaves[6 + index] = Some(BasicSoundWitness {
                clip,
                resource: std::ptr::from_ref::<crate::edge_animation::AnimationData>(
                    &animations[clip],
                ) as usize,
                frame: 30. * animations[clip].duration() * self.progress,
                weight,
            });
        }
        leaves
    }
}

impl AnimBasicNode {
    pub fn sound_witnesses(&self, animations: &[EdgeAnimation]) -> [Option<BasicSoundWitness>; 4] {
        std::array::from_fn(|index| {
            self.clips.get(index).map(|clip| {
                let animation = &animations[self.items[clip.item].clip];
                BasicSoundWitness {
                    clip: self.items[clip.item].clip,
                    resource: std::ptr::from_ref::<crate::edge_animation::AnimationData>(animation)
                        as usize,
                    frame: clip.time * animation.frame_rate.ceil(),
                    weight: clip.weight,
                }
            })
        })
    }

    /// 6ff7a0/242bb0: only an actual positive predecessor of the same
    /// animation, not ahead of this frame, can produce6ee650 callbacks.
    /// A restart/seek/wrap with no eligible witness has no catch-up interval.
    pub fn visit_sound_crossings(
        &self,
        previous: &[Option<BasicSoundWitness>; 4],
        animations: &[EdgeAnimation],
        mut visit: impl FnMut(usize, i32, i32),
    ) {
        let mut current = self.sound_witnesses(animations);
        //6e4a30 visits forward and stops at its first absent/zero input.
        let end = current
            .iter()
            .position(|leaf| leaf.is_none_or(|leaf| leaf.weight <= 0.))
            .unwrap_or(4);
        current[end..].fill(None);
        visit_leaf_event_crossings(previous, &current, false, |index, _, old, new| {
            visit(self.clips[index].item, old, new)
        });
    }

    pub fn from_items(items: Vec<AnimBasicItem>, stop_blend_out: f32) -> Self {
        Self {
            items: items.into(),
            stop_blend_out,
            clips: Vec::new(),
            deferred: None,
        }
    }

    /// The newest clip's item, local time and playback flag without allocating.
    pub fn current_clip(&self) -> Option<(usize, f32, bool)> {
        self.clips
            .first()
            .map(|clip| (clip.item, clip.time, clip.playing))
    }

    /// Whether no playback, blending or deferred command can change the pose.
    pub fn is_settled(&self) -> bool {
        self.deferred.is_none()
            && self
                .clips
                .iter()
                .all(|clip| !clip.playing && clip.blend == Blend::None)
    }
    ///6e4af0 publishes byte+9ac for53e770: any playing OR blending
    ///leaf keeps this actual input live, including an outgoing older clip.
    pub fn input_playing(&self) -> bool {
        self.clips
            .iter()
            .any(|clip| clip.playing || clip.blend != Blend::None)
    }

    /// The playing clips (item, weight, time), newest first.
    pub fn playing(&self) -> Vec<(usize, f32, f32)> {
        self.clips
            .iter()
            .map(|c| (c.item, c.weight, c.time))
            .collect()
    }

    /// The first item playing `alias` (the additives settings index).
    pub fn index_of(&self, alias: &str) -> Option<usize> {
        self.items.iter().position(|item| item.alias == alias)
    }

    /// FUN_1406e4af0: `command` is the IO entry's new command of this update
    /// (the last one posted since the previous update).
    pub fn update(
        &mut self,
        dt: f32,
        command: Option<AnimBasicCommand>,
        animations: &[EdgeAnimation],
    ) {
        let mut run = None;
        if let Some(command) = command {
            if command.play_on_end {
                self.deferred = Some(command);
            } else {
                self.deferred = None;
                run = Some(command);
            }
        }
        if let Some(deferred) = self.deferred {
            let fire = match self.clips.first() {
                None => true,
                Some(c) => {
                    matches!(
                        c.mode,
                        PlayMode::StayOnFirstFrame | PlayMode::StayOnLastFrame
                    ) || dt * c.rate + c.time
                        >= animations[self.items[c.item].clip].duration() - END_MARGIN
                }
            };
            if fire {
                run = Some(deferred);
            }
        }
        if let Some(command) = run {
            self.execute(command, animations);
            self.deferred = None;
        }
        let items = &self.items;
        self.clips
            .retain_mut(|c| advance(c, &items[c.item], dt, animations));
    }

    fn execute(&mut self, command: AnimBasicCommand, animations: &[EdgeAnimation]) {
        let item = (command.idx >= 0 && command.weight > 0.0)
            .then_some(command.idx as usize)
            .filter(|&i| i < self.items.len());
        let fade = item.map_or(self.stop_blend_out, |i| self.items[i].blend_in);
        for c in &mut self.clips {
            if c.blend == Blend::Out {
                c.blend_duration = c.blend_duration.min(fade);
            } else {
                c.blend_duration = fade;
                c.blend = Blend::Out;
            }
        }
        if let Some(i) = item {
            self.clips.truncate(3);
            let length = animations[self.items[i].clip].duration() - END_MARGIN;
            self.clips.insert(
                0,
                BasicClip {
                    item: i,
                    max_weight: command.weight,
                    weight: 0.0,
                    rate: command.rate,
                    time: if command.mode == PlayMode::StayOnLastFrame {
                        length
                    } else {
                        command.start
                    },
                    blend_duration: self.items[i].blend_in,
                    mode: command.mode,
                    blend: Blend::In,
                    playing: !matches!(
                        command.mode,
                        PlayMode::StayOnFirstFrame | PlayMode::StayOnLastFrame
                    ),
                },
            );
        }
    }

    /// The node pose: FUN_1406e51d0 leaves folded by FUN_1406e7cb0 BLEND
    /// entries with the executor pruning (FUN_1406e1cc0); None when nothing
    /// plays.
    pub fn evaluate(
        &self,
        animations: &[EdgeAnimation],
        rest: &[JointRestPose],
    ) -> Result<Option<Pose>, String> {
        let mut leaves = Vec::with_capacity(4);
        for c in &self.clips {
            let animation = &animations[self.items[c.item].clip];
            // frame = time * ceil(rate), sampled at frame / rate.
            let time = c.time * animation.frame_rate.ceil() / animation.frame_rate;
            leaves.push(if c.weight > 1e-4 {
                Some((
                    sample(animation, rest, time)?,
                    c.weight,
                    animation.flags & 1 != 0,
                ))
            } else {
                None
            });
        }
        leaves.resize_with(4, || None);
        // Entry k blends child k over the chain of k+1.. (child 3 alone).
        let mut pose = leaves[3].take().map(|(p, _, _)| p);
        for k in (0..3).rev() {
            pose = match (pose, leaves[k].take()) {
                (None, None) => None,
                // An additive leaf over nothing blends from the identity
                // leaf DAT_14398cca0 (every joint identity at weight 255).
                (None, Some((r, f, true))) if f < 1.0 => {
                    let identity = JointRestPose {
                        rotation: [0.0, 0.0, 0.0, 1.0],
                        translation: [0.0; 3],
                        scale: [1.0; 3],
                    };
                    let mut l = Pose {
                        joints: vec![identity; r.joints.len()],
                        weights: vec![255; r.joints.len()],
                    };
                    blend_lerp(&mut l, &r, f);
                    Some(l)
                }
                (None, Some((r, _, _))) => Some(r),
                (Some(l), None) => Some(l),
                (Some(_), Some((r, f, _))) if f >= 1.0 => Some(r),
                (Some(mut l), Some((r, f, _))) => {
                    blend_lerp(&mut l, &r, f);
                    Some(l)
                }
            };
        }
        Ok(pose)
    }
}

/// FUN_1406e4850; false removes the clip.
fn advance(c: &mut BasicClip, item: &AnimBasicItem, dt: f32, animations: &[EdgeAnimation]) -> bool {
    let length = animations[item.clip].duration() - END_MARGIN;
    let frozen = c.blend == Blend::In && c.weight == 0.0;
    let mut t = if !c.playing || frozen {
        c.time
    } else {
        c.time + dt * c.rate
    };
    if t > length {
        match c.mode {
            PlayMode::Once | PlayMode::AndStay => {
                t = length;
                c.playing = false;
            }
            PlayMode::Loop => t %= length,
            _ => {}
        }
    }
    let (mut duration, mut blend) = (c.blend_duration, c.blend);
    // The automatic end fade of a one-shot clip (FLT_EPSILON).
    if blend != Blend::Out && c.mode == PlayMode::Once && length - item.blend_out < t + 1.1920929e-7
    {
        duration = length - c.time;
        blend = Blend::Out;
    }
    c.time = t;
    if blend == Blend::None {
        return true;
    }
    let remaining = duration - dt;
    if blend == Blend::In {
        if remaining > 0.0 {
            c.weight = c
                .max_weight
                .min(c.weight + (c.max_weight - c.weight) / duration * dt);
        } else {
            c.weight = c.max_weight;
            blend = Blend::None;
        }
        c.blend = blend;
        c.blend_duration = remaining;
        return true;
    }
    if remaining > 0.0 {
        let w = (c.weight - c.weight / duration * dt).max(0.0);
        if w != 0.0 {
            c.weight = w;
            c.blend = blend;
            c.blend_duration = remaining;
            return true;
        }
    }
    false
}
