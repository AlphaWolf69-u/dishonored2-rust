//! Installed sound dependencies for world FX, using the ordinary bank registry.
use std::sync::Arc;

use bevy::prelude::*;

use super::{AudioMix, SourceAction, WwiseRegistry};
use crate::rendering::{
    bevy_backend::{world_effects::WorldEffectSources, world_sounds::WorldSounds},
    particles::world_sources::{WorldFxSources, WorldSoundEvent},
};

struct PreparedEvent {
    declaration: Arc<WorldSoundEvent>,
    actions: Arc<Vec<SourceAction>>,
}

#[derive(Resource, Default)]
pub(super) struct EffectAudio {
    source: Option<Arc<WorldFxSources>>,
    events: Vec<Option<PreparedEvent>>,
    free_events: Vec<u32>,
    retiring_events: hashbrown::HashSet<u32>,
    dynamic_decodes: hashbrown::HashSet<u32>,
    reported_playback: bool,
    pending_media: hashbrown::HashMap<
        crate::gameplay::sound::playing::PlayingId,
        Vec<super::graph::StreamHold>,
    >,
    pending_events: hashbrown::HashSet<u32>,
    failed_events: hashbrown::HashMap<u32, String>,
    pub(super) last_error: Option<String>,
}

/// Prepare dependencies, publish actual sound-object frames, then execute
/// accepted commands on the same output engine as ordinary gameplay audio.
pub(super) fn update(
    mut state: ResMut<EffectAudio>,
    sources: Option<Res<WorldEffectSources>>,
    sounds: Option<Res<WorldSounds>>,
    mut registry: ResMut<WwiseRegistry>,
    mix: Res<AudioMix>,
    identities: Res<super::objects::EffectObjects>,
    level: Option<ResMut<super::level::LevelAudio>>,
    mut scene: ResMut<super::spatial::Scene>,
    engine: Res<super::bevy_backend::Engine>,
    mut commands: Commands,
    paused: Option<Res<crate::gameplay::game_clock_runtime::GamePaused>>,
    (loading_screen, exit, observer): (
        Option<Res<super::super::loading_screen::Acquisition>>,
        Option<Res<super::super::loading_screen::ExitState>>,
        Option<Res<super::observation::Observation>>,
    ),
    mut decodes: ResMut<super::SoundDecodeQueue>,
    mut retiring: ResMut<super::RetiringSounds>,
    mut sound_events: MessageWriter<super::SoundEvent>,
) {
    let (Some(sources), Some(sounds), Some(mixer), Some(mut level)) =
        (sources, sounds, &mix.mixer, level)
    else {
        return;
    };
    let mut bridge = sounds.lock();
    bridge.pump_notifications();
    let state = &mut *state;
    if !state.pending_events.is_empty() {
        let needed: hashbrown::HashSet<u32> = sources
            .0
            .effects
            .values()
            .filter_map(|effect| effect.as_ref().ok())
            .flat_map(|effect| &effect.groups)
            .flat_map(|group| &group.sounds)
            .flat_map(|sound| [&sound.start, &sound.stop])
            .flatten()
            .map(|event| event.declaration.id)
            .collect();
        decodes.retain_client(super::DecodeClient::Effects, &needed);
        decodes.poll();
        let completed: Vec<_> = state
            .pending_events
            .iter()
            .filter_map(|&id| {
                if !needed.contains(&id) {
                    return Some((id, None));
                }
                decodes.result(id).map(|result| (id, Some(result)))
            })
            .collect();
        for (id, result) in completed {
            state.pending_events.remove(&id);
            decodes.release(id, super::DecodeClient::Effects);
            match result {
                Some(Ok(actions)) => {
                    registry.publish_dynamic_source(id, actions, super::DecodeClient::Effects);
                    if registry.claim_dynamic_source(id, super::DecodeClient::Effects) {
                        state.dynamic_decodes.insert(id);
                    }
                }
                Some(Err(error)) => {
                    state.failed_events.insert(id, error);
                }
                None => {}
            }
        }
    }
    // Released/cancelled tickets cease owning their completed reads even if
    // there is no replacement event to prepare this frame.
    state
        .pending_media
        .retain(|id, _| bridge.queued.iter().any(|ticket| ticket.id() == *id));
    let result = (|| -> Result<(), String> {
        bridge.identities = Some(identities.clone());
        bridge.acoustics = Some(level.world.clone());
        bridge.energy = mix.physics_scale;
        bridge.listeners = [None; 8];
        bridge.motion = [None; 8];
        if let Some(listener) = scene.listener() {
            let zone = level
                .world
                .lock()
                .unwrap_or_else(|error| error.into_inner())
                .zone_at(listener.position.to_array())?;
            bridge.listeners[0] = Some(crate::gameplay::sound::acoustic_world::AdmissionListener {
                position: listener.position,
                zone,
            });
            bridge.motion[0] = scene.listener_motion();
        }
        if bridge.playing_ids.is_none() {
            bridge.playing_ids = Some(engine.playing_ids());
        }
        bridge.ready = engine.activity().is_some()
            && mix.physics_scale.is_some()
            && scene.listener().is_some();
        if state
            .source
            .as_ref()
            .is_none_or(|old| !Arc::ptr_eq(old, &sources.0))
        {
            // Virtualized handles retain declaration references without an
            // allocated object or playing voice. Never renumber those refs.
            let mut references = bridge.events.clone();
            let mut events = Vec::new();
            let mut waiting = false;
            let mut active_names = hashbrown::HashSet::new();
            let mut active_ids = hashbrown::HashSet::new();
            let mut appended = 0usize;
            for effect in sources
                .0
                .effects
                .values()
                .filter_map(|effect| effect.as_ref().ok())
            {
                for group in &effect.groups {
                    for event in group
                        .sounds
                        .iter()
                        .flat_map(|sound| [&sound.start, &sound.stop])
                        .flatten()
                    {
                        active_names.insert(event.name.clone());
                        active_ids.insert(event.declaration.id);
                        if references.contains_key(&event.name) {
                            continue;
                        }
                        let declaration = &event.declaration;
                        if !registry.sources.contains_key(&declaration.id)
                            && !state.failed_events.contains_key(&declaration.id)
                            && !declaration.game_defined
                        {
                            waiting = true;
                            decodes.request(
                                declaration.id,
                                super::DecodeClient::Effects,
                                &registry,
                            );
                            state.pending_events.insert(declaration.id);
                            continue;
                        }
                        references.insert(
                            event.name.clone(),
                            (|| {
                                let declaration = &event.declaration;
                                if let Some(error) = state.failed_events.get(&declaration.id) {
                                    return Err(error.clone());
                                }
                                let actions = if declaration.game_defined {
                                    Arc::new(Vec::new())
                                } else {
                                    registry
                                        .sources
                                        .get(&declaration.id)
                                        .cloned()
                                        .ok_or("prepared FX sound event is absent")?
                                };
                                if actions.iter().any(|action| match action {
                                    SourceAction::Play { definition, .. } => {
                                        !definition.can_route()
                                    }
                                    SourceAction::Stop { .. } | SourceAction::SetState { .. } => {
                                        false
                                    }
                                }) {
                                    return Err(format!(
                                        "{} requires multichannel FX output conversion",
                                        event.name
                                    ));
                                }
                                let reference = if let Some(index) = state.free_events.pop() {
                                    index
                                } else {
                                    let index = u32::try_from(state.events.len() + appended)
                                        .map_err(|_| "too many FX sound declarations")?;
                                    appended += 1;
                                    index
                                };
                                if !declaration.game_defined
                                    && registry.claim_dynamic_source(
                                        declaration.id,
                                        super::DecodeClient::Effects,
                                    )
                                {
                                    state.dynamic_decodes.insert(declaration.id);
                                }
                                events.push((
                                    reference,
                                    PreparedEvent {
                                        declaration: event.clone(),
                                        actions,
                                    },
                                ));
                                Ok(reference)
                            })(),
                        );
                    }
                }
            }
            references.retain(|name, result| result.is_ok() || active_names.contains(name));
            bridge.events = references;
            for (index, event) in events {
                let index = index as usize;
                if index == state.events.len() {
                    bridge.declarations.push(Some(event.declaration.clone()));
                    state.events.push(Some(event));
                } else {
                    bridge.declarations[index] = Some(event.declaration.clone());
                    state.events[index] = Some(event);
                }
            }
            if !waiting {
                state.failed_events.retain(|id, _| active_ids.contains(id));
                for (index, event) in state.events.iter().enumerate() {
                    let Some(event) = event else { continue };
                    if active_names.contains(&event.declaration.name) {
                        state.retiring_events.remove(&(index as u32));
                    } else {
                        state.retiring_events.insert(index as u32);
                    }
                }
                // Failed routes have no PreparedEvent row to retire below.
                // Release their source lease once the real FX definition leaves.
                let abandoned = state
                    .dynamic_decodes
                    .iter()
                    .copied()
                    .filter(|id| {
                        !active_ids.contains(id)
                            && !state
                                .events
                                .iter()
                                .flatten()
                                .any(|event| event.declaration.declaration.id == *id)
                    })
                    .collect::<Vec<_>>();
                for id in abandoned {
                    state.dynamic_decodes.remove(&id);
                    registry.release_dynamic_source(id, super::DecodeClient::Effects);
                }
                state.source = Some(sources.0.clone());
                state.reported_playback = false;
                info!(
                    declarations = bridge.declarations.len(),
                    unavailable = bridge
                        .events
                        .values()
                        .filter(|event| event.is_err())
                        .count(),
                    "World FX sound dependencies prepared"
                );
            }
        }
        if !state.retiring_events.is_empty() {
            let mut released = Vec::new();
            for &index in &state.retiring_events {
                let Some(event) = state.events.get(index as usize).and_then(Option::as_ref) else {
                    released.push(index);
                    continue;
                };
                // These two owners are the bridge and its prepared action
                // table. FX definitions and active instances hold other Arcs.
                if Arc::strong_count(&event.declaration) > 2
                    || bridge.playing.references_declaration(index)
                    || bridge
                        .notifications
                        .iter()
                        .any(|note| note.event.declaration == index)
                {
                    continue;
                }
                let name = event.declaration.name.clone();
                let id = event.declaration.declaration.id;
                bridge.events.remove(&name);
                bridge.declarations[index as usize] = None;
                state.events[index as usize] = None;
                state.free_events.push(index);
                if !state
                    .events
                    .iter()
                    .flatten()
                    .any(|event| event.declaration.declaration.id == id)
                    && state.dynamic_decodes.remove(&id)
                {
                    registry.release_dynamic_source(id, super::DecodeClient::Effects);
                }
                released.push(index);
            }
            for index in released {
                state.retiring_events.remove(&index);
            }
        }
        let detail = crate::platform::console::shared()
            .read()
            .cvars
            .int("s_environmentalDetailLevel")
            .ok_or("environmental audio detail is absent")?;
        for (&emitter, object) in &mut bridge.objects {
            //22fe30 publishes the FX clock as TimeDilation RTPC even at zero;
            //it does not call the sound-object pause operation. Blink's frozen
            //world clock must not pause the authored travel/stop event actions.
            let frozen = paused.as_ref().is_some_and(|paused| paused.0);
            object.publish_frame(frozen);
            if object.has_events() {
                let settings = crate::gameplay::sound::component::Settings {
                    occlusion_at_emitter: object.source_occlusion,
                    ..Default::default()
                };
                let evaluation = level.evaluate(
                    emitter,
                    object.position,
                    object.front,
                    object.range,
                    true,
                    settings,
                    true,
                    object.range <= 0.0,
                    &scene,
                    detail,
                )?;
                object.audible_mask = if evaluation.inaudible { 0 } else { 1 };
                let propagated = evaluation.propagated.unwrap_or(super::spatial::Propagated {
                    positions: Vec::new(),
                    levels: Default::default(),
                    auxiliary: Vec::new(),
                });
                scene.publish(
                    emitter,
                    super::spatial::Position {
                        position: object.position,
                        front: Some(object.front),
                    },
                    propagated,
                    object.scale,
                    false,
                );
            }
        }
        let mut spawned = Vec::new();
        let mut submitted = 0u32;
        // A ticket whose streamed media is still being read stays queued.
        let mut loading_tickets = Vec::new();
        // Validate before moving the batch: one missing owner must not drop
        // unrelated accepted tickets while returning an error.
        for ticket in &bridge.queued {
            let event = ticket.event();
            if state
                .events
                .get(event.declaration as usize)
                .and_then(Option::as_ref)
                .is_none()
            {
                return Err("accepted FX event declaration is absent".into());
            }
            if !bridge.objects.contains_key(&event.object) {
                return Err("accepted FX event object is absent".into());
            }
        }
        for ticket in std::mem::take(&mut bridge.queued) {
            // Preserve accepted world-FX tickets and their existing leases
            // while the loading movie awaits input. UI uses a separate owner.
            if !exit.as_ref().is_some_and(|exit| exit.requested())
                && loading_screen
                    .as_ref()
                    .is_some_and(|state| super::super::loading_screen::is_loading(state))
            {
                loading_tickets.push(ticket);
                continue;
            }
            let previous_media = state.pending_media.remove(&ticket.id());
            let event = ticket.event();
            let prepared = state
                .events
                .get(event.declaration as usize)
                .and_then(Option::as_ref)
                .ok_or("accepted FX event declaration is absent")?;
            let object = bridge
                .objects
                .get(&event.object)
                .ok_or("accepted FX event object is absent")?;
            let parameter = object.energy;
            let holds = Vec::new();
            drop(previous_media);
            let playing_id = ticket.id().value();
            for action in prepared.actions.iter() {
                match action {
                    SourceAction::SetState {
                        action,
                        target_path,
                    } => {
                        if let Err(error) = engine.post_state_with_ticket(
                            *action,
                            target_path.clone(),
                            prepared.declaration.declaration.id,
                            event.object,
                            Some(ticket.clone()),
                            scene.frozen(event.object),
                        ) {
                            warn!(
                                "FX event {} Set State unavailable: {error}",
                                prepared.declaration.name
                            );
                        }
                    }
                    SourceAction::Stop {
                        action,
                        target_path,
                    } => {
                        if let Err(error) = engine.post_stop_with_ticket(
                            action.clone(),
                            target_path.clone(),
                            prepared.declaration.declaration.id,
                            event.object,
                            Some(ticket.clone()),
                            scene.frozen(event.object),
                        ) {
                            warn!(
                                "FX event {} Stop unavailable: {error}",
                                prepared.declaration.name
                            );
                        }
                    }
                    SourceAction::Play {
                        settings,
                        definition,
                    } => {
                        // The registration already exists. A failed action ends
                        // its ownership; it cannot fabricate another playing ID.
                        match definition.prepare(
                            registry.scheduled_selections.clone(),
                            event.object,
                            mixer,
                            parameter,
                            &scene,
                            None,
                            *settings,
                        ) {
                            Ok((mut source, control)) => {
                                source.retain_event(ticket.clone());
                                let admission = engine.submit(
                                    source,
                                    playing_id,
                                    prepared.declaration.declaration.id,
                                );
                                if let Some(observer) = &observer {
                                    // Observe the real Play submission only. The Ticket
                                    // keeps its native declaration-reference domain;
                                    // this admission records the actual engine event.
                                    observer.record_admission(
                                        None,
                                        playing_id,
                                        prepared.declaration.declaration.id,
                                        event.object,
                                        bridge.playing.object_count(event.object),
                                        admission.as_ref().err(),
                                    );
                                }
                                match admission {
                                    Ok(voice) => {
                                        submitted += 1;
                                        let target = super::AudioTarget {
                                            event: prepared.declaration.declaration.id,
                                            emitter: event.object,
                                            paused: false,
                                            world_paused: false,
                                            clock_frozen: scene.frozen(event.object),
                                            clock_paused: false,
                                        };
                                        let entity = commands
                                            .spawn((
                                                voice,
                                                target.clone(),
                                                control.clone(),
                                                super::StreamedMedia {
                                                    _holds: holds.clone(),
                                                },
                                            ))
                                            .id();
                                        spawned.push((entity, target, control));
                                    }
                                    Err(message) => warn!(
                                        "FX event {} output failed: {message}",
                                        prepared.declaration.name
                                    ),
                                }
                            }
                            Err(message) => warn!(
                                "FX event {} action failed: {message}",
                                prepared.declaration.name
                            ),
                        }
                    }
                }
            }
        }
        bridge.queued.splice(0..0, loading_tickets);
        for emitter in std::mem::take(&mut bridge.released) {
            if bridge
                .queued
                .iter()
                .any(|ticket| ticket.event().object == emitter)
            {
                bridge.released.push(emitter);
                continue;
            }
            if let hashbrown::hash_map::Entry::Vacant(entry) = retiring.0.entry(emitter) {
                entry.insert(super::ObjectRetirement::Queued);
                sound_events.write(super::SoundEvent(crate::gameplay::sound::Request::Retire {
                    emitter,
                }));
            }
        }

        if submitted != 0 && !state.reported_playback {
            info!(
                voices = submitted,
                "World FX sound playback submitted to shared output"
            );
            state.reported_playback = true;
        }
        Ok(())
    })();
    match result {
        Ok(()) => state.last_error = None,
        Err(message) => {
            bridge.ready = false;
            if state.last_error.as_ref() != Some(&message) {
                warn!("World FX audio unavailable: {message}");
            }
            state.last_error = Some(message);
        }
    }
}
