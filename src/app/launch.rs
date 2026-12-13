//! Launch.
use bevy::prelude::*;

use super::{
    archive, auto_exposure, benchmark_frames, camera_controls, coarse_depth, collision_report,
    cull_small_local_lights, entities, env, finish_streaming_diagnostics, frame_profile,
    game_clock_runtime, game_settings, initialize_parallel_shadow_owner, local_shadow_updates,
    publish_initial_whole_view_depth, report_prepared_diffuse_images, screen_shadow_pass, setup,
    shadow_pass, shadow_sampling, shadow_updates, show_frame_rate, snapshot_once,
    stream_visible_models, stream_visible_textures, sync_shadow_target, update_coordinate_overlay,
    DecalExtension, DecalMaterial, LocalLightCullEnabled, LocalLightCullStats, MaterialPlugin,
    PathBuf, PreparedImageMailbox, ProbeExtension, ProbeMaterial, Render, RenderApp, RenderSystems,
    Shader, VisibilityElapsedTiming, VisibilitySystems, DECAL_SHADER_HANDLE, FILLING_SHADER_HANDLE,
    INDIRECT_SHADER_HANDLE, LOCAL_LIGHT_MIN_AREA_PIXELS, PROBE_PREPASS_SHADER_HANDLE,
    PROBE_SHADER_HANDLE, SKY_SHADER_HANDLE, SURFACE_SHADER_HANDLE, VISTA_SHADER_HANDLE,
};

/// Adapt owner errors at the host schedule boundary. Keeping the callback
/// generic preserves a distinct system identity for each registered function.
fn gameplay_system<F>(
    mut callback: F,
) -> impl FnMut(&mut World) -> Result<(), bevy::ecs::error::BevyError>
where
    F: FnMut(&mut World) -> Result<(), String> + Send + Sync + 'static,
{
    move |world| callback(world).map_err(Into::into)
}

fn finish_shader_preparation(
    time: Res<Time>,
    mut state: Local<(f32, f32, usize)>,
    mut exit: MessageWriter<AppExit>,
) {
    if !crate::env_present!("DH2_SHADER_PREPARE") {
        return;
    }
    state.0 += time.delta_secs();
    let count = std::env::var_os("DH2_SHADER_CACHE_DIR")
        .and_then(|path| std::fs::read_dir(path).ok())
        .map(|entries| {
            entries
                .filter_map(Result::ok)
                .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "bin"))
                .count()
        })
        .unwrap_or(0);
    if count == state.2 {
        state.1 += time.delta_secs();
    } else {
        state.1 = 0.0;
        state.2 = count;
    }
    // Offline preparation has its own completion condition. It must not depend
    // on the normal client's loading transition because that transition can
    // wait on resources which are intentionally absent from the empty
    // preparation cache. The cache must be quiet before the job exits.
    if state.1 >= 10.0 {
        info!("offline shader preparation complete");
        exit.write(AppExit::Success);
    } else if state.0 >= 300.0 {
        error!("offline shader preparation did not reach a stable cache");
        exit.write(AppExit::Error(std::num::NonZeroU8::new(1).unwrap()));
    }
}

fn handle_render_error(
    error: &bevy::render::error_handler::RenderError,
    _main_world: &mut World,
    _render_world: &mut World,
) -> bevy::render::error_handler::RenderErrorPolicy {
    if crate::env_present!("DH2_SHADER_PREPARE")
        && matches!(&error.ty, bevy::render::error_handler::ErrorType::DeviceLost)
    {
        error!("Offline shader preparation stopped after device loss");
        std::process::exit(2);
    }
    error!(
        "Renderer error contained without terminating the client: {:?}",
        error.ty
    );
    bevy::render::error_handler::RenderErrorPolicy::StopRendering
}

/// Host root for the immutable archive namespace. Declared before App so its
/// world and workers release their leases before this session root retires.
pub(super) struct CatalogSession(pub(super) u64);
impl Drop for CatalogSession {
    fn drop(&mut self) {
        archive::Catalog::release_shared(self.0);
    }
}

#[derive(Clone, Copy)]
pub(super) enum HostMode {
    Window,
    /// `pipelined` keeps the visible client's overlapped main/render frame;
    /// lifecycle observations step both worlds serially to inspect each frame.
    Offscreen {
        extent: UVec2,
        pipelined: bool,
    },
}
impl HostMode {
    fn offscreen(self) -> bool {
        matches!(self, Self::Offscreen { .. })
    }
}

pub(super) fn run() -> Result<(), Box<dyn std::error::Error>> {
    let Some(base) = crate::platform::game_folder::game_base_or_ask()? else {
        crate::platform::client_diagnostics::record("No game folder chosen");
        return Ok(());
    };
    let requested = env::args()
        .nth(1)
        .unwrap_or_else(|| crate::assets::level::DEFAULT_LEVEL.to_owned());
    // Host diagnostic: observe this executable's actual loading/render/exit
    // schedules without a Winit window, focus changes or a second build.
    if let Ok(mode) = env::var("DH2_DEBUG_RUNTIME_LIFECYCLE") {
        return super::runtime_lifecycle_diagnostics::inspect_runtime_lifecycles(
            &base,
            &[requested, mode],
        );
    }
    let mode = if crate::env_is!("DH2_BENCHMARK_OFFSCREEN", "1") {
        let size = env::var("DH2_BENCHMARK_SIZE").unwrap_or_else(|_| "1920x1080".to_owned());
        let (width, height) = size
            .split_once('x')
            .ok_or("DH2_BENCHMARK_SIZE must be WIDTHxHEIGHT")?;
        let extent = UVec2::new(width.parse()?, height.parse()?);
        if extent.min_element() == 0 {
            return Err("benchmark dimensions must be positive".into());
        }
        // DH2_DEBUG_SERIAL_OFFSCREEN=1 restores the serial main/render step
        // for paired comparisons with earlier offscreen measurements.
        let pipelined = !crate::env_is!("DH2_DEBUG_SERIAL_OFFSCREEN", "1");
        println!(
            "Offscreen host: pipelined rendering {}",
            if pipelined { "on" } else { "off" }
        );
        HostMode::Offscreen { extent, pipelined }
    } else {
        HostMode::Window
    };
    let mut runtime = build(base, requested, mode)?;
    if mode.offscreen() {
        while runtime.app.plugins_state() == bevy::app::PluginsState::Adding {
            bevy::tasks::tick_global_task_pools_on_main_thread();
            std::thread::yield_now();
        }
        runtime.app.finish();
        runtime.app.cleanup();
        loop {
            match runtime.step().map_err(std::io::Error::other)? {
                None => {}
                Some(bevy::app::AppExit::Success) => break,
                Some(bevy::app::AppExit::Error(code)) => {
                    return Err(format!("Game runtime exited with error code {code}").into());
                }
            }
        }
        return Ok(());
    }
    if let bevy::app::AppExit::Error(code) = runtime.app.run() {
        return Err(format!("Game runtime exited with error code {code}").into());
    }
    Ok(())
}

