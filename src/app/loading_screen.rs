//! bevy_backend: one device/window for engine bootstrap, map acquisition and play.
//! The early image draw follows 140369120; map acquisition is a distinct
//! phase (140062ce0), and readiness comes from the resource owners' gates.
use std::{
    collections::VecDeque,
    path::PathBuf,
    sync::{mpsc, Arc, Mutex},
};

use bevy::{
    ecs::{
        schedule::{ConditionWithAccess, ScheduleLabel, Schedules as BevySchedules, SystemKey},
        system::IntoSystem,
    },
    prelude::*,
};
use hashbrown::{HashMap, HashSet};

use crate::assets::{archive::Catalog, level::LevelResources};

mod session_exit;
pub(super) use session_exit::{ExitProgress, ExitState};

pub(super) fn observe_exit_progress(world: &World) -> Option<ExitProgress> {
    session_exit::progress(world)
}

/// Host entry for a map command/menu selection. The same application owns
/// both worlds; invalid requests leave the current world running.
pub fn request_level(name: impl Into<String>) {
    super::level_coordinator::enqueue_external(name);
}

#[derive(Default)]
pub(super) struct PreparedLevel {
    resources: Vec<PreparedResource>,
    publications: Vec<Box<dyn FnOnce(&mut World) + Send + Sync>>,
    unpublished_catalog: Option<Arc<Catalog>>,
}
impl PreparedLevel {
    pub(super) fn own_preload(&mut self, catalog: Arc<Catalog>) {
        self.unpublished_catalog = Some(catalog);
    }
    pub(super) fn keep_registered_resources(&mut self) {
        self.unpublished_catalog = None;
    }
    pub fn insert_resource<R: Resource>(&mut self, resource: R) -> &mut Self {
        self.resources.push(PreparedResource {
            kind: std::any::TypeId::of::<R>(),
            value: Box::new(resource),
            publish: |value, world| {
                world.insert_resource(*value.downcast::<R>().unwrap());
            },
        });
        self
    }
    pub(super) fn get_resource<R: Resource>(&self) -> Option<&R> {
        self.resources
            .iter()
            .find_map(|resource| resource.value.downcast_ref::<R>())
    }
    pub(super) fn take_resource<R: Resource>(&mut self) -> Option<R> {
        let index = self
            .resources
            .iter()
            .position(|resource| resource.kind == std::any::TypeId::of::<R>())?;
        Some(
            *self
                .resources
                .swap_remove(index)
                .value
                .downcast::<R>()
                .unwrap(),
        )
    }
    pub(super) fn on_publish(&mut self, publish: impl FnOnce(&mut World) + Send + Sync + 'static) {
        self.publications.push(Box::new(publish));
    }
    pub(super) fn publish(mut self, world: &mut World) {
        for resource in self.resources.drain(..) {
            (resource.publish)(resource.value, world);
        }
        for publish in self.publications.drain(..) {
            publish(world);
        }
        self.keep_registered_resources();
    }
}

impl Drop for PreparedLevel {
    fn drop(&mut self) {
        let Some(catalog) = self.unpublished_catalog.take() else {
            return;
        };
        if let Err(error) = super::physics_scene::preparation::discard(self) {
            eprintln!("Unpublished level cancellation incomplete: {error}");
        }
        self.resources.clear();
        self.publications.clear();
        catalog.discard_unpublished_level();
    }
}

struct PreparedResource {
    kind: std::any::TypeId,
    value: Box<dyn std::any::Any + Send + Sync>,
    publish: fn(Box<dyn std::any::Any + Send + Sync>, &mut World),
}

