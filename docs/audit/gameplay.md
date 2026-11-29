# Exhaustive gameplay audit

Files reviewed: 433

Each tracked file under `src/gameplay` was read in full for this inventory. The smell counts are mechanical flags that were reviewed for concrete fixes.

| File | Lines | unsafe | unwrap/expect | clone | match | loops | TODO | disposition |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `src/gameplay/aerodynamics.rs` | 212 | 1 | 0 | 0 | 0 | 5 | 0 | unsafe reviewed |
| `src/gameplay/ai_cues.rs` | 59 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/ai_smart_objects.rs` | 60 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/ai_world.rs` | 164 | 0 | 0 | 0 | 1 | 2 | 0 | No concrete change found |
| `src/gameplay/ai_world/crew.rs` | 207 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/ai_world/crew_collectors.rs` | 169 | 0 | 0 | 0 | 1 | 1 | 0 | No concrete change found |
| `src/gameplay/ai_world/crew_modules.rs` | 152 | 0 | 0 | 0 | 1 | 1 | 0 | No concrete change found |
| `src/gameplay/ai_world/crew_tree.rs` | 339 | 0 | 0 | 0 | 5 | 8 | 0 | No concrete change found |
| `src/gameplay/ai_world/dsm_influence.rs` | 299 | 0 | 0 | 0 | 0 | 5 | 0 | No concrete change found |
| `src/gameplay/ai_world/managers.rs` | 89 | 0 | 0 | 0 | 1 | 4 | 0 | No concrete change found |
| `src/gameplay/ai_world/startup_managers.rs` | 335 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/bit_field.rs` | 74 | 0 | 0 | 0 | 0 | 0 | 0 | Changed during exhaustive pass: Replaced last_mut().unwrap() with conditional handling |
| `src/gameplay/body_activation.rs` | 172 | 0 | 0 | 0 | 0 | 4 | 0 | Changed during exhaustive pass: Replaced expect/get unwraps with explicit error returns |
| `src/gameplay/body_activation/context.rs` | 80 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/body_attachment.rs` | 180 | 0 | 2 | 0 | 0 | 1 | 0 | panic sites reviewed |
| `src/gameplay/body_lod.rs` | 72 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/body_properties.rs` | 249 | 0 | 1 | 0 | 0 | 6 | 0 | panic sites reviewed |
| `src/gameplay/body_quality.rs` | 86 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/body_storage.rs` | 421 | 0 | 1 | 0 | 0 | 6 | 0 | panic sites reviewed |
| `src/gameplay/body_storage/activation.rs` | 233 | 0 | 8 | 0 | 0 | 6 | 0 | panic sites reviewed |
| `src/gameplay/body_storage/changes.rs` | 239 | 0 | 2 | 0 | 4 | 8 | 0 | panic sites reviewed |
| `src/gameplay/body_storage/transform_distance.rs` | 74 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/breakable.rs` | 379 | 0 | 1 | 2 | 1 | 3 | 0 | panic sites reviewed |
| `src/gameplay/broadphase.rs` | 189 | 0 | 1 | 1 | 1 | 8 | 0 | panic sites reviewed |
| `src/gameplay/broadphase/batch.rs` | 51 | 0 | 2 | 0 | 0 | 3 | 0 | panic sites reviewed |
| `src/gameplay/broadphase/overlap.rs` | 102 | 0 | 0 | 0 | 1 | 4 | 0 | No concrete change found |
| `src/gameplay/broadphase/quantization.rs` | 198 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/broadphase/rebuild.rs` | 190 | 0 | 0 | 0 | 0 | 9 | 0 | No concrete change found |
| `src/gameplay/broadphase/sort.rs` | 40 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/broadphase/storage.rs` | 51 | 0 | 1 | 0 | 0 | 0 | 0 | panic sites reviewed |
| `src/gameplay/broadphase/world.rs` | 333 | 0 | 1 | 0 | 0 | 11 | 0 | panic sites reviewed |
| `src/gameplay/class_hierarchy.rs` | 204 | 0 | 0 | 0 | 2 | 4 | 0 | No concrete change found |
| `src/gameplay/class_registry.rs` | 143 | 0 | 2 | 0 | 1 | 4 | 0 | panic sites reviewed |
| `src/gameplay/closest_point_query.rs` | 76 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/collision_body.rs` | 184 | 0 | 0 | 0 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/collision_body/motion_cache.rs` | 232 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/collision_body/motion_expansion.rs` | 86 | 1 | 0 | 0 | 0 | 2 | 0 | unsafe reviewed |
| `src/gameplay/collision_body/motion_frame.rs` | 71 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/collision_body/predicted_frame.rs` | 42 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/collision_body/swept_bounds.rs` | 137 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/collision_dispatch.rs` | 194 | 0 | 0 | 0 | 1 | 6 | 0 | No concrete change found |
| `src/gameplay/collision_filter.rs` | 148 | 0 | 0 | 0 | 1 | 0 | 0 | No concrete change found |
| `src/gameplay/collision_hit.rs` | 72 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/collision_queries.rs` | 242 | 0 | 1 | 0 | 6 | 7 | 0 | panic sites reviewed |
| `src/gameplay/collision_settings.rs` | 69 | 0 | 0 | 0 | 1 | 1 | 0 | No concrete change found |
| `src/gameplay/collision_user_data.rs` | 35 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/collision_user_data/velocity.rs` | 106 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/collision_user_data/velocity/context.rs` | 74 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/component_state.rs` | 314 | 0 | 0 | 0 | 2 | 4 | 0 | No concrete change found |
| `src/gameplay/component_state/declaration.rs` | 42 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/component_state/dependencies.rs` | 116 | 0 | 0 | 0 | 0 | 10 | 0 | No concrete change found |
| `src/gameplay/component_state/entity.rs` | 219 | 0 | 0 | 0 | 4 | 2 | 0 | No concrete change found |
| `src/gameplay/component_state/entity_lookup.rs` | 92 | 0 | 0 | 0 | 1 | 4 | 0 | No concrete change found |
| `src/gameplay/component_state/entity_setup.rs` | 76 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/component_state/lifecycle.rs` | 646 | 0 | 0 | 0 | 6 | 13 | 0 | No concrete change found |
| `src/gameplay/component_state/lifecycle/startup_abort.rs` | 100 | 0 | 0 | 0 | 0 | 5 | 0 | No concrete change found |
| `src/gameplay/component_state/order.rs` | 37 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/component_state/pool.rs` | 185 | 0 | 3 | 0 | 1 | 5 | 0 | Changed during exhaustive pass: Removed unused component_and_roster_mut |
| `src/gameplay/component_state/roster.rs` | 172 | 0 | 0 | 0 | 0 | 5 | 0 | Changed during exhaustive pass: Removed unused validate_schedule |
| `src/gameplay/component_state/scoped_release.rs` | 174 | 0 | 0 | 0 | 4 | 4 | 0 | No concrete change found |
| `src/gameplay/component_state/types.rs` | 178 | 0 | 0 | 1 | 0 | 3 | 0 | Changed during exhaustive pass: Preserved lazy component loading while removing unwrap clone path |
| `src/gameplay/component_state/updates.rs` | 219 | 0 | 0 | 0 | 2 | 8 | 0 | No concrete change found |
| `src/gameplay/compound_query.rs` | 151 | 0 | 0 | 0 | 3 | 3 | 0 | No concrete change found |
| `src/gameplay/compound_query/instance.rs` | 103 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/compound_query/prepare.rs` | 80 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/compressed_mesh_query.rs` | 351 | 0 | 6 | 0 | 4 | 4 | 0 | panic sites reviewed |
| `src/gameplay/compressed_mesh_query/capsule_ray.rs` | 184 | 0 | 2 | 0 | 0 | 1 | 0 | panic sites reviewed |
| `src/gameplay/compressed_mesh_query/convex_ray.rs` | 57 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/compressed_mesh_query/triangle.rs` | 133 | 0 | 1 | 0 | 0 | 2 | 0 | panic sites reviewed |
| `src/gameplay/constraint.rs` | 44 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/constraint_links.rs` | 79 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/constraint_solver.rs` | 337 | 2 | 0 | 0 | 0 | 1 | 0 | unsafe reviewed |
| `src/gameplay/constraint_solver/angular.rs` | 233 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/atom_stack.rs` | 456 | 2 | 1 | 0 | 3 | 10 | 0 | unsafe reviewed |
| `src/gameplay/constraint_solver/ball_socket.rs` | 318 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/contact.rs` | 267 | 2 | 0 | 0 | 2 | 3 | 0 | unsafe reviewed |
| `src/gameplay/constraint_solver/contact/build.rs` | 341 | 0 | 0 | 0 | 2 | 3 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/contact/correspondence.rs` | 162 | 0 | 0 | 0 | 1 | 7 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/contact/material.rs` | 67 | 0 | 0 | 0 | 1 | 0 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/contact/reconstruction.rs` | 121 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/contact/restitution.rs` | 110 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/joint.rs` | 427 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/joint_atoms.rs` | 291 | 0 | 0 | 0 | 0 | 7 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/linear.rs` | 21 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/constraint_solver/motion.rs` | 187 | 1 | 0 | 0 | 0 | 3 | 0 | unsafe reviewed |
| `src/gameplay/constraint_solver/step.rs` | 181 | 0 | 0 | 0 | 2 | 1 | 0 | No concrete change found |
| `src/gameplay/controller_feedback.rs` | 41 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/convex_support.rs` | 147 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/convex_support/contact_capsule.rs` | 127 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/convex_support/contact_faces.rs` | 401 | 0 | 0 | 0 | 0 | 9 | 0 | No concrete change found |
| `src/gameplay/convex_support/contact_faces_support.rs` | 247 | 0 | 0 | 0 | 0 | 11 | 0 | No concrete change found |
| `src/gameplay/convex_support/distance.rs` | 63 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/convex_support/faces.rs` | 99 | 1 | 0 | 0 | 0 | 2 | 0 | unsafe reviewed |
| `src/gameplay/convex_support/feature_query.rs` | 176 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/convex_support/horizon.rs` | 114 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/convex_support/hull.rs` | 220 | 0 | 1 | 0 | 0 | 6 | 0 | panic sites reviewed |
| `src/gameplay/convex_support/manifold.rs` | 291 | 1 | 0 | 0 | 0 | 13 | 0 | unsafe reviewed |
| `src/gameplay/convex_support/pair_distance.rs` | 589 | 0 | 0 | 0 | 3 | 6 | 0 | No concrete change found |
| `src/gameplay/convex_support/penetration.rs` | 56 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/convex_support/point_distance.rs` | 80 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/convex_support/point_distance/simplex.rs` | 233 | 1 | 0 | 0 | 0 | 2 | 0 | unsafe reviewed |
| `src/gameplay/convex_support/ray.rs` | 157 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/convex_support/scaled_bounds.rs` | 49 | 0 | 0 | 0 | 0 | 5 | 0 | No concrete change found |
| `src/gameplay/convex_support/scaling.rs` | 79 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/convex_support/seed.rs` | 200 | 0 | 0 | 0 | 1 | 1 | 0 | No concrete change found |
| `src/gameplay/convex_support/solver.rs` | 159 | 0 | 0 | 0 | 2 | 4 | 0 | No concrete change found |
| `src/gameplay/convex_support/vertices.rs` | 92 | 0 | 0 | 0 | 1 | 2 | 0 | No concrete change found |
| `src/gameplay/damage.rs` | 507 | 0 | 0 | 0 | 4 | 6 | 0 | No concrete change found |
| `src/gameplay/damage_zone.rs` | 207 | 0 | 0 | 0 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/deactivation.rs` | 366 | 2 | 2 | 0 | 0 | 2 | 0 | unsafe reviewed |
| `src/gameplay/deactivation/contacts.rs` | 45 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/deactivation/islands.rs` | 381 | 0 | 0 | 0 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/deactivation/notifications.rs` | 192 | 0 | 3 | 0 | 0 | 10 | 0 | panic sites reviewed |
| `src/gameplay/effects.rs` | 44 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/effects/camera_shake.rs` | 279 | 0 | 0 | 0 | 3 | 10 | 0 | No concrete change found |
| `src/gameplay/effects/contact_instances.rs` | 107 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/effects/curve.rs` | 286 | 0 | 0 | 0 | 1 | 10 | 0 | No concrete change found |
| `src/gameplay/effects/decal.rs` | 279 | 0 | 0 | 0 | 1 | 4 | 0 | No concrete change found |
| `src/gameplay/effects/entity_node.rs` | 35 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/effects/envelope.rs` | 165 | 0 | 0 | 0 | 2 | 3 | 0 | No concrete change found |
| `src/gameplay/effects/environment.rs` | 132 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/effects/fov.rs` | 57 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/effects/gameplay.rs` | 43 | 0 | 0 | 0 | 1 | 0 | 0 | No concrete change found |
| `src/gameplay/effects/graph.rs` | 1395 | 0 | 9 | 9 | 22 | 16 | 0 | Changed during exhaustive pass: Replaced guarded sound-event unwrap with explicit error |
| `src/gameplay/effects/groups.rs` | 57 | 0 | 0 | 0 | 1 | 0 | 0 | No concrete change found |
| `src/gameplay/effects/instances.rs` | 713 | 0 | 16 | 22 | 6 | 35 | 0 | panic sites reviewed |
| `src/gameplay/effects/light.rs` | 191 | 0 | 0 | 0 | 0 | 8 | 0 | No concrete change found |
| `src/gameplay/effects/parameters.rs` | 89 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/effects/particle.rs` | 316 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/effects/pool.rs` | 155 | 0 | 0 | 0 | 0 | 5 | 0 | No concrete change found |
| `src/gameplay/effects/rumble.rs` | 241 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/effects/screen_distortion.rs` | 169 | 0 | 1 | 0 | 1 | 3 | 0 | panic sites reviewed |
| `src/gameplay/effects/screen_fade.rs` | 93 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/effects/screen_quad.rs` | 47 | 0 | 0 | 1 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/effects/sound.rs` | 108 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/effects/sound/handle.rs` | 205 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/effects/sound/systems.rs` | 158 | 0 | 0 | 0 | 0 | 7 | 0 | No concrete change found |
| `src/gameplay/effects/spawner.rs` | 138 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/effects/standard_events.rs` | 94 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/effects/story_flags.rs` | 64 | 0 | 0 | 0 | 2 | 0 | 0 | No concrete change found |
| `src/gameplay/effects/timing.rs` | 67 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/effects/values.rs` | 93 | 0 | 0 | 1 | 2 | 0 | 0 | No concrete change found |
| `src/gameplay/effects/variables.rs` | 180 | 0 | 0 | 2 | 8 | 2 | 0 | No concrete change found |
| `src/gameplay/effects/vector_curve.rs` | 213 | 0 | 0 | 0 | 0 | 6 | 0 | No concrete change found |
| `src/gameplay/effects/world_component.rs` | 106 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/effects/world_node.rs` | 164 | 0 | 0 | 0 | 1 | 2 | 0 | No concrete change found |
| `src/gameplay/entity_admission.rs` | 24 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/entity_events.rs` | 438 | 0 | 1 | 0 | 3 | 11 | 0 | panic sites reviewed |
| `src/gameplay/entity_lifetime.rs` | 859 | 0 | 6 | 2 | 3 | 28 | 0 | panic sites reviewed |
| `src/gameplay/entity_lifetime/observers.rs` | 218 | 0 | 3 | 0 | 0 | 2 | 0 | panic sites reviewed |
| `src/gameplay/entity_lod.rs` | 140 | 0 | 0 | 0 | 2 | 3 | 0 | No concrete change found |
| `src/gameplay/entity_release.rs` | 280 | 0 | 0 | 0 | 5 | 3 | 0 | No concrete change found |
| `src/gameplay/event_gate.rs` | 52 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/event_graph.rs` | 419 | 0 | 0 | 0 | 7 | 5 | 0 | No concrete change found |
| `src/gameplay/explosions.rs` | 180 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/faction_manager.rs` | 210 | 0 | 0 | 8 | 0 | 10 | 0 | Changed during exhaustive pass: Removed unused relationship mutation API and dead baseline field |
| `src/gameplay/faction_registry.rs` | 443 | 0 | 0 | 14 | 6 | 13 | 0 | No concrete change found |
| `src/gameplay/game_clock.rs` | 597 | 0 | 4 | 0 | 1 | 17 | 0 | panic sites reviewed |
| `src/gameplay/game_clock_runtime.rs` | 884 | 0 | 0 | 15 | 1 | 9 | 0 | No concrete change found |
| `src/gameplay/game_logic.rs` | 321 | 0 | 1 | 0 | 1 | 12 | 0 | panic sites reviewed |
| `src/gameplay/gameflow.rs` | 443 | 0 | 0 | 6 | 7 | 6 | 0 | No concrete change found |
| `src/gameplay/gameflow/program.rs` | 902 | 0 | 0 | 11 | 16 | 11 | 0 | Changed during exhaustive pass: Replaced marker index unwraps with conditional branches |
| `src/gameplay/grenade.rs` | 182 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/havok_fx.rs` | 147 | 0 | 0 | 0 | 0 | 5 | 0 | No concrete change found |
| `src/gameplay/havok_fx/allocator.rs` | 121 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/havok_fx/convex_hull.rs` | 1639 | 0 | 2 | 1 | 1 | 65 | 0 | panic sites reviewed |
| `src/gameplay/havok_fx/convex_hull/geometry.rs` | 257 | 0 | 0 | 0 | 1 | 18 | 0 | No concrete change found |
| `src/gameplay/havok_fx/dynamic_collide.rs` | 955 | 0 | 1 | 0 | 4 | 15 | 0 | panic sites reviewed |
| `src/gameplay/havok_fx/integrate.rs` | 231 | 0 | 0 | 0 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/havok_fx/packed.rs` | 45 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/havok_fx/physics_collide.rs` | 491 | 2 | 0 | 0 | 1 | 13 | 0 | unsafe reviewed |
| `src/gameplay/havok_fx/solve_contacts.rs` | 458 | 0 | 0 | 0 | 1 | 6 | 0 | No concrete change found |
| `src/gameplay/havok_fx/solve_convex_contacts.rs` | 896 | 2 | 3 | 0 | 1 | 23 | 0 | unsafe reviewed |
| `src/gameplay/havok_fx/solve_self_contacts.rs` | 372 | 0 | 3 | 0 | 0 | 13 | 0 | panic sites reviewed |
| `src/gameplay/havok_fx/spatial_partition.rs` | 291 | 0 | 0 | 0 | 1 | 18 | 0 | No concrete change found |
| `src/gameplay/havok_fx/world_collide.rs` | 152 | 0 | 0 | 0 | 2 | 2 | 0 | No concrete change found |
| `src/gameplay/interaction_definition.rs` | 199 | 0 | 1 | 0 | 3 | 4 | 0 | Changed during exhaustive pass: Removed unused flags and record-selection types |
| `src/gameplay/interaction_enums.rs` | 138 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/interaction_sensor.rs` | 166 | 0 | 0 | 0 | 0 | 8 | 0 | No concrete change found |
| `src/gameplay/loot_component.rs` | 51 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/machinery.rs` | 168 | 1 | 0 | 0 | 1 | 1 | 0 | unsafe reviewed |
| `src/gameplay/machinery_world.rs` | 1207 | 0 | 2 | 12 | 8 | 50 | 0 | panic sites reviewed |
| `src/gameplay/machinery_world/atoms.rs` | 9 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/map_info.rs` | 249 | 0 | 2 | 7 | 2 | 8 | 0 | panic sites reviewed |
| `src/gameplay/materials.rs` | 362 | 0 | 0 | 0 | 1 | 4 | 0 | Changed during exhaustive pass: Removed unused declaration_revision and C-string panic path |
| `src/gameplay/message_box.rs` | 264 | 0 | 0 | 1 | 4 | 1 | 0 | No concrete change found |
| `src/gameplay/midnight_timing.rs` | 87 | 0 | 0 | 0 | 1 | 2 | 0 | No concrete change found |
| `src/gameplay/mod.rs` | 130 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/motion.rs` | 73 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/motion/body_pose.rs` | 145 | 1 | 0 | 0 | 0 | 0 | 0 | unsafe reviewed |
| `src/gameplay/motion/velocity_frame.rs` | 22 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/motion_curve.rs` | 70 | 0 | 0 | 0 | 1 | 0 | 0 | Changed during exhaustive pass: Handled empty key arrays without indexing or unwrap |
| `src/gameplay/motion_info.rs` | 130 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/motion_mass.rs` | 101 | 0 | 4 | 0 | 0 | 3 | 0 | panic sites reviewed |
| `src/gameplay/motion_properties.rs` | 306 | 0 | 0 | 0 | 2 | 7 | 0 | No concrete change found |
| `src/gameplay/motion_requests.rs` | 141 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/motion_storage.rs` | 197 | 0 | 4 | 0 | 0 | 1 | 0 | panic sites reviewed |
| `src/gameplay/motion_timespaces.rs` | 218 | 0 | 0 | 0 | 0 | 12 | 0 | No concrete change found |
| `src/gameplay/music/declaration.rs` | 142 | 0 | 0 | 3 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/music/mod.rs` | 194 | 0 | 0 | 1 | 2 | 4 | 0 | No concrete change found |
| `src/gameplay/music/requests.rs` | 123 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/name_pool.rs` | 169 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/navigation.rs` | 889 | 0 | 7 | 7 | 7 | 40 | 0 | panic sites reviewed |
| `src/gameplay/occluded_sensor.rs` | 269 | 0 | 0 | 0 | 0 | 11 | 0 | No concrete change found |
| `src/gameplay/options/audio.rs` | 79 | 0 | 0 | 1 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/options/controls.rs` | 395 | 0 | 0 | 3 | 6 | 11 | 0 | No concrete change found |
| `src/gameplay/options/decl.rs` | 269 | 0 | 0 | 0 | 5 | 5 | 0 | No concrete change found |
| `src/gameplay/options/gameplay.rs` | 660 | 0 | 1 | 9 | 4 | 16 | 0 | panic sites reviewed |
| `src/gameplay/options/mod.rs` | 689 | 0 | 0 | 3 | 21 | 8 | 0 | No concrete change found |
| `src/gameplay/options/tables.rs` | 240 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/options/visuals.rs` | 1333 | 0 | 0 | 14 | 16 | 38 | 0 | No concrete change found |
| `src/gameplay/particles.rs` | 251 | 0 | 0 | 0 | 1 | 4 | 0 | No concrete change found |
| `src/gameplay/particles/attractor.rs` | 221 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/particles/beam.rs` | 757 | 0 | 0 | 0 | 2 | 22 | 0 | No concrete change found |
| `src/gameplay/particles/beam_noise.rs` | 94 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/particles/beam_system.rs` | 279 | 0 | 0 | 0 | 0 | 7 | 0 | No concrete change found |
| `src/gameplay/particles/emitter.rs` | 435 | 0 | 0 | 0 | 0 | 11 | 0 | No concrete change found |
| `src/gameplay/particles/events.rs` | 171 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/particles/field.rs` | 265 | 0 | 0 | 0 | 2 | 4 | 0 | No concrete change found |
| `src/gameplay/particles/fx_event.rs` | 275 | 0 | 0 | 1 | 2 | 5 | 0 | No concrete change found |
| `src/gameplay/particles/havok_stage.rs` | 1475 | 0 | 1 | 3 | 11 | 43 | 0 | panic sites reviewed |
| `src/gameplay/particles/mesh.rs` | 276 | 0 | 0 | 0 | 2 | 2 | 0 | No concrete change found |
| `src/gameplay/particles/mesh_appearance.rs` | 153 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/particles/orientation.rs` | 193 | 0 | 0 | 0 | 3 | 1 | 0 | No concrete change found |
| `src/gameplay/particles/parameters.rs` | 206 | 0 | 0 | 0 | 0 | 5 | 0 | No concrete change found |
| `src/gameplay/particles/periodic.rs` | 157 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/particles/pose.rs` | 107 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/particles/ribbon.rs` | 462 | 0 | 0 | 0 | 0 | 14 | 0 | No concrete change found |
| `src/gameplay/particles/shape_spawn.rs` | 126 | 0 | 1 | 0 | 1 | 1 | 0 | panic sites reviewed |
| `src/gameplay/particles/simulation.rs` | 884 | 0 | 0 | 2 | 1 | 26 | 0 | No concrete change found |
| `src/gameplay/particles/space.rs` | 78 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/particles/spawn.rs` | 223 | 0 | 0 | 0 | 1 | 4 | 0 | No concrete change found |
| `src/gameplay/particles/sprite.rs` | 304 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/particles/stage.rs` | 308 | 0 | 0 | 0 | 1 | 10 | 0 | No concrete change found |
| `src/gameplay/particles/timing.rs` | 100 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/particles/trail.rs` | 585 | 0 | 0 | 0 | 1 | 10 | 0 | No concrete change found |
| `src/gameplay/particles/trail/strip.rs` | 526 | 0 | 1 | 0 | 3 | 8 | 0 | panic sites reviewed |
| `src/gameplay/particles/trail_system.rs` | 276 | 0 | 0 | 0 | 0 | 7 | 0 | No concrete change found |
| `src/gameplay/pause_state.rs` | 584 | 0 | 0 | 4 | 9 | 19 | 0 | No concrete change found |
| `src/gameplay/physics_actor.rs` | 405 | 0 | 0 | 0 | 6 | 9 | 0 | No concrete change found |
| `src/gameplay/physics_actor/basic_body.rs` | 77 | 0 | 0 | 0 | 2 | 3 | 0 | No concrete change found |
| `src/gameplay/physics_actor/body_frame.rs` | 111 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/physics_actor/post_update.rs` | 295 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/physics_actor/pre_update.rs` | 144 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/physics_world.rs` | 25 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/physics_world/body_activation_events.rs` | 129 | 0 | 2 | 0 | 0 | 1 | 0 | panic sites reviewed |
| `src/gameplay/physics_world/body_creation.rs` | 388 | 0 | 0 | 1 | 1 | 2 | 0 | No concrete change found |
| `src/gameplay/physics_world/command_buffer.rs` | 270 | 8 | 2 | 0 | 0 | 10 | 0 | unsafe reviewed |
| `src/gameplay/physics_world/commands.rs` | 238 | 0 | 2 | 0 | 5 | 2 | 0 | panic sites reviewed |
| `src/gameplay/physics_world/contact_geometry.rs` | 814 | 1 | 7 | 0 | 5 | 11 | 0 | unsafe reviewed |
| `src/gameplay/physics_world/contact_modes.rs` | 101 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/physics_world/contact_modes/validation.rs` | 205 | 0 | 1 | 0 | 1 | 5 | 0 | panic sites reviewed |
| `src/gameplay/physics_world/contacts.rs` | 1179 | 0 | 3 | 0 | 1 | 31 | 0 | Changed during exhaustive pass: Removed unused callback state accessors |
| `src/gameplay/physics_world/context.rs` | 195 | 0 | 0 | 0 | 0 | 5 | 0 | No concrete change found |
| `src/gameplay/physics_world/events.rs` | 329 | 0 | 0 | 0 | 1 | 6 | 0 | No concrete change found |
| `src/gameplay/physics_world/info.rs` | 137 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/physics_world/motion_creation.rs` | 49 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/physics_world/publication.rs` | 630 | 0 | 11 | 0 | 3 | 6 | 0 | panic sites reviewed |
| `src/gameplay/physics_world/publication/deactivation.rs` | 100 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/physics_world/publication/material.rs` | 109 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/physics_world/publication/transform.rs` | 205 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/physics_world/publication/velocity.rs` | 172 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/physics_world/storage.rs` | 994 | 0 | 16 | 1 | 1 | 5 | 0 | Changed during exhaustive pass: Removed unused motion-property removal and WorldStorage release methods |
| `src/gameplay/physics_world/storage/body_policy.rs` | 168 | 0 | 0 | 0 | 2 | 0 | 0 | Changed during exhaustive pass: Removed unused set_body_motion_properties |
| `src/gameplay/physics_world/storage/collision_pairs.rs` | 187 | 0 | 2 | 1 | 1 | 6 | 0 | Changed during exhaustive pass: Removed unused retire_ignore |
| `src/gameplay/physics_world/storage/joints.rs` | 996 | 0 | 4 | 0 | 6 | 13 | 0 | Changed during exhaustive pass: Removed unused validate_no_joints |
| `src/gameplay/physics_world/storage/material_sources.rs` | 95 | 0 | 0 | 0 | 1 | 2 | 0 | No concrete change found |
| `src/gameplay/physics_world/storage/motion_type.rs` | 441 | 0 | 4 | 0 | 4 | 1 | 0 | panic sites reviewed |
| `src/gameplay/physics_world/storage/simulation.rs` | 577 | 0 | 1 | 0 | 0 | 15 | 0 | panic sites reviewed |
| `src/gameplay/physics_world/thread_policy.rs` | 42 | 1 | 0 | 0 | 0 | 1 | 0 | unsafe reviewed |
| `src/gameplay/physics_world/trigger_events.rs` | 199 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/physics_world/update_queue.rs` | 371 | 0 | 6 | 0 | 2 | 8 | 0 | panic sites reviewed |
| `src/gameplay/pickable_component.rs` | 117 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/player/adrenaline.rs` | 41 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/player/animation.rs` | 832 | 0 | 0 | 11 | 10 | 22 | 0 | No concrete change found |
| `src/gameplay/player/arms.rs` | 293 | 0 | 0 | 9 | 2 | 12 | 0 | No concrete change found |
| `src/gameplay/player/body.rs` | 830 | 0 | 2 | 8 | 9 | 23 | 0 | panic sites reviewed |
| `src/gameplay/player/body/grapple.rs` | 135 | 0 | 0 | 1 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/player/body_parts.rs` | 51 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/player/breath_audio.rs` | 96 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/player/camera.rs` | 596 | 0 | 0 | 0 | 3 | 9 | 0 | No concrete change found |
| `src/gameplay/player/carrying.rs` | 424 | 0 | 0 | 5 | 2 | 3 | 0 | No concrete change found |
| `src/gameplay/player/chaos.rs` | 72 | 0 | 0 | 0 | 1 | 1 | 0 | No concrete change found |
| `src/gameplay/player/character_proxy.rs` | 660 | 0 | 0 | 0 | 2 | 19 | 0 | No concrete change found |
| `src/gameplay/player/combat.rs` | 355 | 0 | 0 | 0 | 4 | 6 | 0 | No concrete change found |
| `src/gameplay/player/combat_fx.rs` | 336 | 0 | 0 | 3 | 1 | 13 | 0 | No concrete change found |
| `src/gameplay/player/consumables.rs` | 114 | 0 | 0 | 2 | 2 | 1 | 0 | No concrete change found |
| `src/gameplay/player/controller.rs` | 422 | 0 | 0 | 0 | 1 | 6 | 0 | No concrete change found |
| `src/gameplay/player/damage.rs` | 85 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/player/decls.rs` | 1150 | 0 | 0 | 8 | 20 | 22 | 0 | No concrete change found |
| `src/gameplay/player/diagnostics.rs` | 130 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/player/equipment.rs` | 162 | 0 | 0 | 2 | 3 | 2 | 0 | No concrete change found |
| `src/gameplay/player/equipment_attachment.rs` | 96 | 0 | 0 | 0 | 2 | 0 | 0 | No concrete change found |
| `src/gameplay/player/equipment_states.rs` | 507 | 0 | 0 | 10 | 4 | 14 | 0 | No concrete change found |
| `src/gameplay/player/equipment_states/default_animation.rs` | 45 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/player/footsteps.rs` | 105 | 0 | 0 | 2 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/player/grapple.rs` | 1493 | 0 | 1 | 1 | 7 | 16 | 0 | panic sites reviewed |
| `src/gameplay/player/grapple_catch.rs` | 290 | 0 | 0 | 2 | 3 | 0 | 0 | No concrete change found |
| `src/gameplay/player/grapple_state.rs` | 401 | 0 | 0 | 4 | 6 | 0 | 0 | No concrete change found |
| `src/gameplay/player/health.rs` | 174 | 0 | 0 | 0 | 1 | 4 | 0 | No concrete change found |
| `src/gameplay/player/hit_reaction.rs` | 84 | 0 | 0 | 1 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/player/impulses.rs` | 74 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/player/mana.rs` | 109 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/player/melee.rs` | 256 | 0 | 0 | 0 | 3 | 1 | 0 | No concrete change found |
| `src/gameplay/player/midnight.rs` | 1061 | 0 | 5 | 28 | 11 | 45 | 0 | panic sites reviewed |
| `src/gameplay/player/midnight/animation_sounds.rs` | 146 | 0 | 0 | 3 | 2 | 16 | 0 | No concrete change found |
| `src/gameplay/player/mod.rs` | 1898 | 0 | 0 | 14 | 18 | 44 | 0 | No concrete change found |
| `src/gameplay/player/physics.rs` | 966 | 0 | 4 | 4 | 2 | 11 | 0 | panic sites reviewed |
| `src/gameplay/player/power_states.rs` | 532 | 0 | 0 | 1 | 6 | 4 | 0 | No concrete change found |
| `src/gameplay/player/power_wheel.rs` | 17 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/player/read_note.rs` | 55 | 0 | 0 | 1 | 1 | 0 | 0 | No concrete change found |
| `src/gameplay/player/sensors.rs` | 968 | 0 | 0 | 0 | 5 | 18 | 0 | No concrete change found |
| `src/gameplay/player/shape.rs` | 137 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/player/simplex_solver.rs` | 358 | 0 | 0 | 0 | 1 | 8 | 0 | No concrete change found |
| `src/gameplay/player/slash_rules.rs` | 90 | 0 | 0 | 1 | 2 | 2 | 0 | No concrete change found |
| `src/gameplay/player/states.rs` | 4430 | 0 | 4 | 29 | 30 | 56 | 0 | panic sites reviewed |
| `src/gameplay/player/states/play_heart_bark.rs` | 136 | 0 | 0 | 1 | 2 | 1 | 0 | No concrete change found |
| `src/gameplay/player/states/throw_weapon_state.rs` | 120 | 0 | 0 | 3 | 3 | 2 | 0 | No concrete change found |
| `src/gameplay/player/states/use_heart.rs` | 112 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/player/swimming.rs` | 282 | 0 | 0 | 0 | 1 | 10 | 0 | No concrete change found |
| `src/gameplay/player/weapons.rs` | 659 | 0 | 2 | 8 | 11 | 8 | 0 | panic sites reviewed |
| `src/gameplay/player/weapons/heart.rs` | 312 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/player/weapons/heart/barks.rs` | 280 | 0 | 0 | 2 | 2 | 11 | 0 | No concrete change found |
| `src/gameplay/player/weapons/heart/sensor.rs` | 195 | 0 | 0 | 0 | 2 | 3 | 0 | No concrete change found |
| `src/gameplay/player/weapons/shooting.rs` | 138 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/player/weapons/throwable.rs` | 425 | 0 | 2 | 4 | 4 | 3 | 0 | panic sites reviewed |
| `src/gameplay/player/world_pickup.rs` | 202 | 0 | 0 | 0 | 4 | 5 | 0 | No concrete change found |
| `src/gameplay/player_statistics.rs` | 154 | 0 | 0 | 1 | 3 | 6 | 0 | No concrete change found |
| `src/gameplay/point_query.rs` | 190 | 0 | 0 | 0 | 2 | 3 | 0 | No concrete change found |
| `src/gameplay/point_query/insertion.rs` | 94 | 0 | 0 | 0 | 1 | 1 | 0 | No concrete change found |
| `src/gameplay/polytope_query.rs` | 217 | 1 | 0 | 0 | 0 | 6 | 0 | unsafe reviewed |
| `src/gameplay/polytope_query/ray.rs` | 141 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/power_wheel.rs` | 81 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/powers.rs` | 154 | 0 | 0 | 0 | 1 | 4 | 0 | No concrete change found |
| `src/gameplay/powers/action.rs` | 68 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/powers/blast.rs` | 499 | 0 | 2 | 0 | 11 | 8 | 0 | panic sites reviewed |
| `src/gameplay/powers/dark_vision.rs` | 400 | 0 | 0 | 0 | 3 | 7 | 0 | No concrete change found |
| `src/gameplay/powers/far_reach.rs` | 299 | 0 | 1 | 1 | 1 | 3 | 0 | panic sites reviewed |
| `src/gameplay/powers/traversal.rs` | 448 | 0 | 2 | 0 | 5 | 7 | 0 | panic sites reviewed |
| `src/gameplay/powers/windblast.rs` | 42 | 0 | 0 | 0 | 1 | 0 | 0 | No concrete change found |
| `src/gameplay/powers/world_effects.rs` | 253 | 0 | 0 | 0 | 3 | 4 | 0 | No concrete change found |
| `src/gameplay/projectiles.rs` | 673 | 0 | 0 | 0 | 1 | 7 | 0 | No concrete change found |
| `src/gameplay/ray_query.rs` | 243 | 0 | 0 | 0 | 2 | 4 | 0 | No concrete change found |
| `src/gameplay/reference_frame.rs` | 461 | 0 | 0 | 0 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/reference_frame/basis.rs` | 97 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/reference_frame/joints.rs` | 148 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/rigid_body.rs` | 133 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/save_list.rs` | 359 | 0 | 0 | 0 | 9 | 8 | 0 | No concrete change found |
| `src/gameplay/scene_animation.rs` | 102 | 0 | 0 | 3 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/scene_motion.rs` | 582 | 0 | 2 | 1 | 4 | 28 | 0 | panic sites reviewed |
| `src/gameplay/shape_cast.rs` | 366 | 0 | 2 | 0 | 2 | 16 | 0 | panic sites reviewed |
| `src/gameplay/shape_convex_query.rs` | 472 | 0 | 2 | 0 | 4 | 6 | 0 | panic sites reviewed |
| `src/gameplay/shape_convex_query/closest.rs` | 241 | 0 | 2 | 0 | 2 | 1 | 0 | panic sites reviewed |
| `src/gameplay/shape_convex_query/mesh.rs` | 220 | 0 | 5 | 0 | 0 | 3 | 0 | panic sites reviewed |
| `src/gameplay/shape_point_query.rs` | 585 | 0 | 1 | 0 | 6 | 5 | 0 | panic sites reviewed |
| `src/gameplay/shape_point_query/mesh.rs` | 99 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/shape_ray_query.rs` | 617 | 0 | 0 | 0 | 4 | 4 | 0 | No concrete change found |
| `src/gameplay/shape_registry.rs` | 229 | 0 | 0 | 0 | 1 | 5 | 0 | No concrete change found |
| `src/gameplay/shape_tags.rs` | 67 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/shape_transform.rs` | 125 | 0 | 0 | 0 | 0 | 9 | 0 | No concrete change found |
| `src/gameplay/shape_transform/rotation.rs` | 190 | 2 | 0 | 0 | 0 | 2 | 0 | unsafe reviewed |
| `src/gameplay/signal.rs` | 187 | 0 | 5 | 0 | 2 | 7 | 0 | Changed during exhaustive pass: Removed unused has_pending_emission |
| `src/gameplay/sound.rs` | 113 | 0 | 0 | 0 | 2 | 2 | 0 | No concrete change found |
| `src/gameplay/sound/acoustic_world.rs` | 340 | 0 | 0 | 0 | 2 | 9 | 0 | No concrete change found |
| `src/gameplay/sound/activity.rs` | 115 | 0 | 0 | 2 | 0 | 7 | 0 | No concrete change found |
| `src/gameplay/sound/admission.rs` | 99 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/sound/auxiliary.rs` | 132 | 0 | 0 | 1 | 0 | 8 | 0 | No concrete change found |
| `src/gameplay/sound/bark_history.rs` | 15 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/sound/bus_effects.rs` | 113 | 0 | 0 | 2 | 6 | 5 | 0 | No concrete change found |
| `src/gameplay/sound/component.rs` | 128 | 0 | 0 | 0 | 1 | 5 | 0 | No concrete change found |
| `src/gameplay/sound/containers.rs` | 196 | 0 | 0 | 0 | 2 | 7 | 0 | No concrete change found |
| `src/gameplay/sound/containers/continuation.rs` | 209 | 0 | 1 | 7 | 6 | 10 | 0 | panic sites reviewed |
| `src/gameplay/sound/containers/timing.rs` | 64 | 0 | 0 | 0 | 1 | 1 | 0 | No concrete change found |
| `src/gameplay/sound/delay.rs` | 79 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/sound/ducking.rs` | 224 | 0 | 0 | 1 | 1 | 11 | 0 | No concrete change found |
| `src/gameplay/sound/environment.rs` | 118 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/sound/filters.rs` | 143 | 0 | 0 | 0 | 2 | 1 | 0 | No concrete change found |
| `src/gameplay/sound/filters/biquad.rs` | 137 | 0 | 0 | 0 | 1 | 3 | 0 | No concrete change found |
| `src/gameplay/sound/gain.rs` | 42 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/sound/listener.rs` | 82 | 0 | 0 | 0 | 2 | 1 | 0 | No concrete change found |
| `src/gameplay/sound/looping.rs` | 110 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/sound/matrix_reverb.rs` | 122 | 0 | 3 | 0 | 3 | 4 | 0 | panic sites reviewed |
| `src/gameplay/sound/matrix_reverb/processor.rs` | 144 | 0 | 0 | 0 | 3 | 12 | 0 | No concrete change found |
| `src/gameplay/sound/mix.rs` | 459 | 0 | 0 | 1 | 2 | 21 | 0 | No concrete change found |
| `src/gameplay/sound/music.rs` | 6 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/sound/music/branch.rs` | 109 | 0 | 0 | 0 | 6 | 3 | 0 | No concrete change found |
| `src/gameplay/sound/music/decision.rs` | 82 | 0 | 5 | 0 | 1 | 2 | 0 | panic sites reviewed |
| `src/gameplay/sound/music/playlist.rs` | 105 | 0 | 1 | 0 | 0 | 4 | 0 | panic sites reviewed |
| `src/gameplay/sound/music/timing.rs` | 90 | 0 | 4 | 0 | 3 | 0 | 0 | panic sites reviewed |
| `src/gameplay/sound/music_clip.rs` | 69 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/sound/objects.rs` | 16 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/sound/panning.rs` | 216 | 0 | 0 | 0 | 1 | 16 | 0 | No concrete change found |
| `src/gameplay/sound/paths.rs` | 458 | 0 | 2 | 0 | 1 | 4 | 0 | panic sites reviewed |
| `src/gameplay/sound/playing.rs` | 159 | 0 | 0 | 1 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/sound/positions.rs` | 91 | 0 | 0 | 0 | 1 | 5 | 0 | No concrete change found |
| `src/gameplay/sound/propagation.rs` | 139 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/sound/properties.rs` | 34 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/sound/resampler.rs` | 99 | 0 | 0 | 0 | 1 | 1 | 0 | No concrete change found |
| `src/gameplay/sound/room_reverb.rs` | 258 | 0 | 2 | 0 | 4 | 9 | 0 | panic sites reviewed |
| `src/gameplay/sound/room_reverb/early.rs` | 92 | 0 | 2 | 0 | 0 | 7 | 0 | panic sites reviewed |
| `src/gameplay/sound/room_reverb/feedback.rs` | 98 | 0 | 0 | 0 | 0 | 7 | 0 | No concrete change found |
| `src/gameplay/sound/room_reverb/late.rs` | 144 | 0 | 0 | 0 | 0 | 11 | 0 | No concrete change found |
| `src/gameplay/sound/room_reverb/processor.rs` | 170 | 0 | 0 | 6 | 2 | 7 | 0 | No concrete change found |
| `src/gameplay/sound/room_reverb/tone.rs` | 103 | 0 | 0 | 0 | 3 | 9 | 0 | No concrete change found |
| `src/gameplay/sound/silence.rs` | 83 | 0 | 1 | 0 | 1 | 1 | 0 | panic sites reviewed |
| `src/gameplay/sound/spatial.rs` | 135 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/sound/states.rs` | 323 | 0 | 0 | 2 | 0 | 13 | 0 | No concrete change found |
| `src/gameplay/sound/switches.rs` | 192 | 0 | 1 | 1 | 1 | 8 | 0 | panic sites reviewed |
| `src/gameplay/sound/tail.rs` | 48 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/sound/volume_control.rs` | 154 | 0 | 0 | 0 | 0 | 3 | 0 | No concrete change found |
| `src/gameplay/space_cells.rs` | 74 | 0 | 0 | 0 | 1 | 2 | 0 | No concrete change found |
| `src/gameplay/throwable.rs` | 267 | 0 | 0 | 0 | 0 | 4 | 0 | No concrete change found |
| `src/gameplay/trigger_body.rs` | 143 | 0 | 1 | 0 | 1 | 3 | 0 | Changed during exhaustive pass: Replaced C-string helper panic path with default handling |
| `src/gameplay/trigger_body/component.rs` | 60 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/trigger_body/initialization.rs` | 98 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/trigger_body/initialization/physics.rs` | 156 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/trigger_body/publication.rs` | 77 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/trigger_body/startup.rs` | 118 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/trigger_body/store.rs` | 105 | 0 | 0 | 0 | 0 | 2 | 0 | No concrete change found |
| `src/gameplay/trigger_body/transform.rs` | 46 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/trigger_volume.rs` | 275 | 0 | 3 | 0 | 1 | 7 | 0 | panic sites reviewed |
| `src/gameplay/usable.rs` | 122 | 0 | 1 | 0 | 0 | 3 | 0 | panic sites reviewed |
| `src/gameplay/water_component.rs` | 60 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/water_component/startup.rs` | 67 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/water_component/startup/physics.rs` | 153 | 0 | 0 | 0 | 0 | 1 | 0 | No concrete change found |
| `src/gameplay/water_contacts.rs` | 399 | 0 | 0 | 0 | 3 | 10 | 0 | No concrete change found |
| `src/gameplay/water_forces.rs` | 238 | 0 | 0 | 0 | 0 | 9 | 0 | No concrete change found |
| `src/gameplay/whale_oil_tank.rs` | 62 | 0 | 0 | 0 | 0 | 0 | 0 | No concrete change found |
| `src/gameplay/wind.rs` | 349 | 0 | 0 | 4 | 3 | 10 | 0 | No concrete change found |
| `src/gameplay/world_convex_query.rs` | 154 | 0 | 2 | 0 | 0 | 2 | 0 | panic sites reviewed |
| `src/gameplay/world_point_query.rs` | 328 | 0 | 0 | 0 | 0 | 5 | 0 | No concrete change found |
| `src/gameplay/world_point_query/level.rs` | 239 | 0 | 4 | 0 | 2 | 9 | 0 | panic sites reviewed |
| `src/gameplay/world_ray_query.rs` | 266 | 0 | 1 | 0 | 0 | 2 | 0 | panic sites reviewed |