/// One production builder for the visible client and windowless observations.
/// Host selection changes only presentation/input plumbing, never game systems.
pub(super) fn build(
    base: PathBuf,
    requested: String,
    mode: HostMode,
) -> Result<super::offscreen_runtime::Runtime, Box<dyn std::error::Error>> {
    println!(
        "Local-light culling: enabled (initial map Umbra candidates + non-Umbra fallback; fallback minimum {:.0} px)",
        LOCAL_LIGHT_MIN_AREA_PIXELS,
    );
    super::load_timing::mark("start");
    crate::platform::client_diagnostics::record_setup(&base);
    let base_for_loading = base.clone();
    let catalog = archive::Catalog::shared(&base)?;
    let _catalog_session = CatalogSession(catalog.identity());
    // Drop App and its worker owners before audio caches, then the catalog.
    let _audio_session = super::audio::AudioSession::begin()?;
    super::load_timing::mark("catalog");
    let level = crate::assets::level::LevelResources::resolve(&catalog, &requested)?;
    // The map beside the level's entities (`gameLocal.m_mapInfo` is the decl
    // naming it).
    if let Some(map) = level.entities.strip_suffix(".entities") {
        crate::gameplay::map_info::set_current_map(&format!("{map}.map"));
    }
    println!(
        "Level source: installed resource archives; world={}, entities={}, tome={}, physics={:?}",
        level.world, level.entities, level.tome, level.physics
    );
    let mut app = App::new();
    // bevy_backend: the original ships compiled shaders. The cache remains a
    // loading-phase input. The backend rejects a cache miss after loading is
    // complete instead of compiling on a gameplay thread.
    // SAFETY: set before the renderer and its threads start.
    unsafe {
        env::remove_var("DH2_SHADER_LOADING_COMPLETE");
    }
    if env::var_os("DH2_SHADER_CACHE_DIR").is_none() {
        // SAFETY: set before the renderer and its threads start.
        unsafe {
            env::set_var(
                "DH2_SHADER_CACHE_DIR",
                crate::platform::home::home().cache_dir().join("shaders"),
            );
        }
    }
    if env::var_os("DH2_SHADER_SHIPPED_CACHE_DIR").is_none() {
        let shipped =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/shaders/dx12-cache");
        if shipped.is_dir() {
            // SAFETY: set before renderer threads start.
            unsafe {
                env::set_var("DH2_SHADER_SHIPPED_CACHE_DIR", shipped);
            }
        }
    }
    let compute_threads = env::var("DH2_COMPUTE_THREADS")
        .ok()
        .map(|value| value.parse::<usize>())
        .transpose()?;
    // bevy_backend: Bevy sizes its pools from the hardware thread count: 25%
    // each for I/O and async compute by default, the rest for compute. Here
    // the I/O pool runs the serial texture reader (one thread at most) and
    // the async pool waits on the early Tome query and compiles pipelines in
    // bursts while new areas come into view. Frame work runs on the compute
    // pool, which gets every hardware thread: the main and render threads
    // mostly wait on it, and idle I/O and async threads park. On the eotw
    // camera path with 4 cores (affinity 0x55), compute 2 (the remainder)
    // ran 65 fps, 3 ran 81 and 4 ran 89; on 12 threads, 9 and 12 measured
    // the same.
    let mut task_pools = bevy::app::TaskPoolOptions::default();
    task_pools.io.percent = 0.1;
    task_pools.async_compute.percent = 0.15;
    task_pools.compute.min_threads =
        std::thread::available_parallelism().map_or(1, |threads| threads.get());
    if let Some(threads) = compute_threads {
        if !(1..=32).contains(&threads) {
            return Err("DH2_COMPUTE_THREADS must be between 1 and 32".into());
        }
        task_pools.compute.min_threads = threads;
        task_pools.compute.max_threads = threads;
    }
    // An explicit host benchmark size keeps pixel/LOD work independent of
    // desktop resolution and DPI. Ordinary launches retain borderless mode.
    let benchmark_resolution = if let Ok(size) = env::var("DH2_BENCHMARK_SIZE") {
        let (width, height) = size
            .split_once('x')
            .ok_or("DH2_BENCHMARK_SIZE must be WIDTHxHEIGHT")?;
        let (width, height) = (width.parse::<u32>()?, height.parse::<u32>()?);
        if width == 0 || height == 0 {
            return Err("benchmark dimensions must be positive".into());
        }
        Some(bevy::window::WindowResolution::new(width, height).with_scale_factor_override(1.0))
    } else {
        None
    };
    let presentation =
        game_settings::read_presentation_settings().map_err(std::io::Error::other)?;
    let mut display_state = None;
    let mut graphics = bevy::render::settings::WgpuSettings::default();
    // bevy_backend: debug builds otherwise inherit wgpu's debugging flags, which
    // enable the D3D12 debug layer and validate every command at encoder finish.
    // Use the release flags in every profile; WGPU_VALIDATION=1 / WGPU_DEBUG=1
    // still opt in for validation sessions.
    graphics.instance_flags =
        bevy::render::settings::InstanceFlags::VALIDATION_INDIRECT_CALL.with_env();
    #[cfg(target_os = "windows")]
    if !crate::env_present!("WGPU_BACKEND") {
        graphics.backends = Some(bevy::render::settings::Backends::DX12);
    }
    graphics.features |= bevy::render::settings::WgpuFeatures::DEPTH_CLIP_CONTROL
        | bevy::render::settings::WgpuFeatures::DEPTH32FLOAT_STENCIL8
        | bevy::render::settings::WgpuFeatures::FLOAT32_FILTERABLE;
    graphics.features |= bevy::render::settings::WgpuFeatures::TEXTURE_COMPRESSION_BC
        | bevy::render::settings::WgpuFeatures::TEXTURE_COMPRESSION_BC_SLICED_3D;
    // Direct-instanced particle surfaces pass {mesh_index, first} as immediates.
    graphics.features |= bevy::render::settings::WgpuFeatures::IMMEDIATES;
    let mut limits = graphics.limits.clone();
    limits.max_immediate_size = limits
        .max_immediate_size
        .max(crate::rendering::bevy_backend::particle_meshes::IMMEDIATE_SIZE);
    graphics.limits = limits;
    #[cfg(target_os = "windows")]
    crate::platform::host_graphics::prefer_installed_dxc(&mut graphics);
    let mut plugins = DefaultPlugins
        .set(bevy::log::LogPlugin {
            custom_layer: crate::platform::client_diagnostics::log_layer,
            ..default()
        })
        .set(bevy::app::TaskPoolPlugin {
            task_pool_options: task_pools,
        })
        // Host diagnostic: benchmarks and DH2_DEBUG_MUTE=1 play silently;
        // DH2_DEBUG_BENCHMARK_AUDIO=1 keeps benchmark audio for level captures.
        .set(bevy::audio::AudioPlugin {
            global_volume: bevy::audio::GlobalVolume::new(
                if mode.offscreen()
                    || (benchmark_resolution.is_some() || env::var("DH2_BENCHMARK_SECONDS").is_ok())
                        && !crate::env_is!("DH2_DEBUG_BENCHMARK_AUDIO", "1")
                    || crate::env_is!("DH2_DEBUG_MUTE", "1")
                {
                    bevy::audio::Volume::SILENT
                } else {
                    bevy::audio::Volume::Linear(1.0)
                },
            ),
            ..default()
        })
        .set(bevy::window::WindowPlugin {
            // The loading owner drains the canonical level before the
            // runner drops the world. Window close uses that same path.
            close_when_requested: false,
            primary_window: Some(if let HostMode::Offscreen { extent, .. } = mode {
                bevy::window::Window {
                    resolution: bevy::window::WindowResolution::new(extent.x, extent.y)
                        .with_scale_factor_override(1.0),
                    mode: bevy::window::WindowMode::Windowed,
                    visible: false,
                    focused: false,
                    ..default()
                }
            } else {
                // The cvars choose the window (display_settings).
                let (window, state) =
                    super::display_settings::initial_window(bevy::window::Window {
                        // Match the installed game's measured r_fullscreen=2 borderless mode.
                        // DH2_BORDERLESS=0 remains available for windowed debugging.
                        resolution: benchmark_resolution.clone().unwrap_or_default(),
                        decorations: benchmark_resolution.is_none(),
                        resizable: benchmark_resolution.is_none(),
                        mode: if benchmark_resolution.is_some() {
                            bevy::window::WindowMode::Windowed
                        } else if !crate::env_is!("DH2_BORDERLESS", "0") {
                            bevy::window::WindowMode::BorderlessFullscreen(
                                bevy::window::MonitorSelection::Primary,
                            )
                        } else {
                            bevy::window::WindowMode::Windowed
                        },
                        desired_maximum_frame_latency: env::var("DH2_FRAME_LATENCY")
                            .ok()
                            .and_then(|s| s.parse().ok())
                            .or(Some(presentation.frame_latency())),
                        // The uncapped game uses composited DISCARD presentation.
                        // The DX12 host bridge implements that path for Mailbox.
                        present_mode: if !crate::env_is!("DH2_NO_VSYNC", "0") {
                            if cfg!(target_os = "windows") {
                                bevy::window::PresentMode::Mailbox
                            } else {
                                bevy::window::PresentMode::AutoNoVsync
                            }
                        } else {
                            bevy::window::Window::default().present_mode
                        },
                        ..default()
                    });
                display_state = Some(state);
                window
            }),
            ..default()
        })
        .set(bevy::render::RenderPlugin {
            render_creation: bevy::render::settings::RenderCreation::Automatic(Box::new(graphics)),
            ..default()
        });
    if mode.offscreen() {
        plugins = plugins
            .disable::<bevy::winit::WinitPlugin>()
            .disable::<bevy::audio::AudioPlugin>();
    }
    if matches!(
        mode,
        HostMode::Offscreen {
            pipelined: false,
            ..
        }
    ) {
        plugins = plugins.disable::<bevy::render::pipelined_rendering::PipelinedRenderingPlugin>();
    }
    app.add_plugins(plugins);
    app.insert_resource(bevy::render::error_handler::RenderErrorHandler(
        handle_render_error,
    ));
    if compute_threads.is_some() {
        println!(
            "Host compute workers: {}",
            bevy::tasks::ComputeTaskPool::get().thread_num()
        );
    }
    // LogTracer initializes `log` at TRACE even when tracing rejects TRACE.
    // wgpu constructs owned resource labels before that later rejection.
    // Match the subscriber's actual upper bound before formatting log args;
    // explicitly enabled debug/trace output remains available.
    log::set_max_level(
        bevy::log::tracing_subscriber::filter::LevelFilter::current()
            .to_string()
            .parse()
            .unwrap_or(log::LevelFilter::Trace),
    );
    if crate::env_is!("DH2_CPU_PROFILE", "1") {
        println!("CPU_PROFILE log_max_level={}", log::max_level());
    }
    if crate::env_is!("DH2_RENDER_PROFILE", "1") {
        println!(
            "Bevy render profiling enabled (GPU timestamps and pipeline stats require Vulkan or DX12)"
        );
        app.add_plugins((
            bevy::diagnostic::FrameTimeDiagnosticsPlugin::default(),
            bevy::render::diagnostic::RenderDiagnosticsPlugin,
        ));
    }
    if crate::env_is!("DH2_RENDER_PROFILE", "1") || crate::env_is!("DH2_CPU_PROFILE", "1") {
        frame_profile::install(&mut app);
    }
    let parallel_finalization = cfg!(target_os = "windows");
    // Each chunk records and finishes on its own thread. At the eotw
    // view (release, PresentMon, 3-5 runs each) 4096 left the main
    // opaque encoder's 1.32 ms finish as the frame's last task:
    // p50 11.29 ms; 1024 10.89, 512 10.86, 256 10.94, 128 11.14.
    if let Some(chunk_size) =
        (cfg!(target_os = "windows") && parallel_finalization).then_some(512usize)
    {
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.insert_resource(bevy::render::render_phase::CameraDrawChunking::new(
                chunk_size,
            ));
        }
    }
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.insert_resource(super::materials::depth_prepass_material_keys());
    }
    if parallel_finalization {
        if let Some(render) = app.get_sub_app_mut(bevy::render::RenderApp) {
            render.insert_resource(bevy::render::renderer::ParallelCommandFinalization);
        }
    }
    if let Some(render) = app.get_sub_app_mut(RenderApp) {
        render.init_resource::<bevy::render::storage::ShaderBufferUploadBatch>();
    }
    super::projectiles::install(&mut app);
    super::controller_feedback::install(&mut app);
    super::grenade_cooking::install(&mut app);
    super::explosions::install(&mut app);
    super::breakables::install(&mut app);
    super::entity_functions::install(&mut app);
    app.add_systems(
        First,
        gameplay_system(super::time_sync::publish_transitions)
            .after(game_clock_runtime::ClockSystems::Advance),
    );
    super::player_arms::install_equipment_retirement(&mut app);
    super::world_models::install(&mut app);
    crate::rendering::bevy_backend::entity_preparation::install(&mut app);
    app.init_resource::<super::interaction_focus::DiscoveredDocuments>();
    app.insert_resource(super::player_statistics::PlayerStatistics::prepare());
    app.init_resource::<super::readable_movie::ReadableRequests>();
    app.add_plugins(crate::rendering::bevy_backend::flash_ui::FlashUiPlugin);
    if !mode.offscreen() {
        app.add_plugins(super::display_settings::DisplaySettingsPlugin(
            std::sync::Mutex::new(display_state.take()),
        ));
    } else {
        // No native display mode/presentation owner exists offscreen. Keep
        // its ordinary wall-clock limiter, without rewriting viewport metadata.
        app.init_resource::<super::display_settings::DisplaySettings>()
            .add_systems(Last, super::display_settings::limit_frame_rate);
    }
    // Host asset owners must collect dropped assets and process dependencies
    // even while map systems are suspended by the loading screen.
    app.add_plugins(MaterialPlugin::<ProbeMaterial>::default())
        .add_plugins(MaterialPlugin::<DecalMaterial>::default())
        .add_plugins(super::audio::AudioAssetsPlugin)
        .add_plugins(crate::rendering::bevy_backend::sky_mask::SkyAssetsPlugin);
    // This session owner and its render acknowledgement must survive scene
    // publication withdrawal, so register before the loading schedule snapshot.
    super::environment_effects::register(&mut app);
    if let HostMode::Offscreen { extent, .. } = mode {
        super::offscreen_runtime::install(&mut app, extent)?;
    }
    let loading_schedules = super::loading_screen::Schedules::capture(&mut app);
    app.add_systems(
        Update,
        super::environment_effects::bind_legacy_pools
            .run_if(super::environment_effects::needs_bind_legacy_pools)
            .before(gameplay_system(super::player::prepare_animation_frame))
            .before(super::player::update_player)
            .before(super::pause_fx::update_pause_screen_fx),
    );
    app.add_systems(
        PostUpdate,
        gameplay_system(super::environment_effects::prepare)
            .run_if(super::environment_effects::needs_prepare)
            .after(super::usable_effects::publish)
            .before(super::particle_view::advance_view_effects),
    );
    app.add_systems(
        PostUpdate,
        super::environment_effects::publish
            .after(super::particle_view::advance_view_effects)
            .before(super::display_scene::publish_display_frame)
            .before(super::fog_scene::publish_fog_frame)
            .before(super::water_scene::publish_water_frame),
    );
    app.init_resource::<crate::gameplay::effects::screen_fade::FxScreenFadeFrame>();
    app.add_plugins(auto_exposure::ExposurePlugin)
        .add_systems(PreUpdate, super::objectives::connect)
        // Graph spawn requests from the previous effect update are
        // constructed before this frame's effect update reads their results.
        .add_systems(PreUpdate, gameplay_system(super::script_spawner::update))
        .add_systems(
            PostUpdate,
            super::objectives::update
                .after(crate::rendering::bevy_backend::camera_scene::simulate_effects),
        )
        .add_systems(
            PostUpdate,
            super::objective_markers::update
                .after(super::objectives::update)
                .run_if(super::loading_screen::is_playing),
        )
        .add_plugins(super::audio::SoundPlugin)
        .add_plugins(crate::rendering::bevy_backend::display_scene::DisplayPlugin)
        .add_plugins(super::alpha_depth_pass::AlphaDepthPassPlugin)
        .init_resource::<super::eye_caustics::EyeCausticVolumes>()
        .add_systems(PostUpdate, super::eye_caustics::bind)
        .add_systems(PostUpdate, super::oit_parameters::refresh)
        .add_plugins(game_clock_runtime::ClockRuntimePlugin)
        .init_resource::<super::gameplay_replay::GameplayReplay>()
        .init_resource::<super::level_coordinator::LevelCoordinator>()
        .init_resource::<super::save_coordinator::SaveCoordinator>()
        .add_plugins(shadow_pass::ShadowScenePlugin)
        .add_plugins(screen_shadow_pass::ScreenShadowScenePlugin)
        .add_plugins(coarse_depth::CoarseDepthPlugin)
        .add_plugins(crate::rendering::bevy_backend::fog::FogPlugin)
        .add_plugins(crate::rendering::bevy_backend::water_scene::WaterPlugin)
        .init_resource::<super::scene_queue::VisibleSceneInstances>()
        .init_resource::<super::visibility_queries::EarlyTomeQuery>()
        .init_resource::<super::world_instances::WorldMatrices>()
        .init_resource::<shadow_updates::ParallelShadowCpu>()
        .init_resource::<local_shadow_updates::LocalShadowCpu>()
        .init_resource::<local_shadow_updates::LocalShadowViewControls>()
        .init_resource::<local_shadow_updates::LocalShadowDraws>()
        .init_resource::<shadow_updates::ParallelWorldDraws>()
        .init_resource::<shadow_updates::ModelCasterFrame>()
        .init_resource::<shadow_updates::RuntimeSurfaceCasters>()
        .init_resource::<shadow_updates::ParallelModelDraws>()
        .add_plugins(super::decal_pass::DecalPassPlugin)
        .add_plugins(super::projected_decals::ProjectedDecalPlugin)
        .insert_resource(VisibilityElapsedTiming::default())
        .init_resource::<super::model_motion::ModelMotionBindings>()
        .insert_resource(LocalLightCullEnabled(true))
        .insert_resource(LocalLightCullStats::default())
        .add_systems(
            Startup,
            (
                shadow_updates::initialize_screen_shadow_source,
                setup,
                super::vegetation_wind::initialize_vegetation_wind,
                initialize_parallel_shadow_owner,
                shadow_updates::initialize_parallel_receiver_source,
                local_shadow_updates::initialize_local_shadow_owner,
            )
                .chain(),
        )
        .add_systems(Startup, super::gameplay_replay::initialize)
        .add_systems(
            Update,
            (
                (
                    gameplay_system(super::power_wheel::before_ui)
                        .before(super::pause_menu::update_pause_menu),
                    super::player::sample_player_input,
                    camera_controls.run_if(super::pause_menu::game_not_paused),
                    super::interaction_focus::apply_inventory_modifiers,
                    super::player_actions::advance_selection,
                    super::runtime_materials::equipment_admission::advance,
                    super::runtime_entities::advance_frame,
                    super::ai_world::creation::update,
                    super::weapon_firing::prepare,
                    gameplay_system(super::fx_gameplay::prepare),
                    gameplay_system(super::water_impacts::prepare),
                    (
                        gameplay_system(super::physics_scene::grenades::prepare),
                        gameplay_system(super::physics_scene::whale_oil_tank::update),
                    )
                        .chain(),
                    super::weapon_throwing::prepare,
                    gameplay_system(super::grenade_cooking::prepare),
                    super::carrying_resources::prepare,
                    super::player_actions::prepare_fx,
                    super::controller_feedback::prepare,
                    super::power_world::update,
                    gameplay_system(super::physics_scene::occluded_sensor::resolve_pending)
                        .run_if(super::pause_menu::game_not_paused)
                        .run_if(super::loading_screen::is_playing),
                    super::power_execution::before_frame,
                )
                    .chain(),
                (
                    (
                        gameplay_system(super::animation_effects::prepare)
                            .run_if(super::animation_effects::needs_work),
                        gameplay_system(super::player::prepare_animation_frame),
                        gameplay_system(super::player_animation_events::update),
                        gameplay_system(super::power_execution::execute_animation_actions),
                    )
                        .chain(),
                    gameplay_system(super::physics_scene::ai_managers::before_actors)
                        .run_if(super::loading_screen::is_playing),
                    (
                        super::player::update_player,
                        gameplay_system(super::power_wheel::after_player),
                        gameplay_system(super::physics_scene::damage::publish_player_context),
                        super::runtime_materials::equipment_admission::publish_callbacks,
                        gameplay_system(super::physics_scene::player_reference::update),
                        gameplay_system(super::heart::update_frame)
                            .run_if(super::loading_screen::is_playing),
                        gameplay_system(super::physics_scene::carrying_host::update_loot_pull)
                            .run_if(super::loading_screen::is_playing),
                        gameplay_system(super::pickups::update)
                            .run_if(super::loading_screen::is_playing),
                        super::physics_scene::carrying_host::update
                            .run_if(super::loading_screen::is_playing),
                        super::weapon_firing::publish.run_if(super::loading_screen::is_playing),
                        super::weapon_throwing::publish.run_if(super::loading_screen::is_playing),
                        gameplay_system(super::projectiles::update)
                            .run_if(super::loading_screen::is_playing),
                        gameplay_system(super::physics_scene::ai_managers::update)
                            .run_if(super::loading_screen::is_playing),
                        super::power_execution::after_frame,
                        gameplay_system(super::grenade_cooking::update)
                            .run_if(super::loading_screen::is_playing),
                        gameplay_system(super::flash_surfaces::update),
                        super::entity_messages::update,
                        gameplay_system(super::flash_surfaces::finish),
                        gameplay_system(super::breakables::update)
                            .run_if(super::loading_screen::is_playing),
                        gameplay_system(super::physics_scene::lifetime::advance)
                            .run_if(super::loading_screen::is_playing),
                    )
                        .chain(),
                    (
                        super::power_world::publish_sounds,
                        super::player::publish_drowning_fx,
                        super::player_actions::update_player_fx,
                        super::player_arms::update_player_arms,
                        //State/partial-cast changes can enqueue accepted timed exits
                        //after the pre-component drain. Deliver those without another
                        //animation advance, before querying the newly published blade.
                        gameplay_system(super::player_animation_events::finish_accepted),
                        //Preparation and actual FX/audio retirement must also progress
                        //behind loading and while paused; the canonical entity delta
                        //inside this owner gates the gameplay contact/submit phase.
                        gameplay_system(super::melee::update),
                        super::save_coordinator::capture,
                        super::gameplay_replay::checkpoint,
                    )
                        .chain(),
                )
                    .chain(),
                super::fog_scene::update_world_wind,
                super::vegetation_wind::advance_trigger_winds,
                super::machinery::update_machinery,
                super::machinery::pose_physics_systems,
                update_coordinate_overlay,
                snapshot_once.run_if(super::loading_screen::is_playing),
                benchmark_frames.run_if(super::loading_screen::is_playing),
                show_frame_rate,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            (
                gameplay_system(super::damage_zones::gather),
                gameplay_system(super::damage_zones::update),
                // GameLocal (8ad260) samples phase-4 joints before 8af460
                // drives the bound rigid bodies and steps the physics world.
                super::physics_scene::runtime_animation::update,
                super::physics_scene::simulation::update,
                super::physics_scene::trigger_events::player_overlaps,
                gameplay_system(super::physics_scene::water_publication::update),
                gameplay_system(super::water_impacts::update),
                gameplay_system(super::explosions::update),
                super::entity_messages::update,
                gameplay_system(super::physics_scene::flammable::update),
                gameplay_system(super::breakables::update),
                gameplay_system(super::physics_scene::lifetime::advance),
                super::entity_messages::update,
                gameplay_system(super::entity_functions::update),
                gameplay_system(super::entity_removal::update),
                super::physics_scene::openable::update,
            )
                .chain()
                .before(super::model_motion::publish_model_poses)
                .run_if(super::pause_menu::game_not_paused)
                .run_if(super::loading_screen::is_playing),
        )
        .add_systems(
            PostUpdate,
            super::model_motion::publish_model_poses
                .before(bevy::transform::TransformSystems::Propagate)
                .before(stream_visible_models)
                .before(shadow_updates::collect_model_casters),
        )
        .add_systems(
            PreUpdate,
            (
                super::player_statistics::bind_prepared_chapter,
                super::interaction_focus::initialize_inventory,
            )
                .chain(),
        )
        .add_systems(
            PostUpdate,
            super::interactions::sync_boxes.after(super::model_motion::publish_model_poses),
        )
        .add_systems(
            PostUpdate,
            super::interactions::focus_and_interact
                .after(super::interactions::sync_boxes)
                .run_if(super::pause_menu::game_not_paused)
                .run_if(super::loading_screen::is_playing),
        )
        .add_systems(
            PostUpdate,
            super::interactions::retire_admitted_pickups
                .after(super::interactions::focus_and_interact)
                .before(stream_visible_models)
                .before(shadow_updates::collect_model_casters),
        )
        .add_systems(
            PostUpdate,
            super::usable_animation::advance
                // 8ad260 runs stage 4 before 8af460 consumes joint poses.
                // A moving handle's collider and this frame's focus query must
                // see the same window pose as its mesh.
                .before(super::physics_scene::runtime_animation::update)
                .before(stream_visible_models)
                .before(shadow_updates::collect_model_casters)
                .run_if(super::loading_screen::scene_published),
        )
        .add_systems(
            PostUpdate,
            super::machinery::pose_scene_systems
                .after(super::usable_animation::advance)
                .before(stream_visible_models)
                .before(shadow_updates::collect_model_casters)
                .run_if(super::loading_screen::is_playing),
        )
        .add_systems(
            PostUpdate,
            super::physics_scene::document_hierarchy::update_bound_renders
                .after(super::machinery::pose_physics_systems)
                .after(super::usable_animation::advance)
                .after(super::machinery::pose_scene_systems)
                .after(super::model_motion::publish_model_poses)
                .before(super::model_motion::publish_bound_model_poses)
                .run_if(super::pause_menu::game_not_paused)
                .run_if(super::loading_screen::is_playing),
        )
        .add_systems(
            PostUpdate,
            super::model_motion::publish_bound_model_poses
                .before(bevy::transform::TransformSystems::Propagate)
                .before(stream_visible_models)
                .before(shadow_updates::collect_model_casters),
        )
        .add_systems(
            PostUpdate,
            (
                gameplay_system(super::animation_effects::update)
                    .run_if(super::animation_effects::needs_work),
                gameplay_system(super::physics_scene::fx_component::update),
                super::usable_effects::prepare_requests,
                super::runtime_fx_images::synchronize,
                super::runtime_materials::coordinate.run_if(super::runtime_materials::needs_update),
                super::projected_decals::publish_runtime,
                super::usable_effects::publish,
            )
                .chain()
                .after(super::usable_animation::advance)
                .after(super::model_motion::publish_model_poses)
                // The loading gate's "initial player resources" waits for owned
                // equipment admission, which this coordinator publishes: it runs
                // once the scene is published, not only after loading ends.
                .run_if(super::loading_screen::scene_published),
        )
        .add_systems(
            PostUpdate,
            super::world_models::advance_after_materials
                .after(super::runtime_materials::coordinate)
                .before(super::world_models::publish_poses)
                .before(bevy::asset::AssetEventSystems)
                .run_if(super::loading_screen::scene_published),
        )
        .add_systems(
            PostUpdate,
            super::world_models::publish_poses
                .after(stream_visible_models)
                .after(super::world_models::advance_after_materials)
                .before(VisibilitySystems::VisibilityPropagate)
                .before(VisibilitySystems::CheckVisibility)
                .before(shadow_updates::collect_particle_casters)
                .before(shadow_updates::prepare_parallel_shadow_cpu)
                .before(bevy::asset::AssetEventSystems),
        )
        .init_resource::<super::world_models::WorldModelShadowBounds>()
        .add_systems(
            PostUpdate,
            super::world_models::publish_render_poses
                .after(super::world_models::publish_poses)
                .before(VisibilitySystems::VisibilityPropagate)
                .before(VisibilitySystems::CheckVisibility)
                .before(shadow_updates::collect_particle_casters)
                .before(bevy::asset::AssetEventSystems),
        )
        // The clocks read only resources, and their neighbours' commands (and
        // their own) only write the error `AppExit`, so these edges need no
        // command flush. Bevy shares auto sync points by graph depth: with
        // flushes here the clocks waited for the audio chain's flush after
        // `play_events`, which held vegetation wind and the shadow tail.
        .add_systems(
            PostUpdate,
            super::model_motion::publish_shader_clocks
                .after_ignore_deferred(super::world_models::publish_render_poses)
                .after_ignore_deferred(game_clock_runtime::ClockSystems::PublishView)
                .before_ignore_deferred(shadow_updates::collect_particle_casters)
                .before_ignore_deferred(shadow_updates::prepare_parallel_model_draws)
                .before_ignore_deferred(local_shadow_updates::publish_local_shadow_draws)
                .before_ignore_deferred(super::vegetation_wind::update_vegetation_wind)
                .before(bevy::asset::AssetEventSystems),
        )
        .add_systems(
            PostUpdate,
            super::projected_decals::sync_model_projections
                .after(super::world_models::publish_render_poses)
                .after(crate::rendering::bevy_backend::camera_scene::simulate_effects),
        )
        .add_systems(
            PostUpdate,
            super::world_models::observe_visibility.after(VisibilitySystems::CheckVisibility),
        )
        .add_systems(
            PostUpdate,
            publish_initial_whole_view_depth
                .after(game_clock_runtime::ClockSystems::PublishView)
                .before(bevy::asset::AssetEventSystems),
        )
        .add_systems(
            PostUpdate,
            super::visibility_queries::begin_tome_query
                .before(bevy::transform::TransformSystems::Propagate)
                .before(stream_visible_models),
        )
        .add_systems(
            PostUpdate,
            stream_visible_models
                .after(VisibilitySystems::UpdateFrusta)
                .before(VisibilitySystems::VisibilityPropagate)
                .before(VisibilitySystems::CheckVisibility),
        )
        .add_systems(
            PostUpdate,
            cull_small_local_lights
                .after(stream_visible_models)
                .after(VisibilitySystems::UpdateFrusta)
                .before(VisibilitySystems::VisibilityPropagate)
                .before(VisibilitySystems::CheckVisibility),
        )
        .add_systems(
            PostUpdate,
            // Reads resources and the camera only: the lazily spawned scene
            // instances of streaming need no sync point before it.
            shadow_updates::prepare_parallel_shadow_cpu
                .after_ignore_deferred(stream_visible_models)
                .after(shadow_updates::collect_model_casters)
                .after(game_clock_runtime::ClockSystems::PublishView),
        )
        .add_systems(
            PostUpdate,
            shadow_updates::collect_model_casters.after(stream_visible_models),
        )
        .add_systems(
            PostUpdate,
            shadow_updates::prepare_parallel_world_draws
                .after(shadow_updates::prepare_parallel_shadow_cpu)
                .before(bevy::asset::AssetEventSystems),
        )
        .add_systems(
            PostUpdate,
            shadow_updates::prepare_parallel_model_draws
                .after(shadow_updates::prepare_parallel_shadow_cpu)
                .after(shadow_updates::collect_particle_casters),
        )
        .add_systems(
            PostUpdate,
            shadow_updates::collect_particle_casters
                .after(crate::rendering::bevy_backend::camera_scene::simulate_effects),
        )
        .add_systems(
            PostUpdate,
            super::world_instances::upload_world_matrices
                .before(shadow_updates::prepare_parallel_world_draws)
                .before(local_shadow_updates::publish_local_shadow_draws),
        )
        .add_systems(
            PostUpdate,
            shadow_updates::commit_shadow_buffer_writes
                .after(shadow_updates::prepare_parallel_world_draws)
                .after(local_shadow_updates::publish_local_shadow_draws)
                .before(shadow_updates::publish_parallel_shadow_frame)
                .before(super::fog_lights::publish)
                .before(bevy::asset::AssetEventSystems),
        )
        .add_systems(
            PostUpdate,
            shadow_updates::publish_parallel_shadow_frame
                .after(shadow_updates::prepare_parallel_world_draws)
                .after(shadow_updates::prepare_parallel_model_draws)
                .after(publish_initial_whole_view_depth),
        )
        .add_systems(
            PostUpdate,
            shadow_updates::prepare_screen_shadow_frame
                .after(shadow_updates::publish_parallel_shadow_frame)
                .before(bevy::asset::AssetEventSystems),
        )
        .add_systems(
            PostUpdate,
            local_shadow_updates::prepare_local_shadow_cpu
                .after(cull_small_local_lights)
                .after(shadow_updates::collect_model_casters)
                .after(shadow_updates::collect_particle_casters)
                .before(bevy::asset::AssetEventSystems),
        )
        .add_systems(
            PostUpdate,
            local_shadow_updates::publish_local_shadow_draws
                .after(local_shadow_updates::prepare_local_shadow_cpu)
                .after(shadow_updates::collect_particle_casters)
                .before(bevy::asset::AssetEventSystems),
        )
        .add_systems(
            PostUpdate,
            (
                finish_streaming_diagnostics,
                collision_report,
                super::load_timing::track_streaming,
                super::load_timing::level_ready,
            )
                .chain()
                .after(VisibilitySystems::CheckVisibility)
                .after(super::fog_scene::publish_fog_frame)
                .after(shadow_updates::publish_parallel_shadow_frame),
        )
        .add_systems(
            PostUpdate,
            super::fog_scene::publish_fog_frame
                .after(game_clock_runtime::ClockSystems::PublishView)
                .after(bevy::camera::CameraUpdateSystems)
                .after(bevy::transform::TransformSystems::Propagate),
        )
        // It reads the catalog setup takes for the texture worker.
        .add_systems(Startup, super::area_lights::load.before(super::setup))
        .add_systems(
            PostUpdate,
            super::fog_lights::publish
                .after(local_shadow_updates::publish_local_shadow_draws)
                .after(cull_small_local_lights),
        )
        .add_systems(
            PostUpdate,
            super::display_scene::publish_display_frame
                .after(game_clock_runtime::ClockSystems::PublishView)
                .after(bevy::transform::TransformSystems::Propagate),
        )
        .add_systems(
            PostUpdate,
            super::vegetation_wind::update_vegetation_wind
                .after(game_clock_runtime::ClockSystems::PublishView),
        )
        .init_resource::<super::vegetation_wind::VegetationWindWords>()
        .add_systems(
            PostUpdate,
            super::vegetation_wind::upload_vegetation_wind
                .after(super::vegetation_wind::update_vegetation_wind)
                .before(bevy::asset::AssetEventSystems),
        )
        .add_systems(
            PostUpdate,
            super::water_scene::publish_water_frame
                // The ocean cull consumes this frame's ordinary query descriptor.
                .after(super::visibility_queries::stream_visible_models)
                .after(game_clock_runtime::ClockSystems::PublishView)
                .after(bevy::camera::CameraUpdateSystems)
                .after(bevy::transform::TransformSystems::Propagate),
        )
        .add_systems(Update, stream_visible_textures)
        .add_systems(
            PostUpdate,
            (
                super::particle_view::publish_reference_frames,
                super::particle_view::advance_view_effects,
            )
                .chain()
                .after(super::model_motion::publish_model_poses)
                .after(super::usable_effects::publish)
                .after(game_clock_runtime::ClockSystems::PublishView)
                .before(bevy::camera::CameraUpdateSystems)
                .before(bevy::transform::TransformSystems::Propagate),
        )
        .add_systems(
            PostUpdate,
            super::particle_view::publish
                .after(super::water_scene::publish_water_frame)
                .after(super::usable_effects::publish)
                // Reads no entities: its order after render poses needs no sync
                // point (an exclusive barrier there waits for shadow preparation).
                .after_ignore_deferred(super::world_models::publish_render_poses)
                .after(super::visibility_queries::stream_visible_models),
        )
        .add_systems(
            PostUpdate,
            super::dark_vision::publish_surfaces
                .after(bevy::camera::visibility::VisibilitySystems::CheckVisibility),
        )
        .add_systems(
            PostUpdate,
            // Reads resources only: its predecessors' deferred commands need
            // no sync point here (a shared exclusive barrier held it until the
            // shadow CPU frame finished).
            crate::rendering::bevy_backend::camera_scene::simulate_effects
                .after_ignore_deferred(super::particle_view::publish)
                .after_ignore_deferred(super::model_motion::publish_model_poses)
                .after_ignore_deferred(super::fog_scene::publish_fog_frame)
                .after_ignore_deferred(super::water_scene::publish_water_frame)
                .after_ignore_deferred(super::usable_effects::publish),
        )
        .add_systems(
            PostUpdate,
            // The condition stays on publish only: a conditioned ApplyDeferred
            // is not an explicit sync point, so Bevy would add a second one.
            // Bevy starts other ready systems ahead of a waiting exclusive one,
            // so the sync also precedes the long world shadow draw preparation.
            (
                super::fx_lights::publish.run_if(super::loading_screen::scene_published),
                bevy::ecs::schedule::ApplyDeferred,
            )
                .chain()
                .after(crate::rendering::bevy_backend::camera_scene::simulate_effects)
                .before(cull_small_local_lights)
                .before(shadow_updates::prepare_parallel_world_draws),
        )
        .add_systems(
            PostUpdate,
            gameplay_system(super::fx_gameplay::consume_after_simulation)
                .after(crate::rendering::bevy_backend::camera_scene::simulate_effects)
                .run_if(super::pause_menu::game_not_paused)
                .run_if(super::loading_screen::is_playing),
        )
        .insert_non_send(super::pause_menu::PauseMenu::default())
        .add_systems(
            Update,
            super::pause_menu::update_pause_menu.before(camera_controls),
        )
        .add_systems(Startup, || {
            crate::loading::gate(super::pause_menu::PAUSE_GATE)
        })
        .add_systems(
            Update,
            super::pause_fx::update_pause_screen_fx
                .after(super::pause_menu::update_pause_menu)
                .after(gameplay_system(super::power_wheel::after_player))
                .run_if(resource_exists::<super::pause_fx::PauseScreenFx>),
        );
    bevy::asset::load_internal_asset!(
        app,
        PROBE_SHADER_HANDLE,
        "../../assets/shaders/dh2_probe.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        PROBE_PREPASS_SHADER_HANDLE,
        "../../assets/shaders/dh2_probe_prepass.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        INDIRECT_SHADER_HANDLE,
        "../../assets/shaders/dh2_indirect.wgsl",
        crate::rendering::bevy_backend::probe_weights::indirect_shader
    );
    bevy::asset::load_internal_asset!(
        app,
        super::state::REFLECTION_SHADER_HANDLE,
        "../../assets/shaders/dh2_reflection.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        super::state::PARTICLE_SURFACE_SHADER_HANDLE,
        "../../assets/shaders/dh2_particle_surface.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        SKY_SHADER_HANDLE,
        "../../assets/shaders/dh2_sky.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        FILLING_SHADER_HANDLE,
        "../../assets/shaders/dh2_filling.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        VISTA_SHADER_HANDLE,
        "../../assets/shaders/dh2_vista.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        SURFACE_SHADER_HANDLE,
        "../../assets/shaders/dh2_surface.wgsl",
        Shader::from_wgsl
    );
    bevy::asset::load_internal_asset!(
        app,
        DECAL_SHADER_HANDLE,
        "../../assets/shaders/dh2_decal.wgsl",
        Shader::from_wgsl
    );
    shadow_sampling::register_shaders(&mut app);
    crate::rendering::bevy_backend::vegetation_wind::register_shaders(&mut app);
    app.add_systems(
        PostUpdate,
        (
            sync_shadow_target::<ProbeExtension>,
            sync_shadow_target::<DecalExtension>,
        )
            .after(bevy::asset::AssetEventSystems)
            .after(shadow_updates::publish_parallel_shadow_frame),
    );
    let prepared_images = PreparedImageMailbox::default();
    if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
        render_app.insert_resource(prepared_images.clone());
        render_app.add_systems(
            Render,
            report_prepared_diffuse_images.after(RenderSystems::PrepareAssets),
        );
        app.insert_resource(prepared_images);
    }
    if crate::env_is!("DH2_DEBUG_QUALITY_RESIDENCY", "1") {
        app.add_systems(
            PostUpdate,
            super::resource_diagnostics::observe_quality
                .after(super::fog_scene::publish_fog_frame)
                .after(shadow_updates::publish_parallel_shadow_frame)
                .after(local_shadow_updates::publish_local_shadow_draws)
                .run_if(super::loading_screen::is_playing),
        );
    } else if crate::env_is!("DH2_DEBUG_RESIZE_RESIDENCY", "1") {
        app.add_systems(
            PostUpdate,
            super::resource_diagnostics::observe_resize.run_if(super::loading_screen::is_playing),
        );
    }
    app.add_systems(First, super::shadow_preparation::refresh_shadow_settings);
    super::loading_screen::install(
        &mut app,
        loading_schedules,
        catalog,
        level,
        base_for_loading,
    )?;
    if crate::env_present!("DH2_SHADER_PREPARE") {
        app.add_systems(Update, finish_shader_preparation);
    }
    super::load_timing::mark("app built");
    Ok(super::offscreen_runtime::Runtime::new(
        app,
        _audio_session,
        _catalog_session,
    ))
}