/// Capture the host systems before registering map-dependent plugins. The
/// host's input, asset uploads, window and renderer keep running while those
/// plugins wait. Add conditions to system nodes, preserving all their existing
/// ordering against Bevy's transform/visibility/asset schedules.
pub(super) struct Schedules {
    systems: HashMap<Box<dyn ScheduleLabel>, HashSet<SystemKey>>,
    startup: Option<Schedule>,
    render: HashMap<Box<dyn ScheduleLabel>, HashSet<SystemKey>>,
}
impl Schedules {
    pub fn capture(app: &mut App) -> Self {
        let mut schedules = app.world_mut().resource_mut::<BevySchedules>();
        let systems = schedules
            .iter()
            .map(|(label, schedule)| {
                (
                    label.dyn_clone(),
                    schedule
                        .graph()
                        .systems
                        .iter()
                        .map(|(key, _, _)| key)
                        .collect(),
                )
            })
            .collect();
        let startup = schedules.remove(Startup);
        let render = app
            .get_sub_app_mut(bevy::render::RenderApp)
            .map(|render| {
                render
                    .world()
                    .resource::<BevySchedules>()
                    .iter()
                    .map(|(label, schedule)| {
                        (
                            label.dyn_clone(),
                            schedule
                                .graph()
                                .systems
                                .iter()
                                .map(|(key, _, _)| key)
                                .collect(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default();
        Self {
            systems,
            startup,
            render,
        }
    }
}

#[derive(Resource)]
pub(super) struct Acquisition {
    pub(super) catalog: Arc<Catalog>,
    base: PathBuf,
    input: Option<(Arc<Catalog>, LevelResources, PathBuf)>,
    result: Option<Mutex<mpsc::Receiver<Result<PreparedLevel, String>>>>,
    map_worker: Option<std::thread::JoinHandle<()>>,
    ///Host worker cancellation is map-scoped; session audio remains available
    ///to accepted outgoing component operations until their actual fence.
    map_cancel: Option<Arc<std::sync::atomic::AtomicBool>>,
    frames: u32,
    startup: Option<Schedule>,
    published: bool,
    movie: Option<Mutex<mpsc::Receiver<Result<super::loading_movie::Frame, String>>>>,
    movie_visible: bool,
    map: String,
    tick: f64,
    pub(super) finished: bool,
    initial_load: bool,
    render_finished: bool,
    continued: bool,
    debug_continued: bool,
    completion_visible: bool,
    gpu: GpuReadiness,
    pending: Vec<&'static str>,
    lifetime: super::level_lifetime::LevelLifetime,
    next: Option<LevelResources>,
    debug_sequence: VecDeque<String>,
    debug_sequence_active: bool,
    played_seconds: f64,
    last_loading_update: std::time::Instant,
    max_loading_gap: std::time::Duration,
    movie_max_gap: std::time::Duration,
    upload_budget: Option<usize>,
}
#[derive(Component)]
struct LoadingCamera;
#[derive(Component)]
struct LoadingBackground;

pub(super) fn install(
    app: &mut App,
    baseline: Schedules,
    catalog: Arc<Catalog>,
    level: LevelResources,
    base: PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut schedules = app.world_mut().resource_mut::<BevySchedules>();
    let startup = schedules.remove(Startup);
    for (label, schedule) in schedules.iter_mut() {
        // Main and FixedMain orchestrate nested schedules; conditions belong on
        // the actual plugin systems, not on either orchestrator.
        let keys: Vec<_> = schedule
            .graph()
            .systems
            .iter()
            .map(|(key, _, _)| key)
            .filter(|key| {
                !baseline
                    .systems
                    .get(label)
                    .is_some_and(|old| old.contains(key))
            })
            .collect();
        for key in keys {
            schedule
                .graph_mut()
                .systems
                .get_conditions_mut(key)
                .expect("system condition storage")
                .push(ConditionWithAccess::new(Box::new(IntoSystem::into_system(
                    scene_published,
                ))));
        }
    }
    if let Some(startup) = baseline.startup {
        schedules.insert(startup);
    }
    if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
        render.init_resource::<ScenePublished>();
        let mut schedules = render.world_mut().resource_mut::<BevySchedules>();
        for target in [
            bevy::core_pipeline::Core3d.intern(),
            bevy::render::Render.intern(),
        ] {
            let Some(schedule) = schedules.get_mut(target) else {
                continue;
            };
            let keys: Vec<_> = schedule
                .graph()
                .systems
                .iter()
                .map(|(key, _, _)| key)
                .filter(|key| {
                    !baseline
                        .render
                        .get(&*target)
                        .is_some_and(|old| old.contains(key))
                })
                .collect();
            for key in keys {
                schedule
                    .graph_mut()
                    .systems
                    .get_conditions_mut(key)
                    .expect("system condition storage")
                    .push(ConditionWithAccess::new(Box::new(IntoSystem::into_system(
                        scene_published,
                    ))));
            }
        }
    }
    app.init_resource::<ScenePublished>().add_plugins(
        bevy::render::extract_resource::ExtractResourcePlugin::<ScenePublished>::default(),
    );
    super::scene_preparation::SceneGpuInputs::install(app);
    install_scene_image_requests(app);
    crate::loading::gate(GPU_GATE);
    crate::loading::gate("initial view texture residency");
    crate::loading::gate("initial forward and shadow submissions");
    crate::loading::gate("initial player resources");
    crate::loading::gate("initial runtime resources");
    crate::loading::gate("initial world movies");
    let gpu = GpuReadiness::default();
    if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
        render.insert_resource(gpu.clone()).add_systems(
            bevy::render::Render,
            gpu_ready.in_set(bevy::render::RenderSystems::Cleanup),
        );
    }
    let map = level.entities.trim_end_matches(".entities").to_owned() + ".map";
    app.insert_resource(crate::gameplay::game_clock_runtime::GamePaused(true));
    app.init_resource::<super::resident_images::ResidentImages>();
    let resident = app
        .world()
        .resource::<super::resident_images::ResidentImages>()
        .clone();
    resident.prepare_intrinsics(
        &catalog,
        &mut *app.world_mut().resource_mut::<Assets<Image>>(),
    )?;
    app.insert_resource(super::resident_images::UiImages::new(resident));
    app.insert_resource(super::texture_streaming::SharedImages::new(&catalog)?);
    let upload_budget = app
        .world()
        .resource::<bevy::render::render_asset::RenderAssetBytesPerFrame>()
        .max_bytes;
    limit_loading_uploads(app.world_mut());
    app.insert_resource(Acquisition {
        catalog: catalog.clone(),
        base: base.clone(),
        input: Some((catalog, level, base)),
        result: None,
        map_worker: None,
        map_cancel: None,
        frames: 0,
        startup,
        published: false,
        movie: None,
        movie_visible: false,
        map,
        tick: 0.0,
        finished: false,
        initial_load: true,
        render_finished: false,
        continued: false,
        debug_continued: false,
        completion_visible: false,
        gpu,
        pending: Vec::new(),
        lifetime: Default::default(),
        next: None,
        debug_sequence: std::env::var("DH2_DEBUG_LEVEL_SEQUENCE")
            .unwrap_or_default()
            .split(';')
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect(),
        debug_sequence_active: crate::env_present!("DH2_DEBUG_LEVEL_SEQUENCE"),
        played_seconds: 0.0,
        last_loading_update: std::time::Instant::now(),
        max_loading_gap: std::time::Duration::ZERO,
        movie_max_gap: std::time::Duration::ZERO,
        upload_budget,
    })
    .add_systems(
        Startup,
        (show_bootstrap, super::performance::bootstrap_overlay),
    )
    .add_systems(First, acquire)
    .add_systems(
        First,
        super::resident_images::service_ui_images.after(acquire),
    )
    .add_systems(Update, loading_input.run_if(session_exit::running))
    .add_systems(
        PostUpdate,
        super::resident_images::publish_ui_images.before(bevy::asset::AssetEventSystems),
    )
    .add_systems(
        Last,
        (initial_render_ready, world_movies_ready, finish_loading)
            .chain()
            .run_if(session_exit::running),
    )
    .add_systems(
        PostUpdate,
        (
            super::texture_streaming::particle_images::publish,
            super::texture_streaming::environment_images::publish_ocean,
        )
            .before(bevy::asset::AssetEventSystems),
    )
    .add_systems(PostUpdate, super::loading_fade::advance_fade);
    session_exit::install(app);
    Ok(())
}

fn show_bootstrap(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    state: Res<Acquisition>,
    cache: Res<super::resident_images::UiImages>,
) {
    commands.spawn((
        Camera3d::default(),
        bevy::core_pipeline::tonemapping::Tonemapping::None,
        Msaa::Off,
        bevy::camera::visibility::RenderLayers::none(),
        LoadingCamera,
    ));
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        BackgroundColor(Color::BLACK),
        GlobalZIndex(i32::MAX - 1),
        super::loading_fade::FadeLayer,
    ));
    let Some((catalog, _, _)) = state.input.as_ref() else {
        error!("loading screen started without catalog input");
        return;
    };
    let Ok(image) = cache.registry.load(
        catalog,
        "models/guis/loading_screens/loading_mainmenu_is.png",
        &mut images,
    ) else {
        error!("startup loading background is unavailable");
        return;
    };
    commands.spawn((
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        ImageNode::new(image),
        GlobalZIndex(i32::MAX),
        LoadingBackground,
    ));
    super::load_timing::mark("startup loading display");
}

/// The worker can continue its initial image reader after publishing setup.
/// Retain its actual thread handle until that reader has returned; observing
/// a result alone does not establish that source owners have retired.
fn retire_map_worker(state: &mut Acquisition) -> Result<bool, String> {
    if state
        .map_worker
        .as_ref()
        .is_some_and(|worker| !worker.is_finished())
    {
        return Ok(false);
    }
    if let Some(worker) = state.map_worker.take() {
        worker.join().map_err(|error| {
            let detail = error
                .downcast_ref::<&str>()
                .copied()
                .or_else(|| error.downcast_ref::<String>().map(String::as_str))
                .unwrap_or("non-string panic payload");
            format!("map acquisition worker failed during retirement: {detail}")
        })?;
    }
    state.map_cancel = None;
    Ok(true)
}

fn cancel_map_worker(state: &mut Acquisition) {
    if let Some(cancel) = &state.map_cancel {
        cancel.store(true, std::sync::atomic::Ordering::Release);
    }
}

fn acquire(world: &mut World) {
    if session_exit::pending(world) {
        return;
    }
    let current = world.resource::<Acquisition>();
    if current.finished && !current.debug_sequence_active {
        let mut coordinator = world.resource_mut::<super::level_coordinator::LevelCoordinator>();
        coordinator.absorb_external();
        if coordinator.pending.is_empty() {
            return;
        }
    }
    let Some(mut state) = world.remove_resource::<Acquisition>() else {
        return;
    };
    if state.finished {
        if state.debug_sequence_active {
            state.played_seconds += world.resource::<Time<Real>>().delta_secs_f64();
        }
        if state.debug_sequence_active && state.played_seconds >= 3.0 {
            if let Some(next) = state.debug_sequence.pop_front() {
                request_level(next);
            } else {
                state.debug_sequence_active = false;
                super::load_timing::mark("level sequence complete");
                world.write_message(AppExit::Success);
            }
            state.played_seconds = 0.0;
        }
        let request = world
            .resource_mut::<super::level_coordinator::LevelCoordinator>()
            .pending
            .pop_front();
        if let Some(request) = request {
            match LevelResources::resolve(&state.catalog, &request) {
                Ok(level) => {
                    let reuse = world
                        .resource_mut::<super::level_coordinator::LevelCoordinator>()
                        .begin_level(&request);
                    if reuse {
                        eprintln!("LEVEL_RESOURCE_REUSE map={request}");
                    }
                    state.upload_budget = world
                        .resource::<bevy::render::render_asset::RenderAssetBytesPerFrame>()
                        .max_bytes;
                    limit_loading_uploads(world);
                    state.last_loading_update = std::time::Instant::now();
                    state.max_loading_gap = std::time::Duration::ZERO;
                    state.movie_max_gap = std::time::Duration::ZERO;
                    state.finished = false;
                    for mut colour in world.query_filtered::<&mut BackgroundColor, With<super::loading_fade::FadeLayer>>().iter_mut(world) { colour.0 = Color::BLACK; }
                    state.next = Some(level);
                    world
                        .resource_mut::<super::level_coordinator::LevelCoordinator>()
                        .begin_preparation();
                    let mut overlays = world
                        .query_filtered::<&mut Visibility, With<super::state::GameplayOverlay>>();
                    for mut visibility in overlays.iter_mut(world) {
                        *visibility = Visibility::Hidden;
                    }
                    //Retain the real preparation view until accepted component
                    //operations finish; the loading presentation hides it.
                    world
                        .resource_mut::<crate::gameplay::game_clock_runtime::GamePaused>()
                        .0 = true;
                    cancel_map_worker(&mut state);
                    world.resource_scope(|world, mut coordinator: Mut<super::level_coordinator::LevelCoordinator>| {
                        coordinator.close_map_preparation(world);
                    });
                    world
                        .non_send_mut::<super::pause_menu::PauseMenu>()
                        .begin_level();
                    super::load_timing::mark("map transition requested");
                }
                Err(error) => error!("Map request {request}: {error}"),
            }
        }
        if state.finished {
            world.insert_resource(state);
            return;
        }
    }
    let now = std::time::Instant::now();
    let gap = now - state.last_loading_update;
    if gap > state.max_loading_gap {
        state.max_loading_gap = gap;
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!(
                "LOAD window gap: {:.3} ms frame={} movie={} worker={} published={} gpu_phase={}",
                gap.as_secs_f64() * 1000.,
                state.frames,
                state.movie_visible,
                state.result.is_some(),
                state.published,
                state.gpu.0.load(std::sync::atomic::Ordering::Acquire)
            );
            if let Some(profile) =
                world.get_resource::<crate::platform::frame_profile::CpuFrameProfile>()
            {
                let mut phases: Vec<_> = profile.latest_ns().into_iter().enumerate().collect();
                phases.sort_unstable_by_key(|(_, ns)| std::cmp::Reverse(*ns));
                eprintln!(
                    "LOAD window gap phases: {:?}",
                    phases
                        .into_iter()
                        .take(8)
                        .map(|(i, ns)| (
                            crate::platform::frame_profile::LABELS[i],
                            ns as f64 / 1_000_000.0
                        ))
                        .collect::<Vec<_>>()
                );
            }
        }
    }
    if state.movie_visible {
        state.movie_max_gap = state.movie_max_gap.max(gap);
    }
    state.last_loading_update = now;
    if state.next.is_some() {
        match retire_map_worker(&mut state) {
            Ok(true) => {}
            Ok(false) => {
                world.insert_resource(state);
                return;
            }
            Err(error) => {
                error!("Outgoing map worker retirement failed: {error}");
                crate::platform::client_diagnostics::record(&error);
                world.write_message(AppExit::error());
                world.insert_resource(state);
                return;
            }
        }
        if !matches!(
            state.gpu.0.load(std::sync::atomic::Ordering::Acquire),
            3 | 4
        ) {
            match state.lifetime.finish_producers(world) {
                Ok(true) => {}
                Ok(false) => {
                    world.insert_resource(state);
                    return;
                }
                Err(error) => {
                    error!("Outgoing component operations failed: {error}");
                    crate::platform::client_diagnostics::record(&error);
                    world.write_message(AppExit::error());
                    world.insert_resource(state);
                    return;
                }
            }
            //Withdraw old views before releasing their actual render bindings.
            world.resource_mut::<ScenePublished>().0 = false;
            for mut camera in world
                .query_filtered::<&mut Camera, (With<Camera3d>, Without<LoadingCamera>)>()
                .iter_mut(world)
            {
                camera.is_active = false;
            }
            world.remove_resource::<crate::screen_shadow_pass::ScreenShadowFrame>();
            world.spawn((
                Camera3d::default(),
                bevy::core_pipeline::tonemapping::Tonemapping::None,
                Msaa::Off,
                bevy::camera::visibility::RenderLayers::none(),
                LoadingCamera,
            ));
            state.gpu.0.store(3, std::sync::atomic::Ordering::Release);
        }
        if state.gpu.0.load(std::sync::atomic::Ordering::Acquire) != 4 {
            world.insert_resource(state);
            return;
        }
        {
            let _span = super::load_timing::Span::new("outgoing world release");
            match state.lifetime.clear(world) {
                Ok(true) => {}
                Ok(false) => {
                    world.insert_resource(state);
                    return;
                }
                Err(error) => {
                    error!("Outgoing level release failed: {error}");
                    crate::platform::client_diagnostics::record(&format!(
                        "Outgoing level release failed: {error}"
                    ));
                    world.write_message(AppExit::error());
                    world.insert_resource(state);
                    return;
                }
            }
        }
        let Some(level) = state.next.take() else {
            world.insert_resource(state);
            return;
        };
        state.map = level.entities.trim_end_matches(".entities").to_owned() + ".map";
        crate::gameplay::map_info::set_current_map(&state.map);
        crate::loading::restart_level();
        state.input = Some((state.catalog.clone(), level, state.base.clone()));
        state.published = false;
        state.frames = 0;
        state.movie = None;
        state.movie_visible = false;
        state.continued = false;
        state.debug_continued = false;
        state.completion_visible = false;
        state.render_finished = false;
        state.tick = 0.0;
        state.pending.clear();
        state.gpu.0.store(0, std::sync::atomic::Ordering::Release);
        world
            .resource_mut::<crate::rendering::bevy_backend::flash_ui::FlashUiFrame>()
            .0 = None;
        world.spawn((
            Camera3d::default(),
            bevy::core_pipeline::tonemapping::Tonemapping::None,
            Msaa::Off,
            bevy::camera::visibility::RenderLayers::none(),
            LoadingCamera,
        ));
        super::load_timing::mark("outgoing world released");
    }
    if state.published {
        // A failed player resource never completes its gate: report it
        // instead of waiting on it forever.
        let player_error = world
            .get_resource::<super::player_actions::PlayerActions>()
            .and_then(|actions| actions.startup_error().map(str::to_owned));
        if let Some(error) = player_error
            .or_else(|| super::runtime_materials::equipment_admission::startup_error(world))
            .or_else(|| super::power_wheel::startup_error(world))
            .or_else(|| super::projected_decals::pipelines_error(world))
            .or_else(|| super::environment_effects::startup_error(world))
            .or_else(|| super::animation_effects::startup_error(world))
            .or_else(|| super::ai_world::creation::startup_error(world).map(str::to_owned))
            .or_else(|| super::fx_lights::error(world).map(str::to_owned))
            .or_else(|| super::carrying_resources::startup_error(world))
        {
            fail_initial_images(world, &error);
            world.insert_resource(state);
            return;
        }
        if let Some(error) = super::runtime_entities::startup_error(world) {
            fail_initial_images(world, &error);
            world.insert_resource(state);
            return;
        }
        let grenade_pending = match super::physics_scene::grenades::startup_pending(world) {
            Ok(pending) => pending,
            Err(error) => {
                fail_initial_images(world, &error);
                world.insert_resource(state);
                return;
            }
        };
        let has_player = world
            .get_resource::<super::player::PlayerState>()
            .is_some_and(|state| state.player.is_some());
        let usable_pending = world
            .get_resource::<super::usable_animation::UsableAnimations>()
            .zip(world.get_resource::<super::interactions::Interactions>())
            .is_some_and(|(animations, interactions)| animations.startup_pending(interactions));
        let player_pending = has_player
            && (!super::audio::player_breath_ready(world)
                || !super::audio::player_animations_ready(world)
                || world
                    .get_resource::<super::player_actions::PlayerActions>()
                    .is_some_and(|actions| actions.startup_pending())
                || super::runtime_materials::equipment_admission::startup_pending(world));
        if !player_pending
            && !usable_pending
            && !super::physics_scene::runtime_animation::audio_pending(world)
            && !super::weapon_firing::startup_pending(world)
            && !super::runtime_entities::startup_pending(world)
            && !super::ai_world::creation::startup_pending(world)
            && !super::fx_gameplay::startup_pending(world)
            && !super::animation_effects::startup_pending(world)
            && !super::power_wheel::startup_pending(world)
            && !super::projected_decals::pipelines_pending(world)
            && !super::environment_effects::startup_pending(world)
            && !super::grenade_cooking::startup_pending(world)
            && !super::water_impacts::startup_pending(world)
            && !grenade_pending
            && !super::carrying_resources::startup_pending(world)
        {
            crate::loading::complete("initial runtime resources");
        }
        if let Some(error) = super::weapon_firing::startup_error(world).map(str::to_owned) {
            fail_initial_images(world, &error);
            world.insert_resource(state);
            return;
        }
        if let Some(error) = super::grenade_cooking::startup_error(world).map(str::to_owned) {
            fail_initial_images(world, &error);
            world.insert_resource(state);
            return;
        }
        if !player_pending {
            crate::loading::complete("initial player resources");
        } else if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!(
                "LOAD player startup pending: actions[{}] equipment={} admission[{}]",
                world
                    .get_resource::<super::player_actions::PlayerActions>()
                    .map_or(String::new(), |a| a.debug_startup_pending()),
                super::runtime_materials::equipment_admission::startup_pending(world),
                super::runtime_materials::equipment_admission::debug_startup_pending(world)
            );
        }
        match advance_initial_images(world, &state.catalog, &state.gpu) {
            Ok(true) => {
                let cameras: Vec<_> = world
                    .query_filtered::<Entity, With<LoadingCamera>>()
                    .iter(world)
                    .collect();
                for camera in cameras {
                    world.despawn(camera);
                }
                for mut camera in world
                    .query_filtered::<&mut Camera, With<Camera3d>>()
                    .iter_mut(world)
                {
                    camera.is_active = true;
                }
                world.resource_mut::<ScenePublished>().0 = true;
                state.gpu.0.store(1, std::sync::atomic::Ordering::Release);
                super::load_timing::mark("scene base images ready");
            }
            Ok(false) => {}
            Err(error) => {
                fail_initial_images(world, &error);
                world.insert_resource(state);
                return;
            }
        }
    }
    state.frames += 1;
    if state.movie.is_none() && !state.published {
        let screen = (1920, 1080);
        state.movie = Some(Mutex::new(
            world
                .non_send::<super::pause_menu::PauseMenu>()
                .start_loading(screen, state.map.clone()),
        ));
    }
    if state.published {
        let pending = crate::loading::pending();
        if pending != state.pending {
            if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
                eprintln!("LOAD waiting: {pending:?}");
            }
            state.pending = pending;
        }
    }
    state.tick += world.resource::<Time<Real>>().delta_secs_f64();
    if state.movie.is_some() && state.tick >= 1.0 / 30.0 {
        let shader_compiling = world
            .get_resource::<bevy::render::render_resource::PipelineCache>()
            .is_some_and(|pipelines| pipelines.waiting_pipelines().count() != 0);
        world
            .non_send::<super::pause_menu::PauseMenu>()
            .tick_loading(
                state.tick,
                crate::loading::progress(),
                state.published && crate::loading::ready(),
                shader_compiling,
            );
        state.tick = 0.0;
    }
    let frame = state
        .movie
        .as_ref()
        .and_then(|frames| frames.lock().unwrap().try_iter().last());
    if let Some(frame) = frame {
        match frame {
            Ok(frame) => {
                state.continued |= frame.continued;
                state.completion_visible |= frame.ready;
                world
                    .resource_mut::<crate::rendering::bevy_backend::flash_ui::FlashUiFrame>()
                    .0 = Some(frame.frame);
                if !state.movie_visible {
                    let backgrounds: Vec<_> = world
                        .query_filtered::<Entity, With<LoadingBackground>>()
                        .iter(world)
                        .collect();
                    for entity in backgrounds {
                        world.despawn(entity);
                    }
                    state.movie_visible = true;
                    super::load_timing::mark("level loading movie");
                }
            }
            Err(error) => {
                error!("Loading presentation failed: {error}");
                crate::platform::client_diagnostics::record(&format!(
                    "Loading presentation failed: {error}"
                ));
                world.write_message(AppExit::error());
            }
        }
    }
    // Give the bootstrap a complete extraction/presentation before work starts.
    if state.frames >= 2 {
        if let Some((catalog, level, base)) = state.input.take() {
            let audio_work = match super::audio::acquire_audio_work() {
                Ok(work) => work,
                Err(error) => {
                    error!("Map audio preparation is unavailable: {error}");
                    world.insert_resource(state);
                    world.write_message(AppExit::error());
                    return;
                }
            };
            let preparation = super::scene_preparation::ScenePreparation::new(world);
            let base_image_batch_bytes = initial_image_batch_bytes(world);
            let benchmark_loadout = crate::env_present!("DH2_BENCHMARK_WALK");
            let needs_initial_inventory = !world
                .resource::<super::interaction_focus::DiscoveredDocuments>()
                .is_initialized()
                || benchmark_loadout;
            if benchmark_loadout {
                eprintln!("BENCHMARK initial inventory gate needs={needs_initial_inventory} initialized={}", world.resource::<super::interaction_focus::DiscoveredDocuments>().is_initialized());
            }
            let initial_load = state.initial_load;
            let (send, receive) = mpsc::channel();
            state.result = Some(Mutex::new(receive));
            let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));
            state.map_cancel = Some(cancel.clone());
            let worker = std::thread::Builder::new()
                .name("map acquisition".into())
                .stack_size(32 << 20)
                .spawn(move || {
                    let _audio_work = audio_work;
                    let cancelled = || {
                        cancel.load(std::sync::atomic::Ordering::Acquire)
                            || _audio_work.is_closing()
                    };
                    if cancelled() {
                        return;
                    }
                    let result = super::level_prepare::prepare_level(
                        base,
                        catalog,
                        level,
                        needs_initial_inventory,
                        benchmark_loadout,
                        initial_load,
                        |_| cancelled(),
                    )
                    .map_err(|e| e.to_string())
                    .and_then(|mut prepared| {
                        if cancelled() {
                            return Err("map acquisition is closing".into());
                        }
                        let reader = preparation.prepare(
                            &mut prepared,
                            base_image_batch_bytes,
                            cancelled,
                        )?;
                        Ok((prepared, reader))
                    });
                    match result {
                        Ok((prepared, reader)) => {
                            if send.send(Ok(prepared)).is_ok() {
                                if let Some(reader) = reader {
                                    reader.read(cancelled);
                                }
                            }
                        }
                        Err(error) => {
                            let _ = send.send(Err(error));
                        }
                    }
                });
            match worker {
                Ok(worker) => state.map_worker = Some(worker),
                Err(error) => {
                    error!("Map acquisition thread creation failed: {error}");
                    crate::platform::client_diagnostics::record(&format!(
                        "Map acquisition thread creation failed: {error}"
                    ));
                    world.write_message(AppExit::error());
                }
            }
        }
    }
    let result =
        state
            .result
            .as_ref()
            .and_then(|receive| match receive.lock().unwrap().try_recv() {
                Ok(result) => Some(result),
                Err(mpsc::TryRecvError::Empty) => None,
                Err(mpsc::TryRecvError::Disconnected) => Some(Err(
                    "map acquisition stopped before publishing a level".into(),
                )),
            });
    if let Some(result) = result {
        state.result = None;
        match result {
            Err(error) => {
                error!("Level load failed: {error}");
                crate::platform::client_diagnostics::record(&format!("Level load failed: {error}"));
                world.write_message(AppExit::error());
            }
            Ok(prepared) => {
                // The setup creates the gameplay camera. Keep the loading
                // overlay until its asynchronous resource gates have completed.
                let cameras: Vec<_> = world
                    .query_filtered::<Entity, With<LoadingCamera>>()
                    .iter(world)
                    .collect();
                for camera in cameras {
                    world.despawn(camera);
                }
                let (mut lifetime, resources) =
                    super::level_lifetime::LevelLifetime::begin(world, state.catalog.clone());
                prepared.publish(world);
                super::entity_removal::initialize(world);
                world.insert_resource(super::carrying::Carrying::default());
                world.insert_resource(super::physics_scene::carrying_host::CarryPhysics::default());
                if let Err(error) = super::audio::open_level(world)
                    .and_then(|_| super::fx_gameplay::initialize(world))
                    .and_then(|_| super::animation_effects::initialize(world))
                    .and_then(|_| super::water_impacts::initialize(world))
                    .and_then(|_| super::world_models::initialize(world))
                    .and_then(|_| super::player_arms::register_initial_model_pipelines(world))
                    .map(|_| {
                        super::flash_surface_movie::initialize(world);
                    })
                    .and_then(|_| super::runtime_entities::initialize(world))
                {
                    lifetime.published(world, &resources);
                    state.lifetime = lifetime;
                    fail_initial_images(
                        world,
                        &format!("Runtime resource initialization failed: {error}"),
                    );
                    world.insert_resource(state);
                    return;
                }
                if let Some(mut startup) = state.startup.take() {
                    let _span = super::load_timing::Span::new("remaining startup");
                    startup.run(world);
                    state.startup = Some(startup);
                }
                if let Err(error) = super::environment_effects::initialize(world) {
                    lifetime.published(world, &resources);
                    state.lifetime = lifetime;
                    fail_initial_images(
                        world,
                        &format!("Environment resource initialization failed: {error}"),
                    );
                    world.insert_resource(state);
                    return;
                }
                lifetime.published(world, &resources);
                state.lifetime = lifetime;
                for mut camera in world
                    .query_filtered::<&mut Camera, With<Camera3d>>()
                    .iter_mut(world)
                {
                    camera.is_active = false;
                }
                // UI-only view while resource uploads finish. It cannot
                // specialize/draw the map with placeholder image bindings.
                world.spawn((
                    Camera3d::default(),
                    Msaa::Off,
                    bevy::core_pipeline::tonemapping::Tonemapping::None,
                    bevy::camera::visibility::RenderLayers::none(),
                    LoadingCamera,
                ));
                if let Err(error) = advance_initial_images(world, &state.catalog, &state.gpu) {
                    fail_initial_images(world, &error);
                }
                state.published = true;
                world
                    .resource_mut::<super::level_coordinator::LevelCoordinator>()
                    .begin_publication();
                if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
                    let windows: Vec<_> = world
                        .query_filtered::<Entity, With<Window>>()
                        .iter(world)
                        .collect();
                    let outputs = world
                        .query_filtered::<Entity, With<super::level_lifetime::SessionEntity>>()
                        .iter(world)
                        .count();
                    eprintln!(
                        "LOAD session: map={} pid={} catalog={:p} device={:p} windows={windows:?} audio_outputs={outputs}",
                        state.map,
                        std::process::id(),
                        Arc::as_ptr(&state.catalog),
                        world.resource::<bevy::render::renderer::RenderDevice>()
                    );
                }
                super::load_timing::mark("level initialized");
            }
        }
    }
    world.insert_resource(state);
}

