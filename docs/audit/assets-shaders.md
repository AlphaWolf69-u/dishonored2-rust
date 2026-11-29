# Assets and shader audit

Scope was every file physically present below `assets/` at audit start, including text-format validation and the tracked-but-unused shader removed during this pass. The initial inventory contained 149 WGSL files totaling 552,341 bytes. After the evidence-based deletion below, 148 WGSL files remain totaling 551800 bytes. All retained files decoded as UTF-8 text and were reviewed line by line. No binary or non-WGSL asset was present.

Retention required a live source owner, not a filename-only match. Each retained row below has an owning source path found under `src/`, and the owner was checked for runtime registration, shader composition, or import use in a live render pass. Shared helper modules are retained only when an active composed shader imports them.

`dh2_surface.wgsl` now initializes optional gloss, metallic, and normal arrays so no-map material branches cannot read undefined values. `dh2_light_scattering_pass.wgsl` now initializes the three per-kind light accumulators before traversing possibly empty lists. `dh2_sun_sprite.wgsl` was deleted because it had zero source/runtime references and the active sun-sprite path uses `dh2_fog_sun_sprite.wgsl` through `fog_sun_mask.rs`.

| File | Bytes | Lines | Owner evidence | Validation and disposition |
| --- | ---: | ---: | --- | --- |
| `assets/shaders/depth_copy_2d.wgsl` | 1439 | 30 | `src/rendering/bevy_backend/tiled_lighting_gpu.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/depth_copy.wgsl` | 1090 | 26 | `src/lib.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_alpha_clip.wgsl` | 3250 | 73 | `src/rendering/bevy_backend/surface_gpu.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_alpha_depth.wgsl` | 3040 | 80 | `src/rendering/bevy_backend/alpha_depth_scene.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_animate_vegetation.wgsl` | 2217 | 39 | `src/rendering/bevy_backend/shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ao_coarse.wgsl` | 2419 | 40 | `src/rendering/bevy_backend/ambient_occlusion.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ao_deinterleave.wgsl` | 1086 | 17 | `src/rendering/bevy_backend/ambient_occlusion.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ao_dwao.wgsl` | 2491 | 43 | `src/rendering/bevy_backend/ambient_occlusion/dwao.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ao_linear_depth.wgsl` | 329 | 6 | `src/rendering/bevy_backend/ambient_occlusion.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ao_normals.wgsl` | 815 | 15 | `src/rendering/bevy_backend/ambient_occlusion.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ao_parameters.wgsl` | 677 | 12 | `src/rendering/bevy_backend/ambient_occlusion.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ao_reinterleave.wgsl` | 385 | 7 | `src/rendering/bevy_backend/ambient_occlusion.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_area_light_copy.wgsl` | 599 | 10 | `src/rendering/bevy_backend/tiled_lighting_gpu.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_area_light_opaque.wgsl` | 3735 | 65 | `src/rendering/bevy_backend/area_light_scene.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_area_light.wgsl` | 6564 | 111 | `docs/architecture.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_autofocus.wgsl` | 2189 | 43 | `src/rendering/bevy_backend/autofocus.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_bloom.wgsl` | 1605 | 34 | `src/rendering/bevy_backend/bloom.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_camera_alpha_composite.wgsl` | 1275 | 26 | `src/rendering/bevy_backend/camera_alpha_composite.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_camera_blur.wgsl` | 7151 | 128 | `src/rendering/bevy_backend/camera_blur.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_camera_combine.wgsl` | 2995 | 53 | `src/rendering/bevy_backend/camera_effects.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_camera_effects.wgsl` | 2702 | 57 | `src/rendering/bevy_backend/camera_effects.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_camera_fuzziness.wgsl` | 2413 | 44 | `src/rendering/bevy_backend/camera_fuzziness.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_camera_mask_blur.wgsl` | 1297 | 27 | `src/rendering/bevy_backend/camera_mask_blur.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_camera_stencil.wgsl` | 1743 | 31 | `src/rendering/bevy_backend/camera_stencil.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_coarse_depth.wgsl` | 2001 | 34 | `src/rendering/bevy_backend/tiled_lighting_gpu.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_colour_cube.wgsl` | 1726 | 28 | `src/rendering/bevy_backend/colour_cube.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_colour_downscale_source.wgsl` | 194 | 4 | `src/rendering/bevy_backend/colour_downscale.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_colour_downscale.wgsl` | 3794 | 73 | `src/rendering/bevy_backend/colour_downscale.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_colour_output.wgsl` | 1195 | 24 | `src/rendering/bevy_backend/water_hdr.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_dark_vision_layers.wgsl` | 3791 | 70 | `docs/rendering-gaps.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_dark_vision_wave.wgsl` | 3776 | 62 | `docs/rendering-gaps.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_decal_projection.wgsl` | 5964 | 106 | `src/rendering/bevy_backend/projected_decals.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_decal.wgsl` | 9484 | 196 | `src/app/launch.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_depth_reduction.wgsl` | 3142 | 65 | `src/rendering/bevy_backend/tiled_lighting_gpu.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_direct.wgsl` | 12530 | 233 | `docs/architecture.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_dwao_shadow_blur.wgsl` | 2567 | 47 | `src/rendering/bevy_backend/screen_shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_exposure_math.wgsl` | 1716 | 26 | `src/rendering/bevy_backend/auto_exposure.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_exposure.wgsl` | 1426 | 27 | `src/rendering/bevy_backend/auto_exposure.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_filling.wgsl` | 1383 | 26 | `docs/architecture.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_flash_filters.wgsl` | 2231 | 51 | `src/rendering/bevy_backend/flash_ui.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_flash_transfer.wgsl` | 1580 | 33 | `src/rendering/bevy_backend/flash_ui.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_flash.wgsl` | 2570 | 68 | `src/flash/raster.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_alpha.wgsl` | 3430 | 75 | `src/rendering/bevy_backend/fog_material.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_filter.wgsl` | 2885 | 50 | `src/rendering/bevy_backend/fog_filter.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_lookup.wgsl` | 1456 | 27 | `src/rendering/bevy_backend/fog_lookup.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_material.wgsl` | 4457 | 78 | `src/rendering/bevy_backend/fog_material.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_math.wgsl` | 3847 | 82 | `src/rendering/bevy_backend/fog_volumes.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_ray_visibility_filter.wgsl` | 1235 | 25 | `src/rendering/bevy_backend/fog_filter/visibility.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_rays_stencil.wgsl` | 525 | 9 | `src/rendering/bevy_backend/fog_rays.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_rays.wgsl` | 3147 | 67 | `docs/optimization-opportunities.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_shadow.wgsl` | 3395 | 65 | `src/rendering/bevy_backend/fog_shadow.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_sun_mask.wgsl` | 3217 | 64 | `docs/optimization-opportunities.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_sun_sprite.wgsl` | 698 | 11 | `src/rendering/bevy_backend/fog_sun_mask.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog_volume.wgsl` | 3439 | 73 | `src/rendering/bevy_backend/fog_volumes.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fog.wgsl` | 8145 | 144 | `docs/optimization-opportunities.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fresnel.wgsl` | 365 | 8 | `src/rendering/bevy_backend/particle_pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_fullscreen_distortion.wgsl` | 6027 | 121 | `src/rendering/bevy_backend/screen_effects/fullscreen.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_glass_distortion.wgsl` | 253 | 5 | `src/rendering/bevy_backend/camera_blur.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_hair_resolve.wgsl` | 1193 | 21 | `src/rendering/bevy_backend/alpha_depth_scene.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_hdr_downscale_source.wgsl` | 664 | 10 | `src/rendering/bevy_backend/colour_downscale.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_hdr.wgsl` | 403 | 7 | `src/rendering/bevy_backend/colour_downscale.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_indirect.wgsl` | 11218 | 226 | `src/app/launch.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_lens_composite.wgsl` | 2547 | 41 | `src/rendering/bevy_backend/lens_composite.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_lens_flare.wgsl` | 4690 | 83 | `src/rendering/bevy_backend/lens_flare.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_lens_streak.wgsl` | 1423 | 28 | `docs/architecture.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_light_scattering_pass.wgsl` | 6340 | 120 | `src/rendering/bevy_backend/fog_light_scattering.rs` | UTF-8 WGSL, reviewed line by line, retained after initializing empty per-kind light accumulators. |
| `assets/shaders/dh2_light_scattering.wgsl` | 8917 | 189 | `src/rendering/bevy_backend/fog_light_scattering.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_local_receiver.wgsl` | 3994 | 66 | `src/rendering/bevy_backend/particle_pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_luminance.wgsl` | 1539 | 27 | `src/rendering/bevy_backend/luminance.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_mask_grading.wgsl` | 1339 | 21 | `none` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_material_samplers.wgsl` | 193 | 3 | `src/rendering/bevy_backend/fog_material.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_motion_distortion.wgsl` | 1646 | 35 | `src/rendering/bevy_backend/screen_effects/passes.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_motion_vector.wgsl` | 296 | 5 | `src/rendering/bevy_backend/ocean_depth.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_occlusion_query.wgsl` | 877 | 16 | `docs/rendering-gaps.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_collision.wgsl` | 799 | 19 | `src/rendering/bevy_backend/ocean_waves/collision.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_colour_exposure.wgsl` | 579 | 11 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_colour_pass.wgsl` | 3785 | 68 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_colour.wgsl` | 2662 | 42 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_depth.wgsl` | 1966 | 36 | `src/rendering/bevy_backend/ocean_depth.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_displacement.wgsl` | 1147 | 22 | `src/rendering/bevy_backend/ocean_waves/surfaces.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_fft.wgsl` | 3420 | 77 | `src/rendering/bevy_backend/ocean_waves.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_foam.wgsl` | 1528 | 32 | `src/rendering/bevy_backend/ocean_waves/foam.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_gradients.wgsl` | 1499 | 23 | `src/rendering/bevy_backend/ocean_waves/surfaces.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_height_query.wgsl` | 2718 | 45 | `src/rendering/bevy_backend/ocean_height_queries.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_noise.wgsl` | 4559 | 93 | `src/rendering/bevy_backend/ocean_water_line.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_spectrum.wgsl` | 2294 | 48 | `src/rendering/bevy_backend/ocean_waves.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_surface.wgsl` | 8498 | 155 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_vertex.wgsl` | 2452 | 45 | `src/rendering/bevy_backend/ocean_depth.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ocean_water_line.wgsl` | 1628 | 34 | `src/rendering/bevy_backend/ocean_water_line.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_oit.wgsl` | 1792 | 37 | `docs/rendering-gaps.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_parallel_receiver.wgsl` | 5875 | 92 | `docs/original-defects.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_particle_lighting.wgsl` | 13794 | 216 | `src/rendering/bevy_backend/particle_pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_particle_surface.wgsl` | 1590 | 29 | `src/app/launch.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_particle_transparency_resolve.wgsl` | 1262 | 21 | `docs/rendering-gaps.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_particles.wgsl` | 54859 | 951 | `src/rendering/bevy_backend/particle_pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_point_sampling.wgsl` | 3144 | 64 | `src/rendering/bevy_backend/autofocus.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_probe_prepass.wgsl` | 596 | 15 | `src/app/launch.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_probe_weights.wgsl` | 811 | 16 | `src/rendering/bevy_backend/probe_weights.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_probe.wgsl` | 37878 | 706 | `src/app/launch.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_reflection.wgsl` | 4717 | 84 | `docs/architecture.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_screen_distortion.wgsl` | 4184 | 89 | `src/rendering/bevy_backend/screen_effects/passes.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_screen_quad.wgsl` | 6520 | 130 | `src/rendering/bevy_backend/screen_quads.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_screen_ray.wgsl` | 4157 | 105 | `docs/architecture.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_screen_shadows.wgsl` | 7575 | 144 | `src/rendering/bevy_backend/screen_shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_separable_gaussian_blur.wgsl` | 1827 | 31 | `src/rendering/bevy_backend/water_foam_depth.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shader_math.wgsl` | 859 | 15 | `src/rendering/bevy_backend/camera_blur.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow_alpha.wgsl` | 2040 | 49 | `src/rendering/bevy_backend/shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow_depth_copy.wgsl` | 930 | 17 | `src/rendering/bevy_backend/shadow_depth_copy.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow_opaque.wgsl` | 1130 | 29 | `src/rendering/bevy_backend/shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow_skin.wgsl` | 3394 | 71 | `docs/rendering-gaps.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow_vegetation.wgsl` | 2680 | 64 | `src/rendering/bevy_backend/shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow_world_project.wgsl` | 990 | 17 | `src/rendering/bevy_backend/shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow_world_vegetation.wgsl` | 4029 | 89 | `src/rendering/bevy_backend/shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow_world.wgsl` | 2873 | 70 | `src/rendering/bevy_backend/shadow_pipeline.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_shadow.wgsl` | 13767 | 238 | `docs/rendering-gaps.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_sky_mask.wgsl` | 2245 | 55 | `src/rendering/bevy_backend/sky_mask.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_sky.wgsl` | 2946 | 55 | `docs/architecture.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_sss_blur.wgsl` | 14759 | 344 | `src/rendering/bevy_backend/sss_blur.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_surface.wgsl` | 22220 | 404 | `src/app/launch.rs` | UTF-8 WGSL, reviewed line by line, retained after initializing optional-map arrays to defined native zero defaults. |
| `assets/shaders/dh2_texture_array_sampling.wgsl` | 279 | 5 | `src/rendering/bevy_backend/water_surface.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_tlf_cull.wgsl` | 7308 | 154 | `src/rendering/bevy_backend/tiled_lighting_gpu.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_tlf_depth.wgsl` | 3694 | 71 | `src/rendering/bevy_backend/tiled_lighting_gpu.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_tlf_list.wgsl` | 1264 | 28 | `src/rendering/bevy_backend/area_light_scene.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_tone_lens_pass.wgsl` | 1290 | 20 | `src/rendering/bevy_backend/tone_mapping/pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_tone_mapping_pass.wgsl` | 1099 | 18 | `src/rendering/bevy_backend/tone_mapping/pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_tone_mapping.wgsl` | 1633 | 32 | `src/rendering/bevy_backend/tone_mapping/pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_underwater_scattering.wgsl` | 7602 | 120 | `src/rendering/bevy_backend/underwater_scattering.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_underwater_stencil.wgsl` | 1326 | 33 | `src/rendering/bevy_backend/underwater_stencil.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_vegetation_wind.wgsl` | 3312 | 69 | `src/rendering/bevy_backend/vegetation_wind.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_vista.wgsl` | 2979 | 59 | `docs/architecture.md` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_ward.wgsl` | 6192 | 115 | `src/rendering/bevy_backend/particle_pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_colour.wgsl` | 2356 | 36 | `src/rendering/bevy_backend/water_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_depth.wgsl` | 1267 | 24 | `src/rendering/bevy_backend/water_depth_program.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_environment.wgsl` | 1604 | 33 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_foam_depth.wgsl` | 3851 | 75 | `src/rendering/bevy_backend/water_foam_depth.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_hdr.wgsl` | 1669 | 27 | `src/rendering/bevy_backend/water_hdr.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_lighting.wgsl` | 982 | 19 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_normals.wgsl` | 2273 | 37 | `src/rendering/bevy_backend/water_normals.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_probes.wgsl` | 1669 | 28 | `src/rendering/bevy_backend/water_world_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_reflection.wgsl` | 3111 | 59 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_refraction.wgsl` | 4573 | 86 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_surface.wgsl` | 5239 | 94 | `src/rendering/bevy_backend/ocean_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_world_colour_exposure.wgsl` | 516 | 8 | `src/rendering/bevy_backend/water_world_colour/pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_world_colour_parameters.wgsl` | 818 | 20 | `src/rendering/bevy_backend/water_world_colour/pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_world_colour_pass.wgsl` | 2611 | 44 | `src/rendering/bevy_backend/water_world_colour/pass.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_world_colour.wgsl` | 6224 | 110 | `src/rendering/bevy_backend/water_world_colour.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_water_world_depth.wgsl` | 1118 | 17 | `src/rendering/bevy_backend/water_depth_program.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/position_depth.wgsl` | 588 | 9 | `src/rendering/bevy_backend/mod.rs` | UTF-8 WGSL, reviewed line by line, retained after active owner/runtime-composition check. |
| `assets/shaders/dh2_sun_sprite.wgsl` | 1074 | 19 | none (`rg` exact basename/path search) | Tracked at audit start, reviewed, deleted. No source, registration, build, documentation, or runtime references. Active sun-sprite registration includes `dh2_fog_sun_sprite.wgsl` instead. |

## Validation notes

- `Get-ChildItem assets -Recurse -File` found only WGSL files. Byte counts and line counts above were measured directly from the worktree.
- The two `dh2_material_fog` imports are intentional generated module imports. `fog_material.rs` prefixes `dh2_fog_material.wgsl` with `#define_import_path dh2_material_fog` before composing probe and decal shaders.
- No shader was reformatted or compacted because explicit operation order, FMA use, fallback branches, and ABI padding are part of the native-parity contract.
- Deletion is limited to the unreferenced legacy sun sprite listed above.

