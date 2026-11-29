# Structural audit: `src/assets`

Every tracked Rust file under `src/assets` was enumerated and read in full. The smell counts are mechanical indicators used to target manual review. A retained row means its parser, declaration, or runtime ownership is consumed elsewhere and no deletion was justified by the call graph.

| File | Lines | Static indicators | Disposition |
|---|---:|---|---|
| `src/assets/ai_cues.rs` | 101 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/ai_smart_objects.rs` | 200 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/ai_world/crew.rs` | 47 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/ai_world/crew_collectors.rs` | 111 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/ai_world/crew_modules.rs` | 72 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/ai_world/crew_tree.rs` | 185 | clone 2, unwrap/expect 0, unsafe 0, loops 1 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/ai_world/startup_managers.rs` | 182 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/ai_world.rs` | 13 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/animation_rig/acquisition.rs` | 55 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/animation_rig/animset.rs` | 424 | clone 4, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/animation_rig/animset_effects.rs` | 47 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/animation_rig/animset_sounds.rs` | 110 | clone 0, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/animation_rig/declaration.rs` | 738 | clone 21, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/animation_rig.rs` | 830 | clone 5, unwrap/expect 0, unsafe 0, loops 13 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/archive/containers.rs` | 106 | clone 0, unwrap/expect 3, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/archive/index.rs` | 273 | clone 0, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/archive.rs` | 1349 | clone 5, unwrap/expect 2, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/bmd6/cloth.rs` | 292 | clone 0, unwrap/expect 2, unsafe 0, loops 3 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/bmd6.rs` | 844 | clone 6, unwrap/expect 0, unsafe 0, loops 8 | changed: fallible fixed-width reader and checked MD6 float/index conversions, removing parser unwraps |
| `src/assets/bmodel.rs` | 493 | clone 4, unwrap/expect 0, unsafe 0, loops 14 | changed: fallible fixed-width reader and checked model float/UV/index conversions, removing parser unwraps |
| `src/assets/bone_charms.rs` | 217 | clone 0, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/bprobe.rs` | 395 | clone 0, unwrap/expect 0, unsafe 0, loops 12 | changed: fallible fixed-width reader and checked header/sample conversions, removing parser unwraps |
| `src/assets/breakable.rs` | 258 | clone 4, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/camera_blur.rs` | 268 | clone 2, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/class_metadata/component_definitions.rs` | 547 | clone 0, unwrap/expect 1, unsafe 0, loops 4 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/class_metadata/component_types.rs` | 145 | clone 0, unwrap/expect 2, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/class_metadata/components.rs` | 157 | clone 0, unwrap/expect 3, unsafe 0, loops 3 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/class_metadata.rs` | 238 | clone 0, unwrap/expect 3, unsafe 0, loops 7 | changed: checked class startup indices before taking slots, replacing panic path |
| `src/assets/constraints.rs` | 176 | clone 4, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/damage.rs` | 99 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/decal.rs` | 355 | clone 1, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/declaration_texts.rs` | 579 | clone 10, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/difficulty.rs` | 199 | clone 0, unwrap/expect 1, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/edge_animation/residency.rs` | 637 | clone 6, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/edge_animation.rs` | 697 | clone 1, unwrap/expect 0, unsafe 0, loops 13 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/edge_skeleton/residency.rs` | 325 | clone 8, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/edge_skeleton.rs` | 583 | clone 8, unwrap/expect 0, unsafe 1, loops 10 | changed: fallible fixed-width reader and checked pose/inverse-bind float decoding, removing parser unwraps |
| `src/assets/entities/audio.rs` | 110 | clone 3, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/blueprint.rs` | 305 | clone 2, unwrap/expect 0, unsafe 0, loops 5 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/entities/carrying.rs` | 298 | clone 3, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/character_selection.rs` | 281 | clone 4, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/components.rs` | 279 | clone 10, unwrap/expect 0, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/contacts.rs` | 177 | clone 3, unwrap/expect 5, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/damage.rs` | 76 | clone 2, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/effects/actors.rs` | 105 | clone 2, unwrap/expect 0, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/entities/effects/declarations.rs` | 227 | clone 0, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/effects.rs` | 235 | clone 2, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/event_graph.rs` | 104 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/entities/light_sources.rs` | 93 | clone 2, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/machinery/recipes.rs` | 572 | clone 7, unwrap/expect 0, unsafe 0, loops 10 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/machinery.rs` | 304 | clone 1, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/midnight.rs` | 577 | clone 0, unwrap/expect 0, unsafe 0, loops 7 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/physics.rs` | 79 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/physics_material/resources.rs` | 274 | clone 2, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/physics_material.rs` | 238 | clone 0, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/player.rs` | 587 | clone 1, unwrap/expect 0, unsafe 0, loops 10 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/pose.rs` | 25 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/entities/processed_decl.rs` | 1256 | clone 25, unwrap/expect 0, unsafe 0, loops 17 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/rigid_body.rs` | 271 | clone 5, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/scene_motion.rs` | 404 | clone 1, unwrap/expect 0, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/spawn.rs` | 138 | clone 3, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/triggers/resources.rs` | 847 | clone 9, unwrap/expect 0, unsafe 0, loops 8 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/triggers.rs` | 132 | clone 2, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/usable.rs` | 817 | clone 14, unwrap/expect 0, unsafe 0, loops 12 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities/water.rs` | 114 | clone 2, unwrap/expect 0, unsafe 0, loops 2 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/entities/wind.rs` | 258 | clone 1, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/entities.rs` | 3071 | clone 13, unwrap/expect 25, unsafe 0, loops 30 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/environment.rs` | 151 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/equipment/attachment.rs` | 642 | clone 19, unwrap/expect 1, unsafe 0, loops 7 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/equipment/firing.rs` | 97 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/equipment/tree.rs` | 247 | clone 0, unwrap/expect 0, unsafe 0, loops 4 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/equipment.rs` | 681 | clone 9, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/executable.rs` | 144 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/explosions.rs` | 174 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/flash_surface.rs` | 55 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/fx/decal.rs` | 224 | clone 0, unwrap/expect 1, unsafe 0, loops 8 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/declaration.rs` | 193 | clone 1, unwrap/expect 1, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/definition.rs` | 293 | clone 1, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/entity_def.rs` | 91 | clone 0, unwrap/expect 0, unsafe 0, loops 5 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/fx/explosion.rs` | 58 | clone 0, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/fade.rs` | 252 | clone 0, unwrap/expect 0, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/fov.rs` | 52 | clone 0, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/light.rs` | 276 | clone 0, unwrap/expect 0, unsafe 0, loops 10 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_attractor.rs` | 119 | clone 0, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_beam.rs` | 298 | clone 2, unwrap/expect 0, unsafe 0, loops 7 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_declaration.rs` | 597 | clone 0, unwrap/expect 0, unsafe 0, loops 18 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_emission_mesh.rs` | 89 | clone 0, unwrap/expect 0, unsafe 0, loops 2 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/fx/particle_field.rs` | 217 | clone 0, unwrap/expect 0, unsafe 0, loops 5 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/fx/particle_havok_stage.rs` | 480 | clone 6, unwrap/expect 0, unsafe 0, loops 13 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_mesh.rs` | 191 | clone 0, unwrap/expect 0, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_resources.rs` | 177 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_ribbon.rs` | 319 | clone 2, unwrap/expect 0, unsafe 0, loops 10 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_sprite.rs` | 274 | clone 0, unwrap/expect 0, unsafe 0, loops 12 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_stage.rs` | 550 | clone 0, unwrap/expect 0, unsafe 0, loops 13 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_system.rs` | 199 | clone 0, unwrap/expect 0, unsafe 0, loops 8 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particle_trail.rs` | 434 | clone 2, unwrap/expect 0, unsafe 0, loops 10 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/particles.rs` | 133 | clone 0, unwrap/expect 0, unsafe 0, loops 8 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/rumble.rs` | 93 | clone 0, unwrap/expect 0, unsafe 0, loops 3 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/fx/screen_distortion.rs` | 201 | clone 0, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/screen_fade.rs` | 114 | clone 3, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx/screen_quad.rs` | 61 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/fx.rs` | 780 | clone 1, unwrap/expect 1, unsafe 0, loops 27 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/fx_component.rs` | 62 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/grenade_cooking.rs` | 66 | clone 1, unwrap/expect 0, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/grenades.rs` | 66 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/iggy/font.rs` | 361 | clone 1, unwrap/expect 3, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/iggy/movie.rs` | 100 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/iggy/shape.rs` | 348 | clone 0, unwrap/expect 2, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/iggy/timeline.rs` | 447 | clone 1, unwrap/expect 2, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/iggy.rs` | 695 | clone 9, unwrap/expect 7, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/installation.rs` | 165 | clone 2, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/interactive_map.rs` | 88 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/inventory_item/configuration.rs` | 384 | clone 8, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/inventory_item/sources.rs` | 451 | clone 7, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/inventory_item.rs` | 426 | clone 0, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/lang.rs` | 500 | clone 3, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/level.rs` | 133 | clone 3, unwrap/expect 1, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/map_resources.rs` | 1257 | clone 11, unwrap/expect 5, unsafe 0, loops 14 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/midnight_scene.rs` | 648 | clone 1, unwrap/expect 1, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/mod.rs` | 66 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/openable.rs` | 221 | clone 3, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/parm_block.rs` | 612 | clone 5, unwrap/expect 0, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/particle_model.rs` | 237 | clone 1, unwrap/expect 4, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physics_material.rs` | 87 | clone 1, unwrap/expect 3, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/body.rs` | 225 | clone 0, unwrap/expect 2, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/compound/types.rs` | 21 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/physworld/compound.rs` | 177 | clone 0, unwrap/expect 4, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/compressed_mesh/surface.rs` | 161 | clone 0, unwrap/expect 0, unsafe 0, loops 4 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/physworld/compressed_mesh.rs` | 395 | clone 0, unwrap/expect 13, unsafe 0, loops 6 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/physworld/mass/bounds.rs` | 55 | clone 0, unwrap/expect 1, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/physworld/mass/combine.rs` | 74 | clone 0, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/mass/convex/domain.rs` | 103 | clone 0, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/mass/convex/indices.rs` | 150 | clone 0, unwrap/expect 2, unsafe 0, loops 4 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/physworld/mass/convex/properties.rs` | 260 | clone 0, unwrap/expect 0, unsafe 0, loops 8 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/mass/convex/topology.rs` | 395 | clone 0, unwrap/expect 16, unsafe 0, loops 12 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/physworld/mass/convex.rs` | 256 | clone 0, unwrap/expect 0, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/mass/principal_axes.rs` | 97 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/mass/resources.rs` | 92 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/mass/tensor.rs` | 62 | clone 0, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/mass.rs` | 333 | clone 1, unwrap/expect 2, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/navmesh/dsm.rs` | 324 | clone 1, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/navmesh.rs` | 241 | clone 1, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/physics_system.rs` | 661 | clone 0, unwrap/expect 8, unsafe 0, loops 13 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/polytope.rs` | 226 | clone 0, unwrap/expect 2, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/properties/generated.rs` | 283 | clone 0, unwrap/expect 0, unsafe 0, loops 16 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/properties.rs` | 83 | clone 0, unwrap/expect 1, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/query_geometry/alias.rs` | 253 | clone 0, unwrap/expect 4, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/query_geometry.rs` | 297 | clone 1, unwrap/expect 0, unsafe 0, loops 12 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld/shape.rs` | 49 | clone 0, unwrap/expect 2, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/physworld/source.rs` | 855 | clone 20, unwrap/expect 3, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/physworld.rs` | 2117 | clone 0, unwrap/expect 30, unsafe 2, loops 44 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/pnetwork.rs` | 539 | clone 0, unwrap/expect 3, unsafe 0, loops 10 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/power_journal.rs` | 369 | clone 1, unwrap/expect 0, unsafe 0, loops 4 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/projectiles.rs` | 383 | clone 3, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/render_parameter.rs` | 212 | clone 5, unwrap/expect 1, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/resource_registry.rs` | 380 | clone 4, unwrap/expect 1, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/runtime_entity/component.rs` | 403 | clone 6, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/runtime_entity/stick.rs` | 115 | clone 2, unwrap/expect 0, unsafe 0, loops 2 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/runtime_entity/weapon_variant.rs` | 127 | clone 5, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/runtime_entity.rs` | 533 | clone 11, unwrap/expect 0, unsafe 0, loops 9 | changed: removed navmesh_static_cutting field/parser after cross-tree consumer search found zero runtime reads; changed source-history collection to iterate borrowed paths |
| `src/assets/shader_cache/boat.rs` | 61 | clone 1, unwrap/expect 0, unsafe 0, loops 0 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/shader_cache/parameters.rs` | 64 | clone 2, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/shader_cache/water.rs` | 289 | clone 2, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/shader_cache.rs` | 1183 | clone 10, unwrap/expect 7, unsafe 0, loops 8 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/slash_rules/barks.rs` | 284 | clone 2, unwrap/expect 1, unsafe 0, loops 5 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/slash_rules/chaos.rs` | 136 | clone 0, unwrap/expect 1, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/slash_rules/crew.rs` | 118 | clone 0, unwrap/expect 1, unsafe 0, loops 1 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/slash_rules.rs` | 417 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/sound_effects.rs` | 110 | clone 0, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/sound_propagation.rs` | 387 | clone 0, unwrap/expect 8, unsafe 0, loops 12 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/speech.rs` | 345 | clone 2, unwrap/expect 0, unsafe 0, loops 6 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/texture/volume.rs` | 85 | clone 0, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/texture.rs` | 1721 | clone 2, unwrap/expect 0, unsafe 0, loops 16 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/throwable.rs` | 72 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/whale_oil_tank.rs` | 131 | clone 3, unwrap/expect 0, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/world_mesh.rs` | 996 | clone 6, unwrap/expect 14, unsafe 0, loops 28 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/auxiliary_resources.rs` | 116 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/bank/music.rs` | 554 | clone 0, unwrap/expect 17, unsafe 0, loops 5 | retained: full file read, callers/data format required this path; no safe structural deletion evidenced |
| `src/assets/wwise/bank.rs` | 1285 | clone 1, unwrap/expect 3, unsafe 0, loops 31 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/declaration.rs` | 73 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/engine_controls.rs` | 45 | clone 0, unwrap/expect 0, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/event_resources.rs` | 159 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/file_source.rs` | 701 | clone 6, unwrap/expect 0, unsafe 0, loops 3 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/game_properties.rs` | 169 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/media_bytes.rs` | 106 | clone 2, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/music_playback.rs` | 81 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/playback/music.rs` | 259 | clone 2, unwrap/expect 2, unsafe 0, loops 2 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/playback.rs` | 871 | clone 19, unwrap/expect 6, unsafe 0, loops 15 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/property_chains.rs` | 130 | clone 1, unwrap/expect 4, unsafe 0, loops 1 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/retirement.rs` | 24 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/rtpc_resources.rs` | 116 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/stream.rs` | 115 | clone 0, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/stream_io.rs` | 644 | clone 14, unwrap/expect 0, unsafe 0, loops 0 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise/vorbis.rs` | 665 | clone 6, unwrap/expect 1, unsafe 0, loops 7 | changed: rustfmt readability normalization, behavior reviewed and retained |
| `src/assets/wwise.rs` | 1830 | clone 1, unwrap/expect 5, unsafe 0, loops 23 | changed: rustfmt readability normalization, behavior reviewed and retained |