/// Reuse the production renderer's readiness signals. The benchmark's 30
/// consecutive-frame warmup is deliberately absent: one complete submission
/// is enough, without an arbitrary loading delay.
fn world_movies_ready(world: &mut World) {
    if world
        .get_resource::<Acquisition>()
        .is_some_and(|state| state.finished)
    {
        return;
    }
    if world
        .get_resource::<ScenePublished>()
        .is_some_and(|state| state.0)
        && super::flash_surfaces::ready(world)
    {
        crate::loading::complete("initial world movies");
    }
}

fn initial_render_ready(
    mut state: ResMut<Acquisition>,
    published: Res<ScenePublished>,
    forward: Res<crate::shadow_pass::ShadowCaptureReadiness>,
    directional: Res<crate::shadow_pass::ShadowSceneFrame>,
    sun: Option<Res<super::ParallelShadowOwner>>,
    local: Option<Res<super::local_shadow_updates::LocalShadowOwner>>,
    local_done: Res<crate::shadow_pass::LocalShadowCompletion>,
) {
    if state.finished || state.render_finished || !published.0 {
        return;
    }
    let ready = forward.0.load(std::sync::atomic::Ordering::Acquire) != 0
        && (sun.is_none()
            || matches!(
                directional.state,
                crate::shadow_pass::ShadowSceneState::Ready { .. }
            ))
        && local.as_ref().is_none_or(|owner| {
            local_done.0.lock().is_ok_and(|done| {
                done.as_ref().is_some_and(|(_, atlas, cache, _)| {
                    *atlas == owner.atlas_image.id() && *cache == owner.cache_image.id()
                })
            })
        });
    if ready {
        state.render_finished = true;
        crate::loading::complete("initial forward and shadow submissions");
        super::load_timing::mark("initial forward and shadow submissions ready");
    }
}

