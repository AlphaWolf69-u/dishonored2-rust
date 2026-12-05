//! Performance.
use bevy::prelude::*;

use super::{
    frame_profile, local_light_kind_index, view_to_game, AppExit, BenchmarkSeconds,
    FrameRateOverlay, LocalLightCull, LocalLightCullStats, MeshTag, SceneRenderQueue,
    StreamingDiagnostics, VisibilityElapsedTiming, LOCAL_LIGHT_MIN_AREA_PIXELS,
};

pub(super) fn bootstrap_overlay(commands: Commands) {
    spawn_overlay(&mut super::setup_commands::SetupCommands::Direct(commands));
}

/// The host's performance overlay shares the session lifetime of its font.
pub(super) fn spawn_overlay(commands: &mut super::setup_commands::SetupCommands) {
    commands
        .spawn((
            Node {
                position_type: PositionType::Absolute,
                top: px(12),
                left: px(12),
                padding: UiRect::all(px(8)),
                flex_direction: FlexDirection::Column,
                ..default()
            },
            BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.7)),
            ZIndex(100),
            super::state::GameplayOverlay,
            Visibility::Hidden,
        ))
        .with_children(|parent| {
            parent.spawn((
                Text::new("FPS: measuring\nRAM: measuring"),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                FrameRateOverlay,
            ));
            parent.spawn((
                Text::new("Game XYZ: loading"),
                TextFont {
                    font_size: FontSize::Px(18.0),
                    ..default()
                },
                TextColor(Color::WHITE),
                super::CoordinateOverlay,
            ));
        });
}

// Run after Bevy's visibility pass to distinguish Tome decisions from Bevy
// culling and texture upload state. ViewVisibility includes any camera/light
// view; this count is not a GPU draw count.
pub(super) fn finish_streaming_diagnostics(
    mut diagnostics: ResMut<StreamingDiagnostics>,
    render_diagnostics: Option<Res<bevy::diagnostic::DiagnosticsStore>>,
    mut light_culling: ResMut<LocalLightCullStats>,
    scene: Res<SceneRenderQueue>,
    meshes: Query<&ViewVisibility, With<MeshTag>>,
    local_lights: Query<(Entity, &ViewVisibility, &LocalLightCull, &Visibility)>,
    _frame: Res<bevy::diagnostic::FrameCount>,
    keys: Res<ButtonInput<KeyCode>>,
) {
    let mut render_metrics = render_diagnostics
        .as_deref()
        .into_iter()
        .flat_map(|store| store.iter())
        .filter(|diagnostic| {
            let path = diagnostic.path().as_str();
            path.starts_with("render/") || matches!(path, "fps" | "frame_time")
        })
        .filter_map(|diagnostic| {
            diagnostic
                .value()
                .map(|value| format!("{}={value:.3}{}", diagnostic.path(), diagnostic.suffix))
        })
        .collect::<Vec<_>>();
    render_metrics.sort_unstable();
    let render_metrics = if render_metrics.is_empty() {
        String::new()
    } else {
        format!("\nrender_diagnostics {}", render_metrics.join(" "))
    };
    light_culling.visible_by_kind = [0; 4];
    for (_, visibility, light, _) in &local_lights {
        if visibility.get() {
            if let Some(kind_index) = local_light_kind_index(light.kind) {
                light_culling.visible_by_kind[kind_index] += 1;
            }
        }
    }
    let identity_sample = format!(
        "light_source_class[static,dynamic]={:?} static_name_hash_matches={} static_id_culled={} zero_preset_rgb={} rgb_eligibility=unsupported identity_binding={} projection_bounds_unverified={} world_query_bound={} world_query_unverified={} world_query_error={:?} projection_binding={} sphere_path=initial_single_tome sphere_candidates={} sphere_culled={} sphere_unverified={} sphere_query_ms={:.3} sphere_error={:?}\n",
        light_culling.source_class_counts,
        light_culling.static_name_hash_matches,
        light_culling.static_id_culled,
        light_culling.zero_preset_rgb,
        if light_culling.static_id_binding_active {
            "compiled_map_declaration"
        } else {
            "unavailable"
        },
        light_culling.projection_bounds_unverified,
        light_culling.world_query_bound,
        light_culling.world_query_unverified,
        light_culling.world_query_error,
        if light_culling.world_query_depth_grid_bound {
            "query_depth_grid"
        } else {
            "no_depth"
        },
        light_culling.sphere_candidates,
        light_culling.sphere_culled,
        light_culling.sphere_unverified,
        light_culling.sphere_query_ns as f64 / 1_000_000.0,
        light_culling.sphere_error,
    );
    let sample = format!(
        "{}{identity_sample}\nbevy_any_view_visible={} entities={} local_lights_culled[proximity,clip,area]={}/{}/{}/{} proximity_unverified={} light_total_by_kind[point,half_point,spot,area]={:?} light_visible_by_kind[point,half_point,spot,area]={:?} cutoff_px={:.0} diffuse_resident={}/{} diffuse_pending={} diffuse_failed={} mip_upgrades={}{}\n",
        diagnostics.pending,
        meshes.iter().filter(|visible| visible.get()).count(),
        meshes.iter().count(),
        light_culling.proximity_culled,
        light_culling.clip_culled,
        light_culling.area_culled,
        light_culling.total,
        light_culling.proximity_unverified,
        light_culling.total_by_kind,
        light_culling.visible_by_kind,
        LOCAL_LIGHT_MIN_AREA_PIXELS,
        scene
            .diffuse_image_handles
            .iter()
            .filter(|handle| handle.is_some())
            .count(),
        scene.diffuse_image_handles.len(),
        scene
            .diffuse_image_pending
            .iter()
            .filter(|pending| pending.is_some())
            .count(),
        scene
            .diffuse_image_attempted
            .iter()
            .enumerate()
            .filter(|&(slot, attempted)| *attempted
                && scene.diffuse_image_handles[slot].is_none()
                && scene.diffuse_image_pending[slot].is_none())
            .count(),
        scene.diffuse_mip_upgrades,
        render_metrics,
    );
    diagnostics.record(sample, scene.active, keys.just_pressed(KeyCode::F8));
}