/// Original numeric quality -> the installed declaration's selected row.
/// Never substitutes an extracted capture or an arbitrary quality profile.
pub(super) fn load_installed_shadow_quality(
    catalog: &archive::Catalog,
    preset: u32,
) -> Result<Option<entities::ShadowQualitySettings>, String> {
    entities::shadow_quality_settings_for_preset(&read_installed_visuals(catalog)?, preset)
}

pub(super) fn read_installed_visuals(catalog: &archive::Catalog) -> Result<String, String> {
    let candidates = catalog.paths_containing("menusectionoptionvisuals");
    if candidates.len() != 1 {
        return Err(format!(
            "expected one installed visuals declaration, found {}",
            candidates.len()
        ));
    }
    let resource = &candidates[0];
    let bytes = catalog
        .read(resource)
        .map_err(|e| e.to_string())?
        .ok_or_else(|| format!("indexed visuals declaration vanished: {resource}"))?;
    String::from_utf8(bytes).map_err(|e| e.to_string())
}

pub fn main() {
    // `--import-saves [folder]` imports saves and exits.
    let args: Vec<String> = env::args().collect();
    if let Some(i) = args.iter().position(|a| a == "--import-saves") {
        crate::platform::game_folder::import_saves(args.get(i + 1).map(PathBuf::from));
        return;
    }
    crate::platform::client_diagnostics::initialize();
    if let Err(error) = run() {
        crate::platform::client_diagnostics::record(&format!("Game client error: {error}"));
        eprintln!("Game client error: {error}");
        std::process::exit(1);
    }
    crate::platform::client_diagnostics::record("Game client exited normally");
}