/// Host: use the installed streaming budget to bound backend image acquisition
/// while displaying loading UI. Restore the host's normal policy before play.
/// Oversized single assets still progress, per Bevy's soft-limit contract.
pub(super) fn limit_loading_uploads(world: &mut World) {
    let kb = crate::platform::console::shared()
        .read()
        .cvars
        .float("r_textureStreamingPerFrameBudgetKB")
        .unwrap_or(super::texture_streaming::TEXTURE_UPLOAD_BUDGET_KB);
    world
        .resource_mut::<bevy::render::render_asset::RenderAssetBytesPerFrame>()
        .max_bytes = (kb > 0.).then_some((kb * 1024.) as usize);
}

pub(super) fn initial_image_batch_bytes(world: &World) -> Option<usize> {
    Some(
        world
            .resource::<bevy::render::render_asset::RenderAssetBytesPerFrame>()
            .max_bytes
            .filter(|bytes| *bytes != 0)
            .unwrap_or((super::texture_streaming::TEXTURE_UPLOAD_BUDGET_KB * 1024.) as usize),
    )
}

fn finish_loading(
    mut state: ResMut<Acquisition>,
    mut frame: ResMut<crate::rendering::bevy_backend::flash_ui::FlashUiFrame>,
    pause: NonSend<super::pause_menu::PauseMenu>,
    mut paused: ResMut<crate::gameplay::game_clock_runtime::GamePaused>,
    mut overlays: Query<&mut Visibility, With<super::state::GameplayOverlay>>,
    mut cursors: Query<&mut bevy::window::CursorOptions>,
    mut fade: Option<ResMut<super::loading_fade::LoadingFade>>,
    mut uploads: ResMut<bevy::render::render_asset::RenderAssetBytesPerFrame>,
    mut coordinator: ResMut<super::level_coordinator::LevelCoordinator>,
    mut save: ResMut<super::save_coordinator::SaveCoordinator>,
    mut player_state: Option<ResMut<super::player::PlayerState>>,
    mut inventory: Option<ResMut<super::interaction_focus::DiscoveredDocuments>>,
) {
    if save.pending_load.is_some() && save.phase != crate::savegame::coordinator::Phase::Complete {
        if save.decoded_checkpoint.is_some() {
            save.pending_load = None;
            save.phase = crate::savegame::coordinator::Phase::Complete;
        } else if save.player.is_none() || save.inventory.is_none() || save.clock.is_none() {
            save.error = Some("native checkpoint serializer restore is unavailable; refusing authored-default load".into());
            save.phase = crate::savegame::coordinator::Phase::Failed;
            return;
        }
        if let (Some(state), Some(mut player_state)) = (save.player.as_ref(), player_state.take()) {
            if let Some(player) = player_state.player.as_mut() {
                player.restore_save_state(state);
            }
        }
        if let (Some(state), Some(mut inventory)) = (save.inventory.as_ref(), inventory.take()) {
            super::restore_inventory_projection(&mut inventory, state);
        }
        save.pending_load = None;
        save.player = None;
        save.inventory = None;
        save.profile = None;
        save.clock = None;
        save.phase = crate::savegame::coordinator::Phase::Complete;
    }
    if state.published && state.movie.is_some() && state.continued && crate::loading::ready() {
        if let Some(fade) = fade.as_deref_mut() {
            fade.start();
        }
        uploads.max_bytes = state.upload_budget;
        state.initial_load = false;
        state.finished = true;
        coordinator.finish();
        state.played_seconds = 0.0;
        paused.0 = false;
        for mut cursor in &mut cursors {
            cursor.visible = false;
            cursor.grab_mode = bevy::window::CursorGrabMode::Locked;
            if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
                eprintln!(
                    "LOAD cursor handoff: visible={} grab={:?}",
                    cursor.visible, cursor.grab_mode
                );
            }
        }
        for mut overlay in &mut overlays {
            *overlay = Visibility::Inherited;
        }
        crate::loading::play_started();
        pause.end_loading();
        state.movie = None;
        frame.0 = None;
        super::load_timing::mark("loading presentation closed");
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!("LOAD window update maximum gap: {:.3} ms; movie visible {:.3} ms; restored upload budget {:?}", state.max_loading_gap.as_secs_f64()*1000., state.movie_max_gap.as_secs_f64()*1000., uploads.max_bytes);
        }
    }
}

