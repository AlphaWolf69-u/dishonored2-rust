//! Dynamic body, constraint and motion publication state owned by the scene.
use super::*;

pub(super) struct PhysicsBodyState {
    pub(super) post_updates: crate::gameplay::physics_world::update_queue::ObjectUpdateTask<usize>,
    pub(super) post_frame: i32,
    pub(super) pre_updates: crate::gameplay::physics_world::update_queue::ObjectUpdateTask<usize>,
    pub(super) pre_frame: i32,
    pub(super) rigid_pre_started: bool,
    pub(super) rigid_post_started: bool,
    pub(super) rigid_post_publication_cursor: [usize; 2],
    pub(super) simulation: Option<simulation::PhysicsFrameDriver>,
    pub(super) pre_path: Vec<usize>,
    pub(super) body_commands: crate::gameplay::physics_world::commands::PhysicsCommands,
    pub(super) rigid_post_path: Vec<usize>,
    pub(super) body_activation_events:
        crate::gameplay::physics_world::body_activation_events::BodyActivationEvents,
    pub(super) constraints: ComponentPool<crate::gameplay::constraint::Component>,
    pub(super) constraints_pending_enable: bool,
    pub(super) static_usable_updates_pending: bool,
    pub(super) rigid_bodies: ComponentPool<crate::app::rigid_body::RigidBodyComponent>,
    pub(super) throwables: ComponentPool<crate::app::rigid_body::RigidBodyComponent>,
    pub(super) level_bodies: ComponentPool<level_bodies::PhysicsWorldComponent>,
    pub(super) animated_bodies: ComponentPool<level_bodies::PhysicsWorldComponent>,
    pub(super) animated_collision: HashMap<usize, ComponentHandle>,
    pub(super) animations: ComponentPool<runtime_animation::AnimBaseComponent>,
    pub(super) animation_audio_pending: bool,
    pub(super) free_rigid_movement: Vec<usize>,
    pub(super) rigid_wind_bodies: Vec<(ComponentHandle, u32)>,
    pub(super) rigid_placements: HashMap<usize, usize>,
    pub(super) initial_rigid_frames:
        HashMap<usize, crate::gameplay::reference_frame::ReferenceFrame>,
    pub(super) actors: PhysicsActorLinks,
}