pub(super) struct CpuBenchmarkMetrics {
    samples: u64,
    totals: [u128; frame_profile::COUNT],
    maxima: [u64; frame_profile::COUNT],
    /// Measured frames over `SLOW_FRAME_MS`: (frame, ms, largest CPU
    /// phases). Kept in memory and printed after the window, so reporting
    /// adds no I/O to the measured frames.
    slow: Vec<(u64, f64, Vec<(usize, u64)>)>,
}

const SLOW_FRAME_MS: f64 = 40.0;

impl Default for CpuBenchmarkMetrics {
    fn default() -> Self {
        Self {
            samples: 0,
            totals: [0; frame_profile::COUNT],
            maxima: [0; frame_profile::COUNT],
            slow: Vec::new(),
        }
    }
}

fn benchmark_frame_window() -> Option<(u32, u32)> {
    static WINDOW: std::sync::OnceLock<Option<(u32, u32)>> = std::sync::OnceLock::new();
    *WINDOW.get_or_init(|| {
        let value = std::env::var("DH2_BENCHMARK_FRAMES").ok()?;
        let (warmup, measured) = value.split_once(',')?;
        Some((warmup.trim().parse().ok()?, measured.trim().parse().ok()?))
    })
}

pub(super) fn benchmark_frames(
    // Performance must include stalls; gameplay Time clamps deltas to 250 ms.
    time: Res<Time<bevy::time::Real>>,
    target: Option<Res<BenchmarkSeconds>>,
    models: Res<SceneRenderQueue>,
    camera: Query<(&bevy::prelude::Camera, &Transform), With<Camera3d>>,
    mut visibility_timing: Option<ResMut<VisibilityElapsedTiming>>,
    light_culling: Res<LocalLightCullStats>,
    mut elapsed: Local<f32>,
    mut measured: Local<(u64, f64)>,
    mut frame_times: Local<Vec<f64>>,
    render_diagnostics: Option<Res<bevy::diagnostic::DiagnosticsStore>>,
    mut render_metrics: Local<std::collections::BTreeMap<String, (u64, f64, f64)>>,
    cpu_profile: Option<Res<frame_profile::CpuFrameProfile>>,
    render_ready: (
        Res<super::shadow_pass::ShadowCaptureReadiness>,
        Res<super::shadow_pass::ShadowSceneFrame>,
        Option<Res<super::ParallelShadowOwner>>,
        Option<Res<super::local_shadow_updates::LocalShadowOwner>>,
        Res<super::shadow_pass::LocalShadowCompletion>,
        Res<super::ViewSettings>,
        Option<Res<super::physics_scene::PhysicsScene>>,
    ),
    mut readiness: Local<(f32, bool, Option<bevy::math::UVec2>, bool)>,
    mut cpu_metrics: Local<CpuBenchmarkMetrics>,
    (mut exit, mut commands, offscreen): (
        MessageWriter<AppExit>,
        Commands,
        Option<Res<super::offscreen_runtime::Target>>,
    ),
) {
    let Some(target) = target else {
        return;
    };
    // Async compilation must not produce an apparent speedup by omitting the
    // forward depth or either native shadow owner. Warm up complete rendering.
    let (forward, directional, sun, local, local_done, view_settings, _physics) = render_ready;
    if let Err(error) = &view_settings.0 {
        eprintln!("BENCHMARK INVALID: view settings unavailable: {error}; no FPS result");
        exit.write(AppExit::error());
        return;
    }
    let ready = forward.0.load(std::sync::atomic::Ordering::Acquire) >= 30
        && (sun.is_none()
            || matches!(
                directional.state,
                super::shadow_pass::ShadowSceneState::Ready { .. }
            ))
        && (local.is_none() || local_done.0.lock().is_ok_and(|done| done.is_some()));
    // The initial gate prevents measuring an incompletely prepared renderer.
    // Once gameplay measurement has started, later readiness transitions are
    // real costs from the active loadout (for example weapon shader admission)
    // and must remain in the moving workload instead of resetting the window.
    if !ready && !readiness.3 {
        readiness.0 += time.delta_secs();
        *elapsed = 0.0;
        *measured = (0, 0.0);
        frame_times.clear();
        render_metrics.clear();
        *cpu_metrics = CpuBenchmarkMetrics::default();
        if !readiness.1 {
            println!(
                "BENCHMARK waiting for compiled forward materials and completed native shadow owners"
            );
            readiness.1 = true;
        }
        if readiness.0 >= 300.0 {
            eprintln!(
                "BENCHMARK INVALID: rendering remained incomplete for 300 seconds; no FPS result"
            );
            exit.write(AppExit::error());
        }
        return;
    }
    if readiness.1 || !readiness.3 {
        println!(
            "BENCHMARK complete rendering ready after {:.2}s; starting warmup",
            readiness.0
        );
        readiness.1 = false;
        readiness.3 = true;
        commands.insert_resource(super::state::BenchmarkRunning);
    }
    // debug_: DH2_BENCHMARK_FRAMES=<warmup>,<measured> counts the warmup and
    // measured windows in frames instead of seconds. With the fixed game step
    // every run then simulates the same gameplay, whatever its frame rate.
    let frames = benchmark_frame_window();
    let (warmup_end, measure_end) = frames.map_or((target.1, target.0), |(warmup, measured)| {
        (warmup as f32, (warmup + measured) as f32)
    });
    let previous_elapsed = *elapsed;
    *elapsed += if frames.is_some() {
        1.0
    } else {
        time.delta_secs()
    };
    // DH2_BENCHMARK_SCREENSHOT=<png>: the first measured frame, for
    // comparing rendering before and after a change at a fixed view.
    if previous_elapsed < warmup_end && *elapsed >= warmup_end {
        bevy::render::renderer::reset_gpu_timeline();
        // Visibility timing likewise covers the measured frames, not loading.
        if let Some(timing) = visibility_timing.as_deref_mut() {
            *timing = VisibilityElapsedTiming::default();
        }
        // Count shader-buffer uploads of the measured frames only.
        if let Ok(mut uploads) = bevy::render::storage::SHADER_BUFFER_UPLOADS.lock() {
            *uploads = None;
        }
        if let Some(path) =
            std::env::var_os("DH2_BENCHMARK_SCREENSHOT").filter(|_| screenshot_delay() == 0.)
        {
            commands
                .spawn(offscreen.as_deref().map_or_else(
                    bevy::render::view::screenshot::Screenshot::primary_window,
                    |target| target.screenshot(),
                ))
                .observe(bevy::render::view::screenshot::save_to_disk(
                    std::path::PathBuf::from(path),
                ));
        }
    }
    // debug_: DH2_BENCHMARK_SCREENSHOT_DELAY=<seconds> into the measured frames.
    let delay = screenshot_delay();
    if delay > 0. && previous_elapsed < warmup_end + delay && *elapsed >= warmup_end + delay {
        if let Some(path) = std::env::var_os("DH2_BENCHMARK_SCREENSHOT") {
            commands
                .spawn(offscreen.as_deref().map_or_else(
                    bevy::render::view::screenshot::Screenshot::primary_window,
                    |target| target.screenshot(),
                ))
                .observe(bevy::render::view::screenshot::save_to_disk(
                    std::path::PathBuf::from(path),
                ));
        }
    }
    if previous_elapsed >= warmup_end {
        // A minimized or resized window renders a different pixel count;
        // its GPU times are not comparable with the requested view.
        let viewport = camera
            .iter()
            .next()
            .and_then(|(view, _)| view.physical_viewport_size());
        if let Some(viewport) = viewport {
            if *readiness.2.get_or_insert(viewport) != viewport {
                eprintln!(
                    "BENCHMARK INVALID: viewport changed from {:?} to {viewport:?} during measurement; no FPS result",
                    readiness.2.unwrap()
                );
                exit.write(AppExit::error());
                return;
            }
        }
        measured.0 += 1;
        measured.1 += time.delta_secs_f64();
        frame_times.push(time.delta_secs_f64() * 1000.0);
        if let Some(profile) = cpu_profile.as_ref() {
            let latest = profile.latest_ns();
            cpu_metrics.samples += 1;
            for (i, ns) in latest.into_iter().enumerate() {
                cpu_metrics.totals[i] += ns as u128;
                cpu_metrics.maxima[i] = cpu_metrics.maxima[i].max(ns);
            }
            let ms = time.delta_secs_f64() * 1000.0;
            if ms > SLOW_FRAME_MS {
                let mut top: Vec<(usize, u64)> = latest.into_iter().enumerate().collect();
                top.sort_unstable_by(|a, b| b.1.cmp(&a.1));
                top.truncate(6);
                let frame = measured.0;
                cpu_metrics.slow.push((frame, ms, top));
            }
        }
        if let Some(store) = render_diagnostics.as_deref() {
            for diagnostic in store.iter() {
                let path = diagnostic.path().as_str();
                if path.starts_with("render/")
                    && (path.ends_with("elapsed_gpu")
                        || path.ends_with("elapsed_cpu")
                        || path.ends_with("shader_invocations"))
                {
                    if let Some(value) = diagnostic.value().filter(|value| value.is_finite()) {
                        let metric = render_metrics
                            .entry(path.to_owned())
                            .or_insert((0, 0.0, 0.0));
                        metric.0 += 1;
                        metric.1 += value;
                        metric.2 = metric.2.max(value);
                    }
                }
            }
        }
    }
    if *elapsed >= measure_end {
        if let Some((view, transform)) = camera.iter().next() {
            println!(
                "BENCHMARK_INPUT viewport={:?} direction_game_xyz={:?} up_game_xyz={:?}",
                view.physical_viewport_size().map(|size| [size.x, size.y]),
                view_to_game(transform.forward().as_vec3()),
                view_to_game(transform.up().as_vec3())
            );
        }
        for (frame, ms, top) in &cpu_metrics.slow {
            println!(
                "BENCHMARK_SLOW_FRAME frame={frame} ms={ms:.1} top={}",
                top.iter()
                    .map(|(i, ns)| format!("{}:{:.2}", frame_profile::LABELS[*i], *ns as f64 / 1e6))
                    .collect::<Vec<_>>()
                    .join(",")
            );
        }
        for (i, label) in frame_profile::LABELS
            .iter()
            .enumerate()
            .filter(|_| cpu_metrics.samples > 0)
        {
            println!(
                "BENCHMARK_CPU phase={} samples={} avg_ms={:.3} max_ms={:.3}",
                label,
                cpu_metrics.samples,
                cpu_metrics.totals[i] as f64 / cpu_metrics.samples as f64 / 1_000_000.0,
                cpu_metrics.maxima[i] as f64 / 1_000_000.0
            );
        }
        let (samples, average_ms, max_ms) = visibility_timing
            .as_ref()
            .map(|timing| {
                (
                    timing.samples,
                    timing.total_ns as f64 / timing.samples.max(1) as f64 / 1_000_000.0,
                    timing.max_ns as f64 / 1_000_000.0,
                )
            })
            .unwrap_or_default();
        println!(
            "BENCHMARK frames={} measured_seconds={:.2} fps={:.1} visible={}/{} local_lights_culled[proximity,clip,area]={}/{}/{}/{} proximity_unverified={} light_total_by_kind[point,half_point,spot,area]={:?} light_visible_by_kind[point,half_point,spot,area]={:?} cutoff_px={:.0} diffuse_resident={}/{} mip_upgrades={} camera_game_xyz={:?} visibility_elapsed_samples={} visibility_elapsed_avg_ms={:.3} visibility_elapsed_max_ms={:.3} query_avg_ms={:.3} mapping_avg_ms={:.3} update_avg_ms={:.3} static_id_culled={} identity_binding_active={} sphere_path=initial_single_tome sphere_candidates={} sphere_culled={} sphere_unverified={} sphere_query_ms={:.3} rgb_eligibility=unsupported zero_preset_rgb={}",
            measured.0,
            measured.1,
            measured.0 as f64 / measured.1.max(1e-6),
            models.active,
            models.instances.len(),
            light_culling.proximity_culled,
            light_culling.clip_culled,
            light_culling.area_culled,
            light_culling.total,
            light_culling.proximity_unverified,
            light_culling.total_by_kind,
            light_culling.visible_by_kind,
            LOCAL_LIGHT_MIN_AREA_PIXELS,
            models
                .diffuse_image_handles
                .iter()
                .filter(|handle| handle.is_some())
                .count(),
            models.diffuse_image_handles.len(),
            models.diffuse_mip_upgrades,
            camera
                .single()
                .ok()
                .map(|(_,transform)| view_to_game(transform.translation)),
            samples,
            average_ms,
            max_ms,
            visibility_timing
                .as_ref()
                .map_or(0.0, |timing| timing.query_ns as f64
                    / timing.samples.max(1) as f64
                    / 1_000_000.0),
            visibility_timing
                .as_ref()
                .map_or(0.0, |timing| timing.mapping_ns as f64
                    / timing.samples.max(1) as f64
                    / 1_000_000.0),
            visibility_timing
                .as_ref()
                .map_or(0.0, |timing| timing.update_ns as f64
                    / timing.samples.max(1) as f64
                    / 1_000_000.0),
            light_culling.static_id_culled,
            light_culling.static_id_binding_active,
            light_culling.sphere_candidates,
            light_culling.sphere_culled,
            light_culling.sphere_unverified,
            light_culling.sphere_query_ns as f64 / 1_000_000.0,
            light_culling.zero_preset_rgb,
        );
        let ordered_frame_times = frame_times.clone();
        frame_times.sort_unstable_by(f64::total_cmp);
        if !frame_times.is_empty() {
            let quantile =
                |q: f64| frame_times[((frame_times.len() - 1) as f64 * q).round() as usize];
            println!(
                "BENCHMARK frame_ms[p50,p95,p99,max]={:.3},{:.3},{:.3},{:.3} warmup_seconds={:.1}",
                quantile(0.5),
                quantile(0.95),
                quantile(0.99),
                quantile(1.0),
                target.1
            );
            // 2 ms buckets of the unsorted sequence, and how often a slow
            // frame follows a fast one: separates periodic from random spikes.
            let mut buckets = std::collections::BTreeMap::new();
            for time in &ordered_frame_times {
                *buckets.entry((*time / 2.0) as u32 * 2).or_insert(0u32) += 1;
            }
            let slow = quantile(0.5) * 1.5;
            let alternations = ordered_frame_times
                .windows(2)
                .filter(|pair| (pair[0] > slow) != (pair[1] > slow))
                .count();
            println!("BENCHMARK frame_ms_histogram={buckets:?} slow_threshold_ms={slow:.1} slow_frames={} slow_fast_transitions={alternations}",
                ordered_frame_times.iter().filter(|time| **time > slow).count());
        }
        // DH2_GPU_TIMELINE=1: GPU time after each render system, in submission order.
        if let Some((frames, rows)) = bevy::render::renderer::gpu_timeline_report() {
            let total: f64 = rows.iter().map(|row| row.1).sum();
            let gaps: f64 = rows
                .iter()
                .filter(|row| row.0.starts_with("(gap)"))
                .map(|row| row.1)
                .sum();
            println!(
                "BENCHMARK_GPU_TIMELINE busy_ms={:.3} gap_ms={gaps:.3}",
                total - gaps
            );
            let counts = &bevy::render::renderer::GPU_TIMELINE_COUNTS;
            println!("BENCHMARK_GPU_TIMELINE frames={frames} total_ms={total:.3} timestamps={} resolved={} collected={}",
                counts[0].load(std::sync::atomic::Ordering::Relaxed),
                counts[1].load(std::sync::atomic::Ordering::Relaxed),
                counts[2].load(std::sync::atomic::Ordering::Relaxed));
            for (name, ms) in rows.into_iter().take(50) {
                println!("BENCHMARK_GPU_TIMELINE ms={ms:.3} {name}");
            }
            if let Some(([p50, p99, max], worst)) = bevy::render::renderer::gpu_timeline_frames() {
                println!("BENCHMARK_GPU_FRAMES busy_ms[p50,p99,max]={p50:.3},{p99:.3},{max:.3}");
                for (name, ms) in worst.into_iter().take(8) {
                    println!("BENCHMARK_GPU_WORST_FRAME ms={ms:.3} {name}");
                }
            }
        }
        if let Ok(uploads) = bevy::render::storage::SHADER_BUFFER_UPLOADS.lock() {
            let mut rows: Vec<_> = uploads.iter().flatten().collect();
            rows.sort_by(|a, b| b.1 .1.cmp(&a.1 .1));
            let frames = measured.0.max(1) as f64;
            let total: u64 = rows.iter().map(|row| row.1 .1).sum();
            println!(
                "BENCHMARK_SHADER_BUFFERS bytes_per_frame={:.0}",
                total as f64 / frames
            );
            for ((size, reallocated), (count, bytes)) in rows.into_iter().take(20) {
                println!(
                    "BENCHMARK_SHADER_BUFFER size={size} reallocated={reallocated} uploads_per_frame={:.2} bytes_per_frame={:.0}",
                    *count as f64 / frames, *bytes as f64 / frames,
                );
            }
        }
        {
            use std::sync::atomic::Ordering::Relaxed;

            use crate::rendering::bevy_backend::shadow_pass as shadow;
            let frames = shadow::DIRECTIONAL_FRAMES.load(Relaxed).max(1) as f64;
            let layers = shadow::DIRECTIONAL_LAYERS.load(Relaxed).max(1) as f64;
            println!(
                "BENCHMARK_SHADOW directional submissions={} layers_per_submission={:.2} draws_per_submission={:.1} triangles_per_submission={:.0} draws_per_layer={:.1} triangles_per_layer={:.0}",
                frames as u64, layers / frames,
                shadow::DIRECTIONAL_DRAWS.load(Relaxed) as f64 / frames, shadow::DIRECTIONAL_TRIANGLES.load(Relaxed) as f64 / frames,
                shadow::DIRECTIONAL_DRAWS.load(Relaxed) as f64 / layers, shadow::DIRECTIONAL_TRIANGLES.load(Relaxed) as f64 / layers,
            );
            for (index, stats) in shadow::DIRECTIONAL_LAYER_STATS.iter().enumerate() {
                println!(
                    "BENCHMARK_SHADOW_LAYER {index} prepared_draws={:.1} restored_static_draws={:.1} cache_rewrites={}",
                    stats[0].load(Relaxed) as f64 / frames, stats[1].load(Relaxed) as f64 / frames, stats[2].load(Relaxed),
                );
            }
        }
        for (path, (samples, total, maximum)) in render_metrics.iter() {
            println!(
                "BENCHMARK_GPU {path} samples={samples} avg={:.3} max={maximum:.3}",
                total / *samples as f64
            );
        }
        exit.write(AppExit::Success);
    }
}

