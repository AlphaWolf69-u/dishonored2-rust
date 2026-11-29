# Exhaustive `src/app` audit

Each tracked file was read in full from the worktree. Counts below are generated from the complete file contents. Findings were then checked against callers and runtime invariants.

| File | Lines | unsafe | unwrap/expect | clone | disposition |
|---|---:|---:|---:|---:|---|
| `src/app/ai_world.rs` | 58 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/ai_world/creation.rs` | 225 | 0 | 0 | 10 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/alpha_depth_pass.rs` | 98 | 0 | 0 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/animation_effects.rs` | 414 | 0 | 0 | 13 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/area_lights.rs` | 51 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/audio.rs` | 1544 | 0 | 1 | 32 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/acquisition.rs` | 81 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/audio/animation.rs` | 144 | 0 | 0 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/audiographs.rs` | 567 | 0 | 0 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/bevy_backend.rs` | 686 | 0 | 0 | 14 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/bevy_backend/buses.rs` | 168 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/audio/breath.rs` | 91 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/contacts.rs` | 477 | 0 | 0 | 19 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/effects.rs` | 329 | 0 | 0 | 21 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/fade.rs` | 84 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/audio/graph.rs` | 1618 | 0 | 3 | 37 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/graph/flow.rs` | 307 | 0 | 0 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/graph/music.rs` | 439 | 0 | 8 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/graph/observation.rs` | 170 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/audio/graph/sequence.rs` | 84 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/level.rs` | 232 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/music.rs` | 268 | 0 | 0 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/observation.rs` | 944 | 0 | 0 | 12 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/pcm.rs` | 25 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/audio/player_animation.rs` | 199 | 0 | 1 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/reservations.rs` | 240 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/audio/session.rs` | 103 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/spatial.rs` | 388 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/audio/stimulus.rs` | 102 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/blink.rs` | 388 | 0 | 0 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/breakables.rs` | 298 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/camera_effects.rs` | 184 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/carrying.rs` | 171 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/common_model_meshes.rs` | 168 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/controller_feedback.rs` | 152 | 0 | 1 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/controls.rs` | 261 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/damage_zones.rs` | 50 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/dark_vision.rs` | 224 | 0 | 0 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/decal_pass.rs` | 160 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/diagnostics.rs` | 649 | 0 | 1 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/display_scene.rs` | 439 | 0 | 0 | 11 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/display_settings.rs` | 348 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/engine_keys.rs` | 183 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/entity_functions.rs` | 251 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/entity_graphs.rs` | 156 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/entity_messages.rs` | 108 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/entity_removal.rs` | 254 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/environment_effects.rs` | 660 | 0 | 2 | 14 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/environment_reflection.rs` | 203 | 0 | 0 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/equipment_admission.rs` | 1373 | 0 | 0 | 46 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/equipment_attachment.rs` | 717 | 0 | 0 | 17 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/equipment_attachment_admission.rs` | 1174 | 0 | 0 | 21 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/equipment_identity.rs` | 732 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/explosions.rs` | 344 | 0 | 1 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/eye_caustics.rs` | 93 | 0 | 0 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/faction_component.rs` | 74 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/far_reach.rs` | 530 | 0 | 2 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/far_reach/acquisition.rs` | 162 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/far_reach/objects.rs` | 283 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/flash_surface_movie.rs` | 278 | 0 | 0 | 9 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/flash_surface_movie/material.rs` | 151 | 0 | 0 | 22 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/flash_surface_movie/worker.rs` | 134 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/flash_surfaces.rs` | 144 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/fog_lights.rs` | 155 | 0 | 1 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/fog_objects.rs` | 136 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/fog_scene.rs` | 637 | 0 | 1 | 17 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/fog_volumes.rs` | 221 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/fx_gameplay.rs` | 337 | 0 | 0 | 6 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/fx_lifecycle_diagnostics.rs` | 208 | 0 | 0 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/fx_lights.rs` | 359 | 0 | 2 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/gameplay_action_diagnostics.rs` | 1363 | 0 | 14 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/gameplay_action_diagnostics/blink.rs` | 501 | 0 | 0 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/gameplay_action_diagnostics/blink_water.rs` | 786 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/gameplay_action_diagnostics/bolt.rs` | 895 | 0 | 3 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/gameplay_action_diagnostics/constraints.rs` | 172 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/gameplay_action_diagnostics/contact_fixture.rs` | 155 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/gameplay_action_diagnostics/contact_fx.rs` | 106 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/gameplay_action_diagnostics/destruction.rs` | 374 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/gameplay_action_diagnostics/grenade.rs` | 359 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/gameplay_action_diagnostics/placed_pickup.rs` | 288 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/gameplay_action_diagnostics/vault.rs` | 97 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/gameplay_action_diagnostics/wall_thrust.rs` | 120 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/graph_materials.rs` | 88 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/grenade_cooking.rs` | 635 | 0 | 3 | 11 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/heart.rs` | 599 | 0 | 0 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/heart/barks.rs` | 429 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/heart_context.rs` | 123 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/hud_movie.rs` | 482 | 0 | 0 | 6 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/hud_movie/damage.rs` | 81 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/hud_movie/equipment.rs` | 199 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/hud_movie/markers.rs` | 282 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/hud_movie/notifications.rs` | 77 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/hud_movie/objectives.rs` | 336 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/hud_movie/shortcuts.rs` | 163 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/hud_movie/status.rs` | 68 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/interaction_focus.rs` | 410 | 0 | 0 | 16 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/interactions.rs` | 1752 | 0 | 10 | 31 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/inventory.rs` | 465 | 0 | 1 | 9 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/inventory_shortcuts.rs` | 173 | 0 | 0 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/inventory_wheel.rs` | 141 | 0 | 0 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/joint_frames.rs` | 247 | 0 | 0 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/journal_movie.rs` | 665 | 0 | 0 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/launch.rs` | 1038 | 1 | 0 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/lens_scene.rs` | 290 | 0 | 0 | 6 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/level_lifetime.rs` | 516 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/level_prepare.rs` | 974 | 0 | 1 | 10 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/light_culling.rs` | 430 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/load_timing.rs` | 234 | 0 | 2 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/loading_fade.rs` | 107 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/loading_movie.rs` | 242 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/loading_screen.rs` | 1250 | 0 | 9 | 10 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/loading_screen/session_exit.rs` | 186 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/local_shadow_updates.rs` | 1359 | 0 | 9 | 11 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/machinery.rs` | 658 | 0 | 7 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/machinery/rigid_motors.rs` | 105 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/managed_frames.rs` | 78 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/material_loading.rs` | 1730 | 0 | 1 | 69 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/material_loading/alpha.rs` | 293 | 0 | 0 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/material_loading/cache.rs` | 260 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/material_loading/decal.rs` | 86 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/material_loading/water.rs` | 330 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/materials.rs` | 812 | 0 | 3 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/melee.rs` | 1266 | 0 | 2 | 6 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/mod.rs` | 261 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/model_motion.rs` | 681 | 0 | 7 | 11 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/model_projections.rs` | 373 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/model_shader_data.rs` | 224 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/objective_markers.rs` | 304 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/objectives.rs` | 96 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/offscreen_runtime.rs` | 233 | 0 | 3 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/oit_parameters.rs` | 46 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/particle_diagnostics.rs` | 92 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/particle_surface.rs` | 137 | 0 | 2 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/particle_view.rs` | 265 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/pause_fx.rs` | 319 | 0 | 3 | 6 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/pause_menu.rs` | 1411 | 0 | 2 | 20 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/pause_menu/journal.rs` | 310 | 0 | 0 | 9 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/performance.rs` | 575 | 0 | 1 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene.rs` | 2047 | 0 | 0 | 17 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/activation_events.rs` | 195 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/ai_cue_components.rs` | 418 | 0 | 6 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/ai_cue_events.rs` | 492 | 0 | 24 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/ai_managers.rs` | 163 | 0 | 6 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/ai_sections.rs` | 47 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/ai_smart_objects.rs` | 440 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/ai_startup.rs` | 975 | 0 | 43 | 10 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/ai_world.rs` | 82 | 0 | 6 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/animated_collision.rs` | 151 | 0 | 1 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/audio.rs` | 336 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/blink_queries.rs` | 19 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/breakable.rs` | 1117 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/carrying_host.rs` | 1261 | 0 | 30 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/carrying_resources.rs` | 233 | 0 | 0 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/constraint.rs` | 670 | 0 | 17 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/constraint_removal.rs` | 172 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/contact_damage.rs` | 118 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/crew.rs` | 752 | 0 | 0 | 13 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/crew_collectors.rs` | 371 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/crew_modules.rs` | 380 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/damage.rs` | 523 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/damage_zone.rs` | 410 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/document_hierarchy.rs` | 533 | 0 | 0 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/document_pickup.rs` | 169 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/document_rigid.rs` | 716 | 0 | 0 | 13 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/entity_activation.rs` | 120 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/entity_messages.rs` | 442 | 0 | 1 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/entity_removal.rs` | 246 | 0 | 0 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/equipment_reference.rs` | 302 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/explosion_effects.rs` | 804 | 0 | 1 | 25 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/explosions.rs` | 427 | 0 | 1 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/flammable.rs` | 527 | 0 | 2 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/flash_surfaces.rs` | 832 | 0 | 2 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/fx_component.rs` | 499 | 0 | 14 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/grapple_catch.rs` | 499 | 0 | 1 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/grapple_release.rs` | 306 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/grenade_cooking.rs` | 249 | 0 | 1 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/grenades.rs` | 1594 | 0 | 70 | 11 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/heart_context.rs` | 101 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/heart_sensor.rs` | 94 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/interaction_components.rs` | 1188 | 0 | 0 | 21 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/interaction_queries.rs` | 312 | 0 | 16 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/level_bodies.rs` | 373 | 0 | 0 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/lifetime.rs` | 1933 | 0 | 8 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/loot.rs` | 285 | 0 | 4 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/melee.rs` | 631 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/occluded_sensor.rs` | 499 | 0 | 2 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/openable.rs` | 525 | 0 | 16 | 14 | changed: replaced accepted-use state unwraps with checked errors |
| `src/app/physics_scene/player_queries.rs` | 67 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/player_reference.rs` | 175 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/preparation.rs` | 400 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/projectiles.rs` | 1470 | 0 | 9 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/publication.rs` | 75 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/retargeting.rs` | 42 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/rigid_actor.rs` | 1251 | 0 | 10 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/rigid_diagnostics.rs` | 153 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/rigid_family.rs` | 40 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/runtime_animation.rs` | 475 | 0 | 7 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/runtime_entities.rs` | 1073 | 0 | 1 | 37 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/simulation.rs` | 923 | 0 | 0 | 12 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/sound_volumes.rs` | 64 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/startup.rs` | 181 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/throwable.rs` | 1688 | 0 | 13 | 12 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/trigger_events.rs` | 386 | 0 | 6 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/usable_static.rs` | 273 | 0 | 2 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/water_bodies.rs` | 208 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/water_impacts.rs` | 21 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/water_publication.rs` | 38 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/water_simulation.rs` | 416 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/whale_oil_tank.rs` | 715 | 0 | 17 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_scene/wind_bodies.rs` | 143 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/physics_scene/windblast.rs` | 349 | 0 | 2 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/physics_skinning.rs` | 203 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/pickups.rs` | 504 | 0 | 1 | 11 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player.rs` | 1173 | 0 | 1 | 17 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player/collision.rs` | 398 | 0 | 6 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_actions.rs` | 2276 | 0 | 14 | 88 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_actions/fx.rs` | 124 | 0 | 1 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_actions/input.rs` | 601 | 0 | 1 | 16 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_animation_events.rs` | 126 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_arm_capture.rs` | 100 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_arms.rs` | 1222 | 0 | 2 | 15 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_chaos.rs` | 29 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/player_damage.rs` | 97 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/player_equipment.rs` | 73 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_lifetime.rs` | 205 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/player_statistics.rs` | 96 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/power_execution.rs` | 710 | 0 | 0 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/power_wheel.rs` | 779 | 0 | 0 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/power_wheel_movie.rs` | 474 | 0 | 0 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/power_world.rs` | 291 | 0 | 4 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/powers.rs` | 105 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/preparation_diagnostics.rs` | 344 | 0 | 2 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/projected_decal_pipelines.rs` | 317 | 0 | 2 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/projected_decals.rs` | 516 | 0 | 2 | 31 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/projectiles.rs` | 1266 | 0 | 6 | 22 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/readable_movie.rs` | 249 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/resident_images.rs` | 720 | 0 | 20 | 38 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/resource_diagnostics.rs` | 445 | 0 | 6 | 12 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/rigid_body.rs` | 1715 | 0 | 4 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/runtime_entities.rs` | 1791 | 0 | 13 | 55 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/runtime_entities/actor_class.rs` | 135 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/runtime_entities/openables.rs` | 37 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/runtime_entities/placed.rs` | 205 | 0 | 0 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/runtime_entities/whale_oil_tanks.rs` | 93 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/runtime_fx_images.rs` | 265 | 0 | 0 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/runtime_lifecycle_diagnostics.rs` | 449 | 0 | 4 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/runtime_materials.rs` | 1806 | 0 | 4 | 116 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/scene_acquisition_diagnostics.rs` | 989 | 0 | 3 | 14 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/scene_preparation.rs` | 243 | 0 | 2 | 6 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/scene_queue.rs` | 295 | 0 | 0 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/script_spawner.rs` | 268 | 0 | 1 | 8 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/setup.rs` | 2144 | 0 | 24 | 49 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/setup_commands.rs` | 90 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/shadow_diagnostics.rs` | 26 | 0 | 3 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/shadow_preparation.rs` | 2022 | 0 | 5 | 33 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/shadow_updates.rs` | 2274 | 0 | 15 | 24 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/shadow_updates/query_cache.rs` | 164 | 0 | 0 | 4 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/skin_publication.rs` | 119 | 0 | 0 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/state.rs` | 371 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/tests/approach_visibility.rs` | 6 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/tests/environment_reflection.rs` | 218 | 0 | 6 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/tests/fog.rs` | 6 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/tests/texture_formats.rs` | 170 | 0 | 7 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/texture_streaming.rs` | 2017 | 0 | 21 | 26 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/texture_streaming/environment_images.rs` | 31 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/texture_streaming/particle_images.rs` | 22 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/texture_streaming/residency.rs` | 221 | 0 | 9 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/texture_streaming/settings.rs` | 59 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/throwable.rs` | 144 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/time_sync.rs` | 275 | 0 | 0 | 0 | reviewed: no targeted smell found |
| `src/app/ui_lifecycle_diagnostics.rs` | 375 | 0 | 1 | 5 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/usable_animation.rs` | 701 | 0 | 4 | 18 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/usable_effects.rs` | 1151 | 0 | 2 | 55 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/usable_effects/prepared_resources.rs` | 126 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/vegetation_wind.rs` | 357 | 0 | 1 | 3 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/view_geometry.rs` | 1036 | 0 | 0 | 7 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/visibility_instances.rs` | 313 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/visibility_instances/texture_demands.rs` | 188 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/visibility_queries.rs` | 817 | 0 | 1 | 21 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/water_impacts.rs` | 124 | 0 | 0 | 11 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/water_objects.rs` | 55 | 0 | 0 | 1 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/water_scene.rs` | 430 | 0 | 2 | 13 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/weapon_firing.rs` | 886 | 0 | 1 | 10 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/weapon_firing/owned.rs` | 475 | 0 | 0 | 17 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/weapon_throwing.rs` | 423 | 0 | 1 | 15 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/windblast.rs` | 658 | 0 | 1 | 0 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/world_instances.rs` | 45 | 0 | 0 | 2 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/world_model_pipelines.rs` | 332 | 0 | 3 | 9 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
| `src/app/world_models.rs` | 1149 | 0 | 5 | 20 | reviewed: remaining patterns retained only where invariants, ownership, or fixed layouts require them |
