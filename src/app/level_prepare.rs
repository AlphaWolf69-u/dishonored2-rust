//! Acquire the selected map through the installed resource owners.
//! Runs behind the loading screen; publishes a complete typed resource bundle.
use std::sync::Arc;

use bevy::prelude::*;

use super::{
    archive, entities, env, expanded_model_placements, game_settings, game_to_view, navigation,
    physworld, probe_lighting, render_light, shader_cache, shadow_target_dimensions, tome,
    BenchmarkSeconds, DirectionalLightShadowMap, Instant, NavigationWorld, PathBuf,
    PointLightShadowMap, ProgramCacheSource, SceneData, ShadowCasterWorld, SnapshotPath,
    StreamingDiagnostics, TomeWorld, ViewSettings,
};

/// Hold shape acquisition history until the published world retires.
#[derive(Resource)]
pub(super) struct ShapeHistoryScope(
    #[allow(dead_code)] std::sync::Arc<crate::physworld::source::ShapeHistoryLease>,
);

/// Keep static model history until preparation and renderer ownership stop.
#[derive(Resource)]
pub(super) struct ModelHistoryScope(
    #[allow(dead_code)] std::sync::Arc<crate::bmodel::ModelHistoryLease>,
);

/// Keep material history until preparation and renderer ownership stop.
#[derive(Resource)]
pub(super) struct MaterialHistoryScope(
    #[allow(dead_code)] std::sync::Arc<crate::material::MaterialHistoryLease>,
);

/// Blueprint construction credits outlive transient expansion descriptors.
#[derive(Resource)]
pub(super) struct BlueprintHistoryScope(
    #[allow(dead_code)] std::sync::Arc<entities::blueprint::HistoryLease>,
);

/// Keep skeletal acquisitions through preparation and render-world retirement.
#[derive(Resource)]
pub(super) struct SkeletalHistoryScope {
    _models: crate::bmd6::HistoryLease,
    _skeletons: crate::edge_skeleton::HistoryLease,
}
impl SkeletalHistoryScope {
    pub(super) fn new(catalog: &archive::Catalog) -> Self {
        Self {
            _models: crate::bmd6::HistoryLease::acquire(catalog.identity()),
            _skeletons: crate::edge_skeleton::HistoryLease::acquire(catalog.identity()),
        }
    }
}

#[derive(Resource)]
pub(super) struct PreparedPhysicsTexts(pub(crate) crate::assets::declaration_texts::PhysicsSeed);

/// The archived companions belong to this map, even when preparation fails.
#[derive(Resource)]
pub(super) struct LevelSourceReads {
    catalog: Arc<archive::Catalog>,
    level: crate::assets::level::LevelResources,
}

impl LevelSourceReads {
    pub(super) fn acquisition_source(&self) -> (&Arc<archive::Catalog>, &str) {
        (&self.catalog, &self.level.entities)
    }
}

