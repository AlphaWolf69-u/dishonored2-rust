//! Borrow each canonical publication owner once; callbacks may reach the same
//! live component pools without reconstructing a query world or flag shadow.
macro_rules! scene_publication_events {
    ($scene:ident, $registry:expr, $events:ident) => {
        //Pure impulse/filter/transform callers cannot remove a joint. Actual
        //unpublish/destroy callers MUST provide the real listener-edit owner.
        scene_publication_events!(@dispatch, $scene, $registry, $events,
            |_: &mut crate::gameplay::signal::Signal<usize, usize>, _: usize, _: usize,
                _: crate::gameplay::physics_world::PublicationEvent<'_>,
                _: &mut ComponentRegistry| -> Result<(), String> {
                Err("constraint removal requires actual EntityEvents callback edits".into())
            });
    };
    ($scene:ident, $registry:expr, $events:ident, $entity_events:expr) => {
        let mut constraint_removal = constraint_removal::RemovalHost {
            owner_id: $scene.owner_id, class: $scene.entity_registry.classes[59],
            factory: $scene.entity_registry.factories[59], types: &$scene.entity_registry.types,
            pool: &mut $scene.physics_body_state.constraints, entities: &mut $scene.entity_registry.entities,
            events: $entity_events,
        };
        scene_publication_events!(@dispatch, $scene, $registry, $events,
            |signal: &mut crate::gameplay::signal::Signal<usize, usize>, subscriber: usize, callback: usize,
                event: crate::gameplay::physics_world::PublicationEvent<'_>, registry: &mut ComponentRegistry| {
                constraint_removal.removed(signal, subscriber, callback, event, registry)
            });
    };
    (@dispatch, $scene:ident, $registry:expr, $events:ident, $removed:expr) => {
        let on_constraint_removed = &mut $removed;
        let d4 = &mut $scene.entity_flags_d4;
        let post_task = &$scene.physics_body_state.post_updates;
        let post_frame = $scene.physics_body_state.post_frame;
        let mut entity_activation = |entity: usize,
            component: &mut crate::app::rigid_body::RigidBodyComponent,
            active: bool, flags: u32, registry: &mut ComponentRegistry,
            actors: &mut PhysicsActorLinks| -> Result<(), String> {
            let movement = component.movement_body()?;
            let flags_d4 = d4.get_mut(entity).ok_or("rigid activation entity flags are absent")?;
            component.on_body_activation(active, flags, flags_d4, registry, || {
                let actor = actors.bodies.get(movement).and_then(|body| body.actor)
                    .ok_or("rigid activation reference actor is absent")?;
                actors.request_phase_update(actor, post_frame,
                    crate::gameplay::physics_actor::ActorUpdatePhase::PostPhysics, |actors, actor| {
                        let generation = actors.actors.get_at(actor).ok_or("queued actor is absent")?.owner.generation;
                        post_task.updates.enqueue(crate::gameplay::physics_world::update_queue::ObjectReference::capture(Some((generation, actor))))?;
                        Ok(())
                    })?;
                Ok(())
            })
        };
        let mut observer = startup::WorldActivationObserver { owner: $scene.owner_id,
            rigid: [($scene.entity_registry.classes[8], &mut $scene.physics_body_state.rigid_bodies),
                ($scene.entity_registry.classes[12], &mut $scene.physics_body_state.throwables)],
            body_events: &mut $scene.physics_body_state.body_activation_events, contacts: &mut $scene.water.contacts, registry: &mut *$registry,
            entity_activation: &mut entity_activation };
        let mut $events = ComponentPublicationEvents { components: TriggerComponentStore {
            trigger_class: $scene.entity_registry.classes[0], water_class: $scene.entity_registry.classes[1],
            triggers: &mut $scene.triggers, waters: &mut $scene.water.waters,
            actors: &mut $scene.physics_body_state.actors, deferred: &mut $scene.component_lifecycle.deferred },
            signals: &mut $scene.component_lifecycle.signals,
            dispatch: |signal: &mut crate::gameplay::signal::Signal<usize, usize>,
                subscriber: usize, callback: usize,
                owners: crate::gameplay::body_activation::ActivationOwners<'_>,
                event: crate::gameplay::physics_world::PublicationEvent<'_>,
                components: &mut crate::gameplay::trigger_body::TriggerComponentStore<'_>| -> Result<(), String> {
                if matches!(event, crate::gameplay::physics_world::PublicationEvent::Constraint {
                    change: crate::gameplay::physics_world::ConstraintChange::Removed, ..
                }) {
                    on_constraint_removed(signal, subscriber, callback, event, &mut *observer.registry)
                } else {
                    observer.dispatch(subscriber, callback, owners, event, components)
                }
            } };
    };
}