pub(super) fn show_frame_rate(
    time: Res<Time<bevy::time::Real>>,
    scene: Res<SceneRenderQueue>,
    mut window: Single<&mut Window>,
    mut overlays: Query<&mut Text, With<FrameRateOverlay>>,
    mut elapsed: Local<f32>,
    mut frames: Local<u32>,
) {
    *elapsed += time.delta_secs();
    *frames += 1;
    if *elapsed >= 1.0 {
        let fps = *frames as f32 / *elapsed;
        let frame_ms = *elapsed * 1000.0 / *frames as f32;
        let memory = crate::platform::process_memory::sample()
            .map(|usage| {
                let gib = 1024.0 * 1024.0 * 1024.0;
                format!(
                    "RAM {:.2} GiB | Private {:.2} GiB",
                    usage.resident_bytes as f64 / gib,
                    usage.private_bytes as f64 / gib,
                )
            })
            .unwrap_or_else(|| "RAM unavailable".into());
        window.title = format!(
            "Dishonored 2 Rust | {:.0} FPS | {} loaded",
            fps, scene.active
        );
        for mut overlay in &mut overlays {
            **overlay = format!("{fps:.0} FPS | {frame_ms:.1} ms\n{memory}");
        }
        *elapsed = 0.0;
        *frames = 0;
    }
}

fn screenshot_delay() -> f32 {
    static VALUE: std::sync::OnceLock<f32> = std::sync::OnceLock::new();
    *VALUE.get_or_init(|| {
        std::env::var("DH2_BENCHMARK_SCREENSHOT_DELAY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(0.)
    })
}
