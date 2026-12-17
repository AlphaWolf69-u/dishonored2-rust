//! Event controls issued to an audio component (PostEvent / StopEvent).
use bevy::ecs::resource::Resource;
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};
pub mod acoustic_world;
pub mod activity;
pub mod admission;
pub mod auxiliary;
pub mod bark_history;
pub mod bus_effects;
pub mod component;
pub mod containers;
pub mod delay;
pub mod ducking;
pub mod environment;
pub mod filters;
pub mod gain;
pub mod listener;
pub mod looping;
pub mod matrix_reverb;
pub mod mix;
pub mod music;
pub mod music_clip;
pub mod objects;
pub mod panning;
pub mod paths;
pub mod playing;
pub mod positions;
pub mod propagation;
pub mod properties;
pub mod resampler;
pub mod room_reverb;
pub mod silence;
pub mod spatial;
pub mod states;
pub mod switches;
pub mod tail;
pub mod volume_control;

/// The material pair and physical inputs submitted to the contact FX manager
/// (14060a480). Sound selection is owned by the installed contact database.
#[derive(Clone, Debug)]
pub struct Contact {
    pub source: String,
    pub target: String,
    ///Actual mapped material ID from the accepted ground witness. Static
    ///navigation snapshots have no runtime ID and retain their actual name.
    pub target_material_id: Option<u16>,
    pub position: bevy_math::Vec3,
    pub normal: bevy_math::Vec3,
    pub direction: bevy_math::Vec3,
    pub speed: f32,
    pub mass: f32,
    ///770990 passes !controller-possession(active), not a guessed movement flag.
    pub stimulus_enabled: bool,
}

/// A block of interleaved 48 kHz mono frames for an authored Wwise PCM-input
/// source. Producers submit blocks through the ECS audio message queue.
#[derive(bevy::ecs::message::Message, Clone, Debug)]
pub struct PcmInputFrame {
    pub stream: u32,
    pub samples: Arc<[f32]>,
}

/// Runtime owner for the installed BSP PCM input endpoint. Gameplay and
/// platform capture code enqueue blocks here. The audio plugin transfers them
/// to the ECS message stream at the audio schedule boundary, so producers do
/// not borrow Bevy world state or race the output worker.
#[derive(Resource)]
pub struct PcmInputProducer {
    stream: u32,
    queue: Mutex<VecDeque<Arc<[f32]>>>,
}

impl Default for PcmInputProducer {
    fn default() -> Self {
        Self::new(0)
    }
}

impl PcmInputProducer {
    pub fn new(stream: u32) -> Self {
        Self {
            stream,
            queue: Mutex::new(VecDeque::new()),
        }
    }

    pub fn stream(&self) -> u32 {
        self.stream
    }

    /// Queue one interleaved block. Empty blocks are ignored because they do
    /// not advance the source clock and only add scheduling work.
    pub fn submit(&self, samples: impl Into<Arc<[f32]>>) {
        let samples = samples.into();
        if samples.is_empty() {
            return;
        }
        self.queue
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push_back(samples);
    }

    pub(crate) fn drain(&self) -> Vec<Arc<[f32]>> {
        self.queue
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .drain(..)
            .collect()
    }
}

impl PcmInputFrame {
    pub fn from_samples(stream: u32, samples: impl Into<Arc<[f32]>>) -> Self {
        Self {
            stream,
            samples: samples.into(),
        }
    }
}

#[cfg(test)]
mod pcm_input_tests {
    use super::PcmInputProducer;
    use std::sync::Arc;

    #[test]
    fn producer_queues_and_drains_real_blocks() {
        let producer = PcmInputProducer::new(7);
        producer.submit(Arc::<[f32]>::from([0.25, -0.5]));
        producer.submit(Arc::<[f32]>::from([]));
        assert_eq!(producer.stream(), 7);
        let blocks = producer.drain();
        assert_eq!(blocks.len(), 1);
        assert_eq!(&*blocks[0], [0.25, -0.5]);
        assert!(producer.drain().is_empty());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Emitter {
    Menu,
    PlayerBody,
    PlayerLeftArm,
    PlayerRightArm,
    PlayerLeftEquipment,
    PlayerRightEquipment,
    /// Host audio object for an actual managed equipment generation. The
    /// authored casting bit is retained for scene cancellation/retirement.
    Equipment {
        entity: crate::gameplay::entity_lifetime::EntityId,
        part: u8,
    },
    /// 708340 owns one sound object per actual animation joint. Equipment
    /// identity includes the full managed generation, never just its slot.
    PlayerJoint {
        entity: Option<crate::gameplay::entity_lifetime::EntityId>,
        part: u8,
        joint: u16,
    },
    Effect(u64),
    Component {
        handle: u64,
        generation: u32,
    },
    ///708340: actual component-generation slot joint+1, retained until708620.
    ComponentJoint {
        handle: u64,
        generation: u32,
        joint: i16,
    },
}

impl Emitter {
    /// Casting bits used by arkPlayerState::AddPlayerCasting (1408542b0).
    pub fn player_part(self) -> u8 {
        match self {
            Self::Menu | Self::Effect(_) | Self::Component { .. } | Self::ComponentJoint { .. } => {
                0
            }
            Self::PlayerBody => 1,
            Self::PlayerLeftArm => 2,
            Self::PlayerRightArm => 4,
            Self::PlayerLeftEquipment => 8,
            Self::PlayerRightEquipment => 16,
            Self::Equipment { part, .. } => part,
            Self::PlayerJoint { part, .. } => part,
        }
    }

    pub fn player_owner(self) -> Self {
        match self {
            Self::ComponentJoint {
                handle, generation, ..
            } => Self::Component { handle, generation },
            Self::PlayerJoint {
                entity: Some(entity),
                part,
                ..
            } => Self::Equipment { entity, part },
            Self::PlayerJoint { part: 1, .. } => Self::PlayerBody,
            Self::PlayerJoint { part: 2, .. } => Self::PlayerLeftArm,
            Self::PlayerJoint { part: 4, .. } => Self::PlayerRightArm,
            Self::PlayerJoint { part: 8, .. } => Self::PlayerLeftEquipment,
            Self::PlayerJoint { part: 16, .. } => Self::PlayerRightEquipment,
            _ => self,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Request {
    Post {
        event: u32,
        emitter: Emitter,
    },
    PostWithParameter {
        event: u32,
        emitter: Emitter,
        parameter: u32,
        value: f32,
    },
    PostAt {
        event: u32,
        emitter: Emitter,
        position: bevy_math::Vec3,
        front: Option<bevy_math::Vec3>,
        parameter: Option<(u32, f32)>,
    },
    Stop {
        event: u32,
        emitter: Emitter,
    },
    /// Host FIFO boundary for1400c7a20 deferred object return.
    Retire {
        emitter: Emitter,
    },
}