pub(super) fn is_loading(state: &Acquisition) -> bool {
    !state.finished
}
pub(super) fn waiting_for_input(state: Res<Acquisition>) -> bool {
    state.completion_visible && !state.finished
}

const GPU_GATE: &str = "scene upload and pipelines";
const GPU_COMMON_IMAGES: u8 = 5;
const GPU_COMMON_IMAGES_READY: u8 = 6;
const GPU_MAP_IMAGES: u8 = 7;
const GPU_MAP_IMAGES_READY: u8 = 8;
#[derive(Clone, Resource, Default)]
struct GpuReadiness(
    Arc<std::sync::atomic::AtomicU8>,
    Arc<std::sync::atomic::AtomicU64>,
);

#[derive(Clone, Resource, Default, bevy::render::extract_resource::ExtractResource)]
pub(super) struct ScenePublished(bool);

#[derive(Clone, Resource, Default, bevy::render::extract_resource::ExtractResource)]
struct SceneImageRequests {
    generation: u64,
    phase: u8,
    last: bool,
    images: Arc<Vec<bevy::asset::AssetId<Image>>>,
}

pub(super) fn install_scene_image_requests(app: &mut App) {
    app.init_resource::<SceneImageRequests>().add_plugins(
        bevy::render::extract_resource::ExtractResourcePlugin::<SceneImageRequests>::default(),
    );
}

