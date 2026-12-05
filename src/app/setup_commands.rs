//! Host command preparation with identities reserved by the live world's
//! allocator. Only publication touches the world or its component storage.
use std::sync::Mutex;

use bevy::{ecs::system::Command, prelude::*};

type DeferredCommand = Box<dyn FnOnce(&mut World) + Send + 'static>;

pub(super) enum SetupCommands<'w, 's> {
    Direct(Commands<'w, 's>),
    Prepared {
        queue: Mutex<Vec<DeferredCommand>>,
        reservations: crate::rendering::bevy_backend::entity_preparation::Reservations,
    },
    /// Reserve IDs while preparing an asset-only template, but never enqueue
    /// ECS commands for an actor that will not exist. Dropping the reservation
    /// returns every unpublished ID to the owning world's allocator.
    Discarded {
        reservations: crate::rendering::bevy_backend::entity_preparation::Reservations,
    },
}
impl<'w, 's> SetupCommands<'w, 's> {
    pub fn prepared(world: &mut World) -> Self {
        crate::rendering::bevy_backend::entity_preparation::initialize(world);
        Self::reserved(crate::rendering::bevy_backend::entity_preparation::Reservations::new(world))
    }
    pub fn reserved(
        reservations: crate::rendering::bevy_backend::entity_preparation::Reservations,
    ) -> Self {
        Self::Prepared {
            queue: Mutex::new(Vec::new()),
            reservations,
        }
    }
    pub fn discarded(
        reservations: crate::rendering::bevy_backend::entity_preparation::Reservations,
    ) -> Self {
        Self::Discarded { reservations }
    }
    pub fn queue<C: Command<Out = ()>>(&mut self, command: C) {
        match self {
            Self::Direct(commands) => commands.queue(command),
            Self::Prepared { queue, .. } => queue
                .get_mut()
                .unwrap_or_else(|error| error.into_inner())
                .push(Box::new(move |world| {
                    command.apply(world);
                })),
            Self::Discarded { .. } => drop(command),
        }
    }
    pub fn insert_resource<R: Resource>(&mut self, resource: R) {
        self.queue(move |world: &mut World| {
            world.insert_resource(resource);
        });
    }
    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> SetupEntity<'_, 'w, 's> {
        let id = match self {
            Self::Direct(commands) => commands.spawn(bundle).id(),
            Self::Prepared {
                reservations,
                queue,
            } => {
                let (id, receipt) = reservations.reserve();
                queue
                    .get_mut()
                    .unwrap_or_else(|error| error.into_inner())
                    .push(Box::new(move |world: &mut World| {
                        world.spawn_at(id, bundle).expect("reserved scene entity");
                        receipt.published();
                    }));
                id
            }
            Self::Discarded { reservations } => {
                let (id, receipt) = reservations.reserve();
                drop(receipt);
                drop(bundle);
                id
            }
        };
        SetupEntity { commands: self, id }
    }
    pub fn publish(self, world: &mut World) {
        if let Self::Prepared {
            queue,
            reservations,
        } = self
        {
            reservations.validate(world);
            world.flush();
            let queue = queue
                .into_inner()
                .unwrap_or_else(|error| error.into_inner());
            for command in queue {
                command(world);
                world.flush();
            }
        }
    }
}
pub(super) struct SetupEntity<'a, 'w, 's> {
    commands: &'a mut SetupCommands<'w, 's>,
    id: Entity,
}
impl<'a, 'w, 's> SetupEntity<'a, 'w, 's> {
    pub fn id(&self) -> Entity {
        self.id
    }
    pub fn insert<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        let id = self.id;
        match self.commands {
            SetupCommands::Discarded { .. } => drop(bundle),
            _ => self.commands.queue(move |world: &mut World| {
                world.entity_mut(id).insert(bundle);
            }),
        }
        self
    }
    pub fn with_children(
        &mut self,
        spawn: impl FnOnce(&mut SetupChildren<'_, 'w, 's>),
    ) -> &mut Self {
        spawn(&mut SetupChildren {
            commands: self.commands,
            parent: self.id,
        });
        self
    }
}
pub(super) struct SetupChildren<'a, 'w, 's> {
    commands: &'a mut SetupCommands<'w, 's>,
    parent: Entity,
}
impl<'a, 'w, 's> SetupChildren<'a, 'w, 's> {
    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> SetupEntity<'_, 'w, 's> {
        self.commands.spawn((bundle, ChildOf(self.parent)))
    }
}