impl Drop for LevelSourceReads {
    fn drop(&mut self) {
        let level = &self.level;
        let mut retired = 0;
        for path in [
            level.world.as_str(),
            level.entities.as_str(),
            level.tome.as_str(),
        ]
        .into_iter()
        .chain(level.physics.as_deref())
        .chain(level.probe_network.as_deref())
        {
            if let Some(kind) = self.catalog.kind(path) {
                retired += usize::from(
                    crate::loading::forget(self.catalog.identity(), kind, path).is_some(),
                );
            }
        }
        if std::env::var_os("DH2_DEBUG_LOAD_TIMING").is_some_and(|value| value == "1") {
            eprintln!(
                "LEVEL_SOURCE_HISTORY world={} retired={retired}",
                level.world
            );
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CancellationPoint {
    General,
    CollisionShapes,
    PlacedCollision,
    CollisionIndex,
}

pub(super) fn prepare_level(
    base: PathBuf,
    catalog: std::sync::Arc<archive::Catalog>,
    level: crate::assets::level::LevelResources,
    needs_initial_inventory: bool,
    benchmark_loadout: bool,
    initial_load: bool,
    cancelled: impl Fn(CancellationPoint) -> bool,
) -> Result<super::loading_screen::PreparedLevel, Box<dyn std::error::Error>> {
    if benchmark_loadout {
        eprintln!("BENCHMARK prepare_level entry needs_initial_inventory={needs_initial_inventory} benchmark_loadout={benchmark_loadout} initial_load={initial_load}");
    }
    // Host worker shutdown: stop between acquisition phases instead of
    // loading the remaining map after its presentation owner has closed.
    // The caller owns cancellation; resource readers and gameplay are unchanged.
    let check_at = |point| -> Result<(), std::io::Error> {
        if cancelled(point) {
            Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "level acquisition cancelled",
            ))
        } else {
            Ok(())
        }
    };
    let check_cancelled = || check_at(CancellationPoint::General);
    check_cancelled()?;
    let level_reads = LevelSourceReads {
        catalog: catalog.clone(),
        level,
    };
    let level = &level_reads.level;
    let path = PathBuf::from(&level.world);
    let mut app = super::loading_screen::PreparedLevel::default();
    let mut level_bodies = None;
    app.insert_resource(ModelHistoryScope(
        crate::bmodel::ModelHistoryLease::acquire(&catalog),
    ));
    app.insert_resource(MaterialHistoryScope(
        crate::material::MaterialHistoryLease::acquire(&catalog),
    ));
    app.insert_resource(SkeletalHistoryScope::new(&catalog));
    app.insert_resource(BlueprintHistoryScope(
        entities::blueprint::HistoryLease::acquire(catalog.identity()),
    ));
    let map = level
        .entities
        .trim_start_matches("maps/")
        .trim_end_matches(".entities");
    let language =
        crate::assets::lang::read_text_language(base.as_path()).map_err(std::io::Error::other)?;
    let list =
        crate::assets::map_resources::acquire_level_list(base.as_path(), &catalog, map, language)
            .map_err(std::io::Error::other)?;
    crate::loading::begin_level(list.clone(), &catalog);
    app.own_preload(catalog.clone());
    let persistent_heap = crate::platform::console::shared()
        .read()
        .cvars
        .int("com_usePersistentHeap")
        .ok_or("com_usePersistentHeap is not registered")?
        != 0;
    list.register_preload_headers(&catalog, map, persistent_heap)
        .map_err(std::io::Error::other)?;
    let faction_session =
        crate::gameplay::faction_registry::SessionFactionRegistry::acquire(&catalog)
            .map_err(std::io::Error::other)?;
    faction_session
        .begin_preparation(&catalog)
        .map_err(std::io::Error::other)?;
    let mut physics_texts = crate::assets::declaration_texts::PhysicsSeed::new(&catalog, language);
    let world = level
        .load_world(&catalog, || cancelled(CancellationPoint::General))
        .map_err(|error| format!("{}: {error}", path.display()))?;
    super::load_timing::mark("world mesh");
    check_cancelled()?;
    let character = super::player::character_name(super::pause_menu::debug_character());
    let (player_start, placed_models, entity_document) = match level.read_entities(&catalog)? {
        Some(bytes) => {
            let text = String::from_utf8_lossy(&bytes);
            let mut document =
                entities::parse(&text).map_err(|error| format!("entity parse: {error}"))?;
            let removed = entities::character_selection::prune(&catalog, &mut document, character)?;
            if !removed.is_empty() {
                println!("Character startup selection: character={character} removed={} entities={removed:?}", removed.len());
            }
            (
                entities::player_start(&document),
                entities::render_placements(&document),
                Some(document),
            )
        }
        None => (None, Vec::new(), None),
    };
    let loadout = if !needs_initial_inventory {
        None
    } else {
        crate::assets::inventory_item::default_loadout_definition(&catalog, character)?
    };
    // The existing UI worker owns these concrete game-logic state backends;
    // register only those implementations, then use the authored transition matrix.
    if let Some(document) = entity_document.as_ref() {
        let declaration = crate::gameplay::game_logic::Declaration::load(&catalog, document)
            .map_err(std::io::Error::other)?;
        let mut logic = crate::gameplay::game_logic::GameLogic::new(declaration);
        use crate::gameplay::game_logic::StateId;
        for state in [
            StateId::MAP_TRANSITION,
            StateId::INGAME,
            StateId::PAUSE,
            StateId::READ_NOTE,
            StateId::JOURNAL,
        ] {
            if logic.declaration.states[state.0 as usize].is_some() {
                logic.register(state).map_err(std::io::Error::other)?;
            }
        }
        logic
            .begin_map_transition()
            .map_err(std::io::Error::other)?;
        app.insert_resource(logic);
    }
    app.insert_resource(super::readable_movie::ReadableRequests::default());
    app.insert_resource(
        crate::assets::inventory_item::PickableSourceLease::for_catalog(&catalog)
            .map_err(std::io::Error::other)?,
    );
    let mut interactions = match entity_document.as_ref() {
        Some(document) => Some(
            super::interactions::Interactions::load(catalog.clone(), document, character).map_err(
                |error| std::io::Error::other(format!("level interaction resources: {error}")),
            )?,
        ),
        None => None,
    };
    let limits = if let Some(interactions) = interactions.as_ref() {
        Some(interactions.limits())
    } else {
        match crate::assets::inventory_item::ReadableLimits::load(&catalog, character) {
            Ok(limits) => Some(std::sync::Arc::new(limits)),
            Err(error) => {
                eprintln!("Inventory collection unavailable: {error}");
                None
            }
        }
    };
    if needs_initial_inventory && limits.is_none() {
        return Err("initial inventory requires the character's actual item collection".into());
    }
    if benchmark_loadout {
        eprintln!(
            "BENCHMARK prepare_level inventory_limits={} loadout_present={}",
            limits.is_some(),
            loadout.is_some()
        );
    }
    let initial_inventory =
        if let Some(limits) = limits.as_ref().filter(|_| needs_initial_inventory) {
            let catalog = catalog.as_ref();
            let mut declarations = limits.acquire_items(catalog)?;
            let sources = crate::assets::inventory_item::PickableSourceLease::for_catalog(catalog)?;
            for (path, _) in loadout.iter().flat_map(|loadout| loadout.assignments()) {
                if !declarations
                    .iter()
                    .any(|(item, _)| item.path.eq_ignore_ascii_case(path))
                {
                    let item = sources
                        .0
                        .lock()
                        .map_err(|_| "inventory source owner is poisoned")?
                        .acquire(catalog, path)?;
                    declarations.push((item, limits.maximum(path)));
                }
            }
            // The moving benchmark must exercise the same authored implemented
            // entries present in the validated all-ammo captures. Acquire them
            // through the normal source owner so their declaration leases and
            // unload boundary remain identical to ordinary inventory resources.
            if benchmark_loadout {
                for path in [
                    "models/items/spyglass/spyglass.inventoryitem",
                    "models/powers/blink/blink.inventoryitem",
                ] {
                    if declarations
                        .iter()
                        .any(|(item, _)| item.path.eq_ignore_ascii_case(path))
                    {
                        continue;
                    }
                    match sources
                        .0
                        .lock()
                        .map_err(|_| "inventory source owner is poisoned")?
                        .acquire(catalog, path)
                    {
                        Ok(item) => {
                            eprintln!("BENCHMARK inventory declaration admitted path={path}");
                            declarations.push((item, limits.maximum(path).max(1)));
                        }
                        Err(error) => eprintln!(
                            "BENCHMARK inventory declaration failed path={path} error={error}"
                        ),
                    }
                }
            }
            super::interaction_focus::InitialInventory {
                items: Some(Vec::new()),
                declarations: Some(declarations),
                loadout,
            }
        } else {
            super::interaction_focus::InitialInventory::default()
        };
    println!(
        "Viewing {} meshes and {} objects from {}",
        world.meshes.len(),
        world.objects.len(),
        path.display()
    );
    if let Some(start) = player_start {
        println!("Player start: {:?}", start.position);
    }
    println!(
        "Opened {} indexed assets from {}",
        catalog.len(),
        base.display()
    );
    // The original compiled programs live beside the archives in shaderCache,
    // not necessarily in generated/renderprogs2/*.vbin archive entries.
    let program_cache = shader_cache::ProgramLibrary::open(
        base.as_path(),
        shader_cache::ShaderCacheBackend::Pc,
        &catalog,
    );
    match &program_cache {
        Ok(library) => println!(
            "Installed program cache: {} programs, {} stage records, {} shared names, {} parameter declarations (data streams/definitions lazy)",
            library.cache.programs.len(),
            library.cache.stages.len(),
            library.cache.names.len(),
            library.parameter_kinds.len()
        ),
        Err(error) => eprintln!("Program cache unavailable: {error}"),
    }
    super::load_timing::mark("program cache");
    check_cancelled()?;
    // Resolve the user's ORIGINAL quality cvar and the installed declaration
    // once. No per-frame filesystem/catalog scans and no copied capture values.
    let shadow_settings = game_settings::read_shadow_settings();
    let rewrite_shadow_settings =
        crate::platform::rewrite_settings::RewriteShadowSettings::from_environment()?;
    println!(
        "Sun shadow caster minimum: {} m (0 restores authored game ranges)",
        rewrite_shadow_settings.minimum_sun_caster_extent
    );
    let shadow_depth_bias_clamp = shadow_settings
        .as_ref()
        .ok()
        .map(|(_, settings)| settings.depth_bias_clamp);
    let shadow_sort_ccw = shadow_settings
        .as_ref()
        .ok()
        .map(|(_, settings)| settings.sort_shadows_ccw);
    let mut shadow_cascade_controls = shadow_settings
        .as_ref()
        .ok()
        .map(|(_, settings)| settings.cascade_controls);
    let mut shadow_cascade_fars = shadow_settings
        .as_ref()
        .ok()
        .and_then(|(_, settings)| settings.cascade_fars);
    let (shadow_quality_preset, shadow_quality, shadow_target_dimensions) = match shadow_settings {
        Ok((
            config_path,
            game_settings::ShadowSettings {
                quality_preset: Some(preset),
                parallel_slice_size,
                depth_bias_clamp,
                ..
            },
        )) => {
            let mut settings = super::launch::load_installed_shadow_quality(&catalog, preset)
                .map_err(std::io::Error::other)?;
            if let Some(quality) = settings.as_mut() {
                game_settings::shadow_quality_settings(
                    &crate::platform::console::shared().cvar_text(),
                    quality,
                )
                .map_err(std::io::Error::other)?;
            }
            let target = settings
                .as_ref()
                .map(|quality| shadow_target_dimensions(parallel_slice_size, quality))
                .transpose()
                .map_err(std::io::Error::other)?;
            println!(
                "Shadow quality from {}: preset={preset}, slice_size={parallel_slice_size}, depth_bias_clamp={depth_bias_clamp}, settings={settings:?}, target={target:?}",
                config_path.display()
            );
            (Some(preset), settings, target)
        }
        Err(error) => {
            eprintln!("Shadow quality unavailable: {error}");
            (None, None, None)
        }
        Ok(_) => {
            eprintln!("Shadow quality unavailable: original config has no quality preset");
            (None, None, None)
        }
    };
    if let Some(quality) = &shadow_quality {
        if let (Some(controls), Some(partial)) = (
            &mut shadow_cascade_controls,
            quality.parallel_partial_dynamic_update,
        ) {
            controls.partial_dynamic_update = partial;
        }
        shadow_cascade_fars.get_or_insert(quality.cascade_fars);
    }
    let view_settings = super::launch::read_installed_visuals(&catalog).and_then(|visuals| {
        game_settings::read_view_settings_with_visuals(&visuals).map(|(_, settings)| settings)
    });
    println!("View distance settings: {view_settings:?}");
    let far_shadow_bounds = entity_document
        .as_ref()
        .map(entities::world_far_shadow_bounds)
        .transpose()
        .map_err(std::io::Error::other)?
        .flatten();
    let mut light_source_reads = 0usize;
    let mut light_source_bytes = 0usize;
    let reuse_light_sources = !catalog.has_overlays();
    let placed_lights = entity_document
        .as_ref()
        .map(|document| {
            entities::placed_lights_from_sources(
                document,
                |resource| {
                    let bytes = catalog.read(resource).map_err(|error| error.to_string())?;
                    light_source_reads += 1;
                    light_source_bytes += bytes.as_ref().map_or(0, Vec::len);
                    Ok(bytes
                        .map(|bytes| crate::assets::declaration_texts::adopt_utf8(bytes, "light")))
                },
                reuse_light_sources,
            )
        })
        .transpose()?
        .unwrap_or_default();
    if crate::env_is!("DH2_DEBUG_LOAD_TIMING", "1") {
        eprintln!("LIGHT_SOURCE_PREPARATION reads={light_source_reads} source_bytes={light_source_bytes} lights={} signature={}",
            placed_lights.len(), blake3::hash(format!("{placed_lights:?}").as_bytes()));
    }
    let world_environment = entity_document
        .as_ref()
        .and_then(entities::world_environment);
    let environment_data = world_environment
        .as_deref()
        .map(|environment| entities::load_world_environment(&catalog, environment))
        .transpose()?
        .flatten();
    let (environment_lighting, environment_render_parameters, environment_blend_duration) =
        environment_data
            .map(|(lighting, parameters, duration)| (Some(lighting), Some(parameters), duration))
            .unwrap_or((None, None, 1.0));
    let mut shape_sources = crate::physworld::source::ShapeSources::new(&catalog);
    app.insert_resource(ShapeHistoryScope(shape_sources.history_lease()));
    let (area_environments, environment_volumes) = match entity_document.as_ref() {
        Some(document) => {
            let separate = catalog.has_overlays();
            if separate {
                let areas = crate::rendering::environment::load_area_environments_with_sources(
                    document,
                    &catalog,
                    &mut shape_sources,
                )
                .map_err(std::io::Error::other)?;
                let volumes =
                    crate::rendering::environment::load_environment_volumes(document, &catalog)
                        .map_err(std::io::Error::other)?;
                crate::rendering::environment::prepare_volume_owners(
                    volumes,
                    &catalog,
                    Some(areas),
                    &mut shape_sources,
                )
                .map_err(std::io::Error::other)?
            } else {
                let volumes =
                    crate::rendering::environment::load_environment_volumes(document, &catalog)
                        .map_err(std::io::Error::other)?;
                crate::rendering::environment::prepare_volume_owners(
                    volumes,
                    &catalog,
                    None,
                    &mut shape_sources,
                )
                .map_err(std::io::Error::other)?
            }
        }
        None => (Vec::new(), Vec::new()),
    };
    shape_sources.finish_areas();
    println!(
        "Loaded {} area environment trigger shapes",
        area_environments.len()
    );
    let probe_start = Instant::now();
    let area_fog = match entity_document.as_ref() {
        Some(document) => {
            super::fog_volumes::load(&catalog, document).map_err(std::io::Error::other)?
        }
        None => Vec::new(),
    };
    let mut environment_probes = match path.file_stem().and_then(|s| s.to_str()) {
        Some(_) => probe_lighting::load_for_rendered_world(
            &catalog,
            &path.to_string_lossy(),
            world.matrices.len(),
        )
        .map_err(std::io::Error::other)?,
        None => None,
    };
    if let (Some(probes), Some(environment)) = (&mut environment_probes, environment_lighting) {
        let parameters = probe_lighting::ProbeLightingParameters {
            static_factor: environment.bounce_static.unwrap_or([1.0; 3]),
            sun_factor: environment.bounce_sun.unwrap_or([1.0; 3]),
            sun_ground_color: render_light::sun_ground_color(
                environment.sun_color.unwrap_or([0.215861; 3]),
            ),
            sky_zenith: environment
                .bounce_sky_zenith
                .unwrap_or([3.88954449, 8.88057613, 20.3924446]),
            sky_horizon: environment
                .bounce_sky_horizon
                .unwrap_or([33.8765373, 44.5004768, 50.7929688]),
            ambient: environment.indirect_ambient.unwrap_or([0.0; 3]),
            // Original r_ILProbeUpdate_ContributionFactorMultiBounces default3,
            // r_ILProbeUpdate_MultiBouncesDebugFlags default7 (all sources).
            multi_bounce: 3.0,
            multi_bounce_flags: 7,
        };
        probes.initialize_indirect_lighting(&parameters);
        println!(
            "Probe accumulation: {} probes, source-backed static/sun/occluded sky/per-probe ambient; sun_ground={:?}",
            probes.probes.len(),
            parameters.sun_ground_color
        );
    }
    if let Some(probes) = &mut environment_probes {
        probes.release_preparation_data();
        println!(
            "Loaded authored probe lighting from {}: {} probes, {} secondary network entries, {} rejected PRB resources ({:.2}s)",
            probes.network_resource,
            probes.probes.len(),
            probes.secondary_resources.len(),
            probes.rejected_resources.len(),
            probe_start.elapsed().as_secs_f32(),
        );
    } else {
        println!("No unambiguous installed probe network matches the world stem.");
    }
    super::load_timing::mark("probes");
    check_cancelled()?;
    if let Some(parameters) = &environment_render_parameters {
        let value_count = parameters
            .layers
            .iter()
            .map(|layer| layer.parameters.len())
            .sum::<usize>();
        println!(
            "World environment render parameters: {} layers, {value_count} raw entries; authored inputs prepared for exposure, sky, fog and water",
            parameters.layers.len(),
        );
    }
    if let Some(environment) = environment_lighting {
        println!(
            "World environment lighting: ambient high={}, low={}, sun color={}, auto-exposure EV={:?}, luminance min/max={:?}/{:?}, adapt up/down={:?}/{:?}",
            environment.ambient_high.is_some() || environment.ambient_high_scalar.is_some(),
            environment.ambient_low.is_some() || environment.ambient_low_scalar.is_some(),
            environment.sun_color.is_some(),
            environment.auto_exposure_ev,
            environment.auto_exposure_min_luminance,
            environment.auto_exposure_max_luminance,
            environment.auto_exposure_adapt_speed_up,
            environment.auto_exposure_adapt_speed_down,
        );
    }
    println!("Authored light entities resolved: {}", placed_lights.len());
    let tome_path = PathBuf::from(&level.tome);
    if let Some(tome_bytes) = level.read_tome(&catalog)? {
        let tome_started = Instant::now();
        let tome_tree = {
            let _tag = crate::platform::allocation_tags::tag("tome spatial tree");
            tome::SpatialTree::parse(&tome_bytes)?
        };
        let gate_states = tome::initial_gate_states(&tome_bytes)?;
        let query_data = {
            let _tag = crate::platform::allocation_tags::tag("tome query data");
            tome::DirectTomeQueryData::parse(&tome_bytes, &tome_tree)?
        };
        if env::var_os("DH2_DEBUG_LOAD_TIMING").is_some_and(|v| v == "1") {
            for (field, bytes) in query_data.decoded_bytes() {
                eprintln!("LOAD tome decoded {field}: {} KB", bytes >> 10);
            }
        }
        let threading_mode = tome::DEFAULT_SCHEDULER_THREADING_MODE;
        let query_job_count =
            tome::world_query_job_count(tome::DEFAULT_QUERY_JOB_COUNT, threading_mode)?;
        println!(
            "Loaded original Tome from {}: {} spatial nodes, {} initially enabled gates; cell-slot rows {} Г— {} bits",
            tome_path.display(),
            tome_tree.node_count(),
            u32::from_le_bytes(tome_bytes[0x68..0x6c].try_into().unwrap()),
            query_data.slot_rows.spatial_record_count(),
            query_data.slot_rows.bit_count(),
        );
        println!(
            "Tome immutable query views: {} records decoded in {:.3}s; original query jobs={query_job_count}, scheduler mode={threading_mode}",
            query_data.decoded_record_count(),
            tome_started.elapsed().as_secs_f64(),
        );
        let shadow_tome = {
            let _tag = crate::platform::allocation_tags::tag("tome shadow casters");
            tome::shadow_caster::ShadowCasterTome::parse(&tome_bytes)
        };
        match shadow_tome {
            Ok(shadow_tome) => {
                println!(
                    "Shadow Tome cache: {} original caster objects",
                    shadow_tome.object_count()
                );
                app.insert_resource(ShadowCasterWorld(shadow_tome));
            }
            Err(error) => eprintln!("Shadow Tome cache unavailable: {error}"),
        }
        app.insert_resource(TomeWorld {
            sphere_graph: {
                let _tag = crate::platform::allocation_tags::tag("tome sphere graph");
                tome::SphereCellGraph::parse(&tome_bytes)
            },
            bytes: tome_bytes.into(),
            tree: tome_tree.into(),
            gate_states,
            query_data: query_data.into(),
            query_job_count,
            query_pool: None,
        });
    } else {
        println!(
            "No installed Tome at {}; F8 Tome diagnostics unavailable",
            tome_path.display()
        );
    }
    super::load_timing::mark("tome");
    check_cancelled()?;
    if let Some(physics_bytes) = level.read_physics(&catalog)? {
        check_cancelled()?;
        let physics = physworld::parse(&physics_bytes)?;
        let world_triangles = {
            let geometry = physics.collision_for_navigation(&physics_bytes, false, &|| {
                cancelled(CancellationPoint::CollisionShapes)
            })?;
            println!(
                "Authored collision: {} convex shapes, {} compressed meshes, {} triangles; {} compressed meshes remain undecoded",
                geometry.convex_count(),
                geometry.compressed_count(),
                geometry.triangles.len(),
                geometry.compressed_decode_failures.len()
            );
            geometry.triangles
        };
        check_cancelled()?;
        let bodies = entity_document
            .as_ref()
            .map(entities::rigid_body_settings)
            .unwrap_or_default();
        let model_collision = super::view_geometry::acquire_static_model_collision_with_texts(
            &catalog,
            &placed_models,
            &bodies,
            &mut physics_texts,
            || check_at(CancellationPoint::PlacedCollision),
        )?;
        println!(
            "Placed static-model collision: {} matched authored root HKX bodies, {} triangles, {} failures/unsupported recipes; ExtraHD: {} acquired, {} unresolved",
            model_collision.matched,
            model_collision.triangles.len(),
            model_collision.failed,
            model_collision.extra_hd,
            model_collision.extra_hd_failed,
        );
        // FUN_1406798b0 loads each listed arkPhysicsMaterial declaration.
        let mut missing_materials = Vec::new();
        let materials: Vec<_> = physics
            .materials
            .iter()
            .map(|name| {
                let read = |path: &str| {
                    physics_texts.read(
                        &catalog,
                        path,
                        crate::assets::declaration_texts::PhysicsUse::World,
                    )
                };
                entities::physics_material::resources::acquire_with(&catalog, name, read).map_err(
                    |error| {
                        missing_materials.push(error);
                    },
                )
            })
            .collect();
        if !missing_materials.is_empty() {
            println!("Physics materials unresolved: {missing_materials:?}");
        }
        let mut resolved: Vec<_> = materials
            .iter()
            .flatten()
            .map(|material| material.material().clone())
            .collect();
        let slot: Vec<u32> = materials
            .iter()
            .scan(0u32, |next, material| {
                Some(match material {
                    Ok(_) => {
                        *next += 1;
                        *next - 1
                    }
                    Err(()) => navigation::NO_MATERIAL,
                })
            })
            .collect();
        check_cancelled()?;
        // FUN_140853b80 hands each world-table tag's material block flags to
        // the triangle's filter word; an unresolved declaration keeps the
        // arkCollisionSettings_t default.
        let block_flags = |index: u32| {
            materials
                .get(index as usize)
                .and_then(|m| m.as_ref().ok())
                .map_or(
                    crate::gameplay::collision_settings::CollisionSettings::default().flags,
                    |m| m.collision.flags,
                )
        };
        let mut undecoded_filters = 0usize;
        let mut resolve_triangle = |triangle: &physworld::MeshTriangle| {
            let material = triangle
                .material
                .and_then(|index| slot.get(index as usize).copied())
                .unwrap_or(navigation::NO_MATERIAL);
            let filter = match triangle.body_material {
                Some(body_material) => {
                    let (filter, decoded) = physworld::shape_tag_filter(
                        body_material,
                        triangle.body_filter,
                        &triangle.shape_tags,
                        &physics.material_map,
                        block_flags,
                    );
                    undecoded_filters += usize::from(!decoded);
                    filter
                }
                None => triangle.body_filter,
            };
            (
                triangle.vertices.map(game_to_view),
                u32::MAX,
                material,
                filter,
                triangle.quad_second,
            )
        };
        let model_material_base = resolved.len() as u32;
        resolved.extend(model_collision.materials);
        let placed_triangles =
            model_collision
                .triangles
                .into_iter()
                .map(|(triangle, owner, material, filter)| {
                    let material = if material == navigation::NO_MATERIAL {
                        material
                    } else {
                        model_material_base + material
                    };
                    (triangle, owner, material, filter, false)
                });
        let level_triangles = world_triangles
            .into_iter()
            .map(|triangle| resolve_triangle(&triangle));
        let mut world = navigation::CollisionWorld::with_quads_until(
            level_triangles.chain(placed_triangles),
            model_collision.owners,
            resolved,
            || cancelled(CancellationPoint::CollisionIndex),
        )?;
        let world_materials = materials
            .into_iter()
            .collect::<Result<Vec<_>, _>>()
            .map_err(|()| "level physics material declaration unresolved")?;
        let path = level
            .physics
            .clone()
            .ok_or("loaded physics resource has no path")?;
        let source = physworld::source::ShapeSource::from_world_read(
            catalog.identity(),
            path.clone(),
            physics_bytes,
            physics,
        );
        level_bodies = Some(super::physics_scene::level_bodies::PreparedLevelBodies {
            path,
            source,
            materials: world_materials,
        });
        check_cancelled()?;
        if undecoded_filters > 0 {
            println!(
                "Collision filters: {undecoded_filters} triangles keep a partly decoded shape-tag path"
            );
        }
        if let Some(interactions) = interactions.as_mut() {
            interactions.start_boxes(&mut world);
        }
        super::load_timing::mark("physics and collision");
        check_cancelled()?;
        println!(
            "Navigation collision index: {} nondegenerate triangles",
            world.triangle_count()
        );
        if let Some(start) = player_start {
            println!(
                "Navigation index: {} large triangles, {} candidates within 2m of spawn",
                world.large_triangle_count(),
                world.nearby_triangle_count(game_to_view(start.position), 2.0)
            );
        }
        app.insert_resource(NavigationWorld(world));
    } else {
        println!(
            "No authored physics resource for {}; free-fly only",
            level.world
        );
    }
    if let Some(path) = env::var_os("DH2_SNAPSHOT") {
        app.insert_resource(SnapshotPath(PathBuf::from(path)));
    }
    if let Ok(seconds) = env::var("DH2_BENCHMARK_SECONDS") {
        let total = seconds.parse::<f32>()?.max(3.0);
        let warmup = env::var("DH2_BENCHMARK_WARMUP_SECONDS")
            .unwrap_or_else(|_| "2".to_owned())
            .parse::<f32>()?;
        if !total.is_finite() || !warmup.is_finite() || warmup < 0.0 || warmup >= total {
            return Err(
                "benchmark duration must be finite and exceed its non-negative warmup".into(),
            );
        }
        app.insert_resource(BenchmarkSeconds(total, warmup));
        // Bevy's default caps an unfocused window at 60 Hz; a measurement
        // must not depend on which window has focus.
        app.insert_resource(bevy::winit::WinitSettings::continuous());
    }
    let mut placed_models = placed_models;
    let catalog_for_machinery = catalog.as_ref();
    let separate_placements = catalog_for_machinery.has_overlays();
    let expanded_placement_roots = (!separate_placements).then_some(placed_models.len());
    if !separate_placements {
        super::view_geometry::expand_model_placements(&mut placed_models, catalog_for_machinery);
    }
    let machinery_placements = (separate_placements && entity_document.is_some())
        .then(|| expanded_model_placements(&placed_models, catalog_for_machinery));
    let mut constraint_admission = super::machinery::ConstraintAdmission::default();
    let mut machinery = super::machinery::AmbientMachinery::load_with_texts_cancellable(
        catalog_for_machinery,
        entity_document.as_ref(),
        machinery_placements.as_deref().unwrap_or(&placed_models),
        &mut physics_texts,
        &mut shape_sources,
        Some(&|| cancelled(CancellationPoint::General)),
        Some(&mut constraint_admission),
    )
    .map_err(std::io::Error::other)?;
    drop(machinery_placements);
    let joint_requests = match entity_document.as_ref() {
        Some(document) => super::physics_scene::document_hierarchy::joint_requests(
            document,
            interactions.as_ref(),
            &placed_models,
        )
        .map_err(std::io::Error::other)?,
        None => Vec::new(),
    };
    let usable_animations = super::usable_animation::UsableAnimations::prepare_dependencies(
        catalog_for_machinery,
        interactions.as_ref(),
        &placed_models,
        &joint_requests,
        &machinery,
        || cancelled(CancellationPoint::General),
    )
    .map_err(std::io::Error::other)?;
    let objectives = entity_document
        .as_ref()
        .map(|document| super::objectives::Objectives::load(catalog_for_machinery, document))
        .transpose()
        .map_err(std::io::Error::other)?
        .flatten();
    let mut joint_frames = super::joint_frames::JointFrames::prepare(
        catalog_for_machinery,
        &placed_models,
        &joint_requests,
        &machinery,
        &usable_animations,
    )
    .map_err(std::io::Error::other)?;
    let mut marker_positions = super::objective_markers::Positions::prepare(
        catalog_for_machinery,
        entity_document.as_ref(),
        objectives.as_ref(),
        &placed_models,
        &mut joint_frames,
        &machinery,
        &usable_animations,
    )
    .map_err(std::io::Error::other)?;
    let mut bound_models = super::model_motion::BoundModels::new(
        entity_document
            .as_ref()
            .map(crate::entities::resolved_entity_binds)
            .unwrap_or_default(),
    );
    app.insert_resource(
        super::fog_scene::WorldWind::load(&catalog, entity_document.as_ref())
            .map_err(std::io::Error::other)?,
    );
    if let Some(document) = entity_document.as_ref() {
        let map = level
            .entities
            .strip_prefix("maps/")
            .unwrap_or(&level.entities)
            .strip_suffix(".entities")
            .ok_or("physics entity resource has no map name")?;
        let mut live = crate::gameplay::entity_lifetime::LiveEntities::default();
        let mut entity_events = crate::gameplay::entity_events::EntityEvents::default();
        let mut physics = super::physics_scene::PhysicsScene::load(
            &catalog,
            document,
            map,
            &environment_volumes,
            &mut physics_texts,
            &mut shape_sources,
            &mut live,
            interactions.as_ref(),
            &mut entity_events,
            &placed_models,
            &joint_frames,
            level_bodies.as_ref(),
            &constraint_admission,
        )
        .map_err(std::io::Error::other)?;
        constraint_admission
            .finish(&mut machinery, &mut physics, &live, &mut entity_events)
            .map_err(std::io::Error::other)?;
        physics
            .admit_bound_rigid_motions(&live, &mut entity_events)
            .map_err(std::io::Error::other)?;
        physics
            .admit_ai_section_owners(&catalog, document, &mut live)
            .map_err(std::io::Error::other)?;
        app.insert_resource(
            super::ai_world::creation::CreationPlan::prepare(&catalog, document, &level)
                .map_err(std::io::Error::other)?,
        );
        bound_models.exclude_canonical_bindings(physics.bound_render_entities());
        let marker_targets = std::mem::take(&mut marker_positions.targets);
        physics
            .admit_base_targets(document, &marker_targets, &mut live)
            .map_err(std::io::Error::other)?;
        if !marker_targets.is_empty() {
            physics
                .capture_removal_components(&catalog, document)
                .map_err(std::io::Error::other)?;
        }
        drop(marker_targets);
        if let Some(mut navigation) = app.take_resource::<NavigationWorld>() {
            physics
                .publish_navigation_ownership(&mut navigation.0)
                .map_err(std::io::Error::other)?;
            app.insert_resource(navigation);
        }
        if let Some(waypoints) =
            super::gameplay_action_diagnostics::destruction::Waypoints::capture(document)
                .map_err(std::io::Error::other)?
        {
            app.insert_resource(waypoints);
        }
        app.insert_resource(
            physics
                .worldspawn_identity(document, &live)
                .map_err(std::io::Error::other)?,
        );
        app.insert_resource(live);
        app.insert_resource(entity_events);
        app.insert_resource(physics);
        if let Some(objectives) = objectives {
            app.insert_resource(objectives);
            app.insert_resource(crate::gameplay::gameflow::State::default());
        }
        if let Some(music) =
            super::audio::music::Music::load(&catalog, document).map_err(std::io::Error::other)?
        {
            app.insert_resource(music);
        }
        app.insert_resource(
            super::audio::level::LevelAudio::load(&catalog, &level.entities)
                .map_err(std::io::Error::other)?,
        );
    }
    app.insert_resource(machinery);
    app.insert_resource(bound_models);
    app.insert_resource(marker_positions);
    app.insert_resource(joint_frames);
    if let Some(interactions) = interactions {
        if let Some(document) = entity_document.as_ref() {
            app.insert_resource(
                super::audio::audiographs::Devices::load(
                    &interactions.catalog,
                    document,
                    &interactions,
                )
                .map_err(std::io::Error::other)?,
            );
        }
        app.insert_resource(interactions);
    }
    app.insert_resource(super::interaction_focus::FocusedInteraction::default());
    app.insert_resource(initial_inventory);
    app.insert_resource(super::interaction_focus::RetiredPlacements::default());
    app.insert_resource(usable_animations);
    app.insert_resource(super::usable_effects::EffectRequests::default());
    app.insert_resource(super::usable_effects::UsableEffects::default());
    app.insert_resource(super::usable_effects::DynamicWorldMaterials::default());
    app.insert_resource(super::usable_effects::DynamicDecalMaterials::default());
    app.insert_resource(super::projected_decals::RuntimeDecalProxies::default());
    app.insert_resource(super::runtime_fx_images::RuntimeFxImages::default());
    app.insert_resource(super::runtime_materials::RuntimeMaterialCoordinator::default());
    app.insert_resource(super::vegetation_wind::LevelTriggerWinds::load(
        &catalog,
        entity_document.as_ref(),
        &mut shape_sources,
    ));
    drop(shape_sources);
    app.insert_resource(super::fog_scene::FogMotion::load().map_err(std::io::Error::other)?);
    super::load_timing::mark("machinery and wind");
    check_cancelled()?;
    let mut graph_definitions = entity_document
        .as_ref()
        .map(|document| {
            crate::assets::entities::effects::load_with_entities(
                document,
                app.get_resource::<crate::gameplay::entity_lifetime::LiveEntities>(),
            )
        })
        .transpose()
        .map_err(std::io::Error::other)?
        .unwrap_or_default();
    let mut graph_declarations =
        crate::assets::entities::effects::declarations::FxDeclarations::default();
    let mut clock_only_owners = hashbrown::HashSet::new();
    if let Some(document) = entity_document.as_ref() {
        let mut known: hashbrown::HashSet<_> = graph_definitions
            .iter()
            .map(|graph| graph.owner.to_ascii_lowercase())
            .collect();
        let mut visited = hashbrown::HashSet::new();
        loop {
            // One canonical declaration index grows with actual demanded
            // programs, including references in nested source declarations.
            graph_declarations.extend_roots(&graph_definitions, &catalog);
            let mut targets = crate::assets::entities::effects::named_actor_targets(
                graph_definitions.iter().map(AsRef::as_ref).chain(
                    graph_declarations
                        .declarations
                        .iter()
                        .filter_map(|graph| graph.as_ref().ok().map(AsRef::as_ref)),
                ),
            );
            let live = app.get_resource::<crate::gameplay::entity_lifetime::LiveEntities>();
            for name in &targets {
                if let Some(id) = live.and_then(|entities| entities.find(name)) {
                    clock_only_owners.remove(&id);
                }
            }
            let mut clock_demands = graph_declarations.timed_owners(&graph_definitions);
            clock_demands.retain(|name| {
                !targets.contains(name)
                    && live.is_some_and(|entities| entities.find(name).is_none())
            });
            targets.extend(clock_demands.iter().cloned());
            targets.retain(|name| visited.insert(name.clone()));
            if targets.is_empty() {
                break;
            }
            let mut physics = app
                .take_resource::<super::physics_scene::PhysicsScene>()
                .ok_or_else(|| {
                    std::io::Error::other(
                        "qualified graph actor demands have no canonical entity owner",
                    )
                })?;
            let Some(mut live) =
                app.take_resource::<crate::gameplay::entity_lifetime::LiveEntities>()
            else {
                app.insert_resource(physics);
                return Err(std::io::Error::other(
                    "qualified graph actor demands have no managed identity owner",
                )
                .into());
            };
            let before = live.spawned_entities().len();
            let admission = physics
                .admit_base_targets(document, &targets, &mut live)
                .and_then(|()| {
                    clock_only_owners
                        .extend(clock_demands.iter().filter_map(|name| live.find(name)));
                    if live.spawned_entities().len() != before {
                        physics.capture_removal_components(&catalog, document)?;
                    }
                    Ok(())
                });
            let mut added = Vec::new();
            let programs = admission.and_then(|()| {
                for name in &targets {
                    if live.find(name).is_some() && !known.contains(name) {
                        if let Some(graph) =
                            crate::assets::entities::effects::actor_program(document, name)?
                        {
                            known.insert(name.clone());
                            added.push(graph);
                        }
                    }
                }
                Ok(())
            });
            // Restore the sole preparation owners even on acquisition error;
            // PreparedLevel Drop then performs their canonical rollback.
            app.insert_resource(live);
            app.insert_resource(physics);
            programs.map_err(std::io::Error::other)?;
            if added.is_empty() {
                break;
            }
            graph_definitions.extend(added);
        }
    }
    app.insert_resource(ProgramCacheSource(std::sync::Arc::new(
        std::sync::Mutex::new(program_cache),
    )))
    // The original clears the lit HDR target to zero before the opaque
    // pass (Karnaca fish-market capture, event 157); pixels no opaque
    // colour draw reaches, such as opaque particle surfaces whose
    // soft-contact discards them after their zPrePass, keep that zero.
    .insert_resource(ClearColor(Color::BLACK))
    // Bevy allocates six depth layers for every shadow-casting point
    // light. Dense missions contain hundreds of authored lights, so keep
    // the shadow maps small enough to leave room for the mission assets.
    // Authored shadow flags remain intact.
    .insert_resource(PointLightShadowMap { size: 128 })
    .insert_resource(super::fx_lights::FxLightAllocations::default())
    .insert_resource(DirectionalLightShadowMap { size: 512 })
    .insert_resource(
        crate::rendering::bevy_backend::world_effects::WorldEffectFrames::load(
            entity_document.as_ref(),
        )
        .map_err(std::io::Error::other)?,
    )
    .insert_resource(
        crate::rendering::bevy_backend::world_effects::WorldEffectDefinitions {
            graphs: std::sync::Arc::new(graph_definitions),
            clock_only_owners: std::sync::Arc::new(clock_only_owners),
            declarations: std::sync::Arc::new(graph_declarations),
            actors: std::sync::Arc::new(
                entity_document
                    .as_ref()
                    .map(|document| {
                        crate::assets::entities::effects::actors::load(document, &catalog)
                    })
                    .unwrap_or_default(),
            ),
            seed: crate::platform::performance_counter::counter().map_err(std::io::Error::other)?
                as u64,
        },
    )
    .insert_resource(
        super::loading_fade::LoadingFade::load(&catalog, entity_document.as_ref(), initial_load)
            .map_err(std::io::Error::other)?,
    )
    .insert_resource(SceneData {
        source_path: path.clone(),
        world,
        player_start,
        placed_models,
        expanded_placement_roots,
        placed_lights,
        environment_lighting,
        environment_render_parameters,
        environment_blend_duration,
        area_environments,
        area_fog,
        rewrite_shadow_settings,
        environment_probes: environment_probes.map(std::sync::Arc::new),
        shadow_quality_preset,
        shadow_quality,
        shadow_target_dimensions,
        shadow_depth_bias_clamp,
        shadow_sort_ccw,
        shadow_cascade_controls,
        shadow_cascade_fars,
        far_shadow_bounds,
        catalog: Some(catalog),
    })
    .insert_resource(super::state::EnvironmentVolumes(environment_volumes));
    app.insert_resource(PreparedPhysicsTexts(physics_texts));
    app.insert_resource(ViewSettings(view_settings));
    app.insert_resource(StreamingDiagnostics::new(&path));
    drop(entity_document);
    app.insert_resource(level_reads);
    Ok(app)
}