/// The outgoing render publication has been acknowledged. Keep the plugin
/// resource present, but release the completed phase's old world ID list.
pub(super) fn retire_scene_image_requests(world: &mut World) {
    let Some(mut request) = world.get_resource_mut::<SceneImageRequests>() else {
        return;
    };
    if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
        eprintln!("MEMORY loading image IDs retired: phase={} generation={} records={} capacity_bytes={} owners={}",
            request.phase, request.generation, request.images.len(),
            request.images.capacity() * std::mem::size_of::<bevy::asset::AssetId<Image>>(),
            Arc::strong_count(&request.images));
    }
    *request = SceneImageRequests::default();
}

pub(super) fn image_uploads_deferred(world: &World) -> bool {
    world.contains_resource::<SceneImageRequests>()
}

fn fail_initial_images(world: &mut World, error: &str) {
    world.remove_resource::<super::texture_streaming::PreparedBaseImages>();
    error!("Scene image acquisition failed: {error}");
    crate::platform::client_diagnostics::record(&format!(
        "Scene image acquisition failed: {error}"
    ));
    world.write_message(AppExit::error());
}

/// Returns true once the final map batch and the scene's other GPU inputs
/// are ready. The renderer acknowledges one submitted generation at a time.
fn advance_initial_images(
    world: &mut World,
    catalog: &Catalog,
    gpu: &GpuReadiness,
) -> Result<bool, String> {
    use std::sync::atomic::Ordering;
    let common = match gpu.0.load(Ordering::Acquire) {
        0 => true,
        GPU_COMMON_IMAGES_READY => !world.resource::<SceneImageRequests>().last,
        GPU_MAP_IMAGES_READY if world.resource::<SceneImageRequests>().last => return Ok(true),
        GPU_MAP_IMAGES_READY => false,
        _ => return Ok(false),
    };
    let Some((images, last)) =
        super::texture_streaming::publish_initial_images(world, catalog, common)?
    else {
        return Ok(false);
    };
    let phase = if common {
        GPU_COMMON_IMAGES
    } else {
        GPU_MAP_IMAGES
    };
    let generation = gpu.1.fetch_add(1, Ordering::AcqRel) + 1;
    world.insert_resource(SceneImageRequests {
        generation,
        phase,
        last,
        images: Arc::new(images),
    });
    gpu.0.store(phase, Ordering::Release);
    Ok(false)
}