/// Run the production loading path as an offline shader preparation job.
///
/// The preparation executable shares the real app builder and loading
/// schedules with the game. It differs only in its host mode and in the
/// renderer admission flag that permits the preparation job to write missing
/// records while it walks the loading and warmup paths.
pub fn prepare_shaders() {
    if let Err(error) = prepare_shaders_inner() {
        eprintln!("Shader preparation failed: {error}");
        std::process::exit(1);
    }
}

fn prepare_shaders_inner() -> Result<(), Box<dyn std::error::Error>> {
    env::set_var("DH2_SHADER_PREPARE", "1");
    env::set_var("DH2_BENCHMARK_OFFSCREEN", "1");
    env::set_var("WGPU_BACKEND", "dx12");
    if env::var_os("DH2_BENCHMARK_SECONDS").is_none() {
        env::set_var("DH2_BENCHMARK_SECONDS", "3");
    }
    if env::var_os("DH2_BENCHMARK_WARMUP_SECONDS").is_none() {
        env::set_var("DH2_BENCHMARK_WARMUP_SECONDS", "0");
    }
    if env::var_os("DH2_BENCHMARK_FRAMES").is_none() {
        env::set_var("DH2_BENCHMARK_FRAMES", "0,1");
    }
    let Some(base) = crate::platform::game_folder::game_base_or_ask()? else {
        return Err("shader preparation requires an installed game base".into());
    };
    let requested_level = env::var("DH2_SHADER_PREPARE_LEVEL").ok();
    let size = env::var("DH2_BENCHMARK_SIZE").unwrap_or_else(|_| "1920x1080".to_owned());
    let (width, height) = size
        .split_once('x')
        .ok_or("DH2_BENCHMARK_SIZE must be WIDTHxHEIGHT")?;
    let extent = UVec2::new(width.parse()?, height.parse()?);
    if extent.min_element() == 0 {
        return Err("shader preparation dimensions must be positive".into());
    }
    let catalog = crate::archive::Catalog::shared(&base)?;
    let mut levels = requested_level.into_iter().collect::<Vec<_>>();
    if levels.is_empty() {
        levels = catalog.paths_with_suffix(".bwm");
    }
    if levels.is_empty() {
        levels.push(crate::assets::level::DEFAULT_LEVEL.to_owned());
    }
    let child = crate::env_present!("DH2_SHADER_PREPARE_CHILD");
    if !child && std::env::var_os("DH2_SHADER_PREPARE_LEVEL").is_none() {
        let executable = std::env::current_exe()?;
        for mode in ["dwao", "hbao"] {
            for level in &levels {
                let status = std::process::Command::new(&executable)
                    .env("DH2_SHADER_PREPARE_CHILD", "1")
                    .env("DH2_SHADER_PREPARE_LEVEL", level)
                    .env("DH2_SHADER_PREPARE_MODE", mode)
                    .status()?;
                if !status.success() {
                    return Err(format!(
                        "shader preparation child failed for {mode}/{level} with {status}"
                    )
                    .into());
                }
            }
        }
        return Ok(());
    }
    let modes = std::env::var("DH2_SHADER_PREPARE_MODE")
        .map(|mode| vec![mode])
        .unwrap_or_else(|_| vec!["dwao".to_owned(), "hbao".to_owned()]);
    let config_path = std::env::var_os("DH2_HOST_CONFIG_PATH");
    let config_root =
        std::env::temp_dir().join(format!("dh2-shader-preparation-{}", std::process::id()));
    std::fs::create_dir_all(&config_root)?;
    for name in modes {
        let hbao = i32::from(name == "hbao");
        let config = config_root.join(format!("{name}.cfg"));
        std::fs::write(&config, format!("r_hbao \"{hbao}\"\nr_skipSSAO \"0\"\n"))?;
        env::set_var("DH2_HOST_CONFIG_PATH", &config);
        for level in &levels {
            info!("offline shader preparation: mode={name} level={level}");
            let mut runtime = build(
                base.clone(),
                level.clone(),
                HostMode::Offscreen {
                    extent,
                    pipelined: true,
                },
            )?;
            while runtime.app.plugins_state() == bevy::app::PluginsState::Adding {
                bevy::tasks::tick_global_task_pools_on_main_thread();
                std::thread::yield_now();
            }
            runtime.app.finish();
            runtime.app.cleanup();
            let mut level_failed = false;
            loop {
                match runtime.step().map_err(std::io::Error::other)? {
                    None => {}
                    Some(bevy::app::AppExit::Success) => break,
                    Some(bevy::app::AppExit::Error(code)) => {
                        error!(
                            "offline shader preparation skipped level after runtime load error: mode={name} level={level} code={code}"
                        );
                        level_failed = true;
                        break;
                    }
                }
            }
            if level_failed {
                continue;
            }
        }
    }
    if let Some(path) = config_path {
        env::set_var("DH2_HOST_CONFIG_PATH", path);
    } else {
        env::remove_var("DH2_HOST_CONFIG_PATH");
    }
    let _ = std::fs::remove_dir_all(config_root);
    Ok(())
}