fn acknowledge_initial_image_batch(
    gpu: &GpuReadiness,
    requested: &SceneImageRequests,
    images: &bevy::render::render_asset::RenderAssets<bevy::render::texture::GpuImage>,
    scene_inputs: (
        &super::scene_preparation::SceneGpuInputs,
        &bevy::render::render_asset::RenderAssets<bevy::render::mesh::RenderMesh>,
        &bevy::render::render_asset::RenderAssets<bevy::render::storage::GpuShaderBuffer>,
    ),
) {
    use std::sync::atomic::Ordering;
    let phase = gpu.0.load(Ordering::Acquire);
    if matches!(phase, GPU_COMMON_IMAGES | GPU_MAP_IMAGES)
        && requested.phase == phase
        && requested.generation == gpu.1.load(Ordering::Acquire)
        && requested.images.iter().all(|id| images.get(*id).is_some())
        && (phase != GPU_MAP_IMAGES
            || !requested.last
            || (scene_inputs
                .0
                .images
                .iter()
                .all(|id| images.get(*id).is_some())
                && scene_inputs
                    .0
                    .meshes
                    .iter()
                    .all(|id| scene_inputs.1.get(*id).is_some())
                && scene_inputs
                    .0
                    .buffers
                    .iter()
                    .all(|id| scene_inputs.2.get(*id).is_some())))
    {
        gpu.0.store(phase + 1, Ordering::Release);
    }
}

fn gpu_ready(
    time: Res<Time>,
    published: Res<ScenePublished>,
    state: Res<GpuReadiness>,
    pipelines: Res<bevy::render::render_resource::PipelineCache>,
    mailbox: Res<super::PreparedImageMailbox>,
    mut last: Local<Option<((usize, usize), f32)>>,
    mut commands: Commands,
    requested: Res<SceneImageRequests>,
    images: Res<bevy::render::render_asset::RenderAssets<bevy::render::texture::GpuImage>>,
    scene_inputs: (
        Res<super::scene_preparation::SceneGpuInputs>,
        Res<bevy::render::render_asset::RenderAssets<bevy::render::mesh::RenderMesh>>,
        Res<bevy::render::render_asset::RenderAssets<bevy::render::storage::GpuShaderBuffer>>,
    ),
) {
    use std::sync::atomic::Ordering;
    let phase = state.0.load(Ordering::Acquire);
    if !published.0 && matches!(phase, GPU_COMMON_IMAGES | GPU_MAP_IMAGES) {
        acknowledge_initial_image_batch(
            &state,
            &requested,
            &images,
            (&scene_inputs.0, &scene_inputs.1, &scene_inputs.2),
        );
        return;
    }
    if !published.0 && state.0.load(Ordering::Acquire) == 3 {
        // This render schedule has passed the outgoing frame. The main
        // world can now release map handles without racing its producers.
        let state = state.clone();
        commands.queue(move |world: &mut World| {
            crate::rendering::bevy_backend::release_level(world);
            state.0.store(4, Ordering::Release);
        });
        return;
    }
    if !published.0 || state.0.load(Ordering::Acquire) != 1 {
        return;
    }
    let counts = (
        pipelines.waiting_pipelines().count(),
        mailbox.0.lock().unwrap().pending.len(),
    );
    let changed = last
        .as_ref()
        .is_none_or(|(previous, _)| *previous != counts);
    if changed {
        if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
            eprintln!(
                "LOAD GPU waiting: {} pipelines, {} image uploads",
                counts.0, counts.1
            );
        }
        *last = Some((counts, 0.0));
    }
    if counts != (0, 0) {
        return;
    }
    let Some((_, stable)) = last.as_mut() else {
        return;
    };
    *stable += time.delta_secs();
    // The first zero-waiting-pipeline observation is not the end of shader
    // preparation. Immediate owners such as water, shadows, particles and
    // material passes can only publish their final mesh/layout variants after
    // the loading scene has advanced one or more render frames. Keep the
    // loading screen active until the complete GPU inventory has been quiet
    // for a fixed settling window. This lets those owners compile into the
    // shipped cache while the player is still behind the loading barrier.
    const SHADER_SETTLE_SECONDS: f32 = 10.0;
    if *stable < SHADER_SETTLE_SECONDS {
        return;
    }
    if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
        eprintln!("LOAD pipeline inventory: {}", pipelines.pipelines().count());
    }
    state.0.store(2, Ordering::Release);
    // The loading gate is complete. The backend refuses any later cache miss
    // instead of invoking DXC or FXC during gameplay.
    // SAFETY: the phase is published after all required pipelines report ready.
    unsafe {
        std::env::set_var("DH2_SHADER_LOADING_COMPLETE", "1");
    }
    crate::loading::complete(GPU_GATE);
}

fn loading_input(
    mut state: ResMut<Acquisition>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    pause: NonSend<super::pause_menu::PauseMenu>,
    mut cursors: Query<&mut bevy::window::CursorOptions>,
) {
    if state.finished {
        return;
    }
    for mut cursor in &mut cursors {
        cursor.visible = false;
        cursor.grab_mode = bevy::window::CursorGrabMode::None;
    }
    if state.movie.is_none() {
        return;
    }
    let keyboard = crate::platform::bindings::Keyboard::default();
    for (down, codes) in [
        (true, keys.get_just_pressed().collect::<Vec<_>>()),
        (false, keys.get_just_released().collect()),
    ] {
        for code in codes {
            if let Some(engine) = super::engine_keys::engine_key(*code) {
                pause.loading_key(down, keyboard.virtual_key(engine).unwrap_or(engine));
            }
        }
    }
    for (button, index) in [
        (MouseButton::Left, 0),
        (MouseButton::Right, 1),
        (MouseButton::Middle, 2),
    ] {
        if buttons.just_pressed(button) {
            pause.loading_button(true, index);
        }
        if buttons.just_released(button) {
            pause.loading_button(false, index);
        }
    }
    // Host diagnostic: use the movie's real input route after completion,
    // allowing unattended loading checks without bypassing its state machine.
    if !state.debug_continued
        && state.completion_visible
        && (matches!(
            std::env::var("DH2_DEBUG_CONTINUE_LOADING").as_deref(),
            Ok("1" | "mouse")
        ) || crate::env_present!("DH2_BENCHMARK_SECONDS"))
    {
        if crate::env_is!("DH2_DEBUG_CONTINUE_LOADING", "mouse") {
            pause.loading_button(true, 0);
            pause.loading_button(false, 0);
        } else {
            pause.loading_key(true, 13);
            pause.loading_key(false, 13);
        }
        state.debug_continued = true;
    }
}

pub(super) fn is_playing(state: Res<Acquisition>) -> bool {
    state.finished
}

pub(super) fn scene_published(published: Res<ScenePublished>) -> bool {
    published.0
}
