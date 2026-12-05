//! Materials.
use bevy::prelude::*;

use super::{
    surface_gpu, AsBindGroup, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
    MeshVertexAttribute, MeshVertexBufferLayoutRef, RenderPipelineDescriptor, ShaderBuffer,
    ShaderRef, SpecializedMeshPipelineError, VertexFormat, DECAL_SHADER_HANDLE,
    PROBE_PREPASS_SHADER_HANDLE, PROBE_SHADER_HANDLE,
};

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(ProbeKey)]
pub(super) struct ProbeExtension {
    ///Resolved MAIN+material state for the post-tone world-movie list.
    ///CPU-only pipeline metadata; no additional shader buffer or target.
    #[reflect(ignore)]
    pub(super) world_movie_state: Option<std::sync::Arc<[u32; 9]>>,
    #[storage(167, read_only)]
    pub(super) fog_objects: Handle<ShaderBuffer>,
    #[storage(161, read_only)]
    pub(super) fog_parameters: Handle<ShaderBuffer>,
    #[texture(162)]
    pub(super) fog_world: Option<Handle<Image>>,
    #[texture(163)]
    #[sampler(166)]
    pub(super) fog_canvas: Option<Handle<Image>>,
    #[texture(164, dimension = "2d_array")]
    pub(super) fog_curve: Option<Handle<Image>>,
    #[texture(165, sample_type = "depth")]
    pub(super) fog_depth: Option<Handle<Image>>,
    #[texture(159)]
    #[sampler(160)]
    pub(super) reflection_brdf_lookup: Option<Handle<Image>>,
    #[texture(156, dimension = "cube_array")]
    #[sampler(157)]
    pub(super) reflections: Option<Handle<Image>>,
    #[storage(158, read_only)]
    pub(super) reflection_planes: Handle<ShaderBuffer>,
    #[storage(154, read_only)]
    pub(super) material_exposure: Handle<ShaderBuffer>,
    #[storage(100, read_only)]
    pub(super) sh: Handle<ShaderBuffer>,
    #[storage(119, read_only)]
    pub(super) vertex_probes: Handle<ShaderBuffer>,
    #[storage(120, read_only)]
    pub(super) shadow: Handle<ShaderBuffer>,
    #[storage(126, read_only)]
    pub(super) local_shadow: Handle<ShaderBuffer>,
    #[texture(127, dimension = "2d_array", sample_type = "depth")]
    #[sampler(128, sampler_type = "comparison")]
    pub(super) local_shadow_map: Option<Handle<Image>>,
    #[texture(121, dimension = "2d_array", sample_type = "depth")]
    #[sampler(122, sampler_type = "comparison")]
    pub(super) shadow_map: Option<Handle<Image>>,
    #[texture(123)]
    pub(super) screen_map: Option<Handle<Image>>,
    #[texture(124)]
    #[sampler(125)]
    pub(super) cloud_map: Option<Handle<Image>>,
    #[uniform(101)]
    pub(super) surface: surface_gpu::SurfaceUniform,
    #[texture(102)]
    #[sampler(117)]
    pub(super) diffuse0: Option<Handle<Image>>,
    #[texture(103)]
    pub(super) diffuse1: Option<Handle<Image>>,
    #[texture(104)]
    pub(super) diffuse2: Option<Handle<Image>>,
    #[texture(105)]
    pub(super) bump0: Option<Handle<Image>>,
    #[texture(106)]
    pub(super) bump1: Option<Handle<Image>>,
    #[texture(107)]
    pub(super) bump2: Option<Handle<Image>>,
    #[texture(108)]
    #[sampler(118)]
    pub(super) gloss0: Option<Handle<Image>>,
    #[texture(109)]
    pub(super) gloss1: Option<Handle<Image>>,
    #[texture(110)]
    pub(super) gloss2: Option<Handle<Image>>,
    #[texture(111)]
    pub(super) metallic0: Option<Handle<Image>>,
    #[texture(112)]
    pub(super) metallic1: Option<Handle<Image>>,
    #[texture(113)]
    pub(super) metallic2: Option<Handle<Image>>,
    #[texture(114)]
    pub(super) mask0: Option<Handle<Image>>,
    #[texture(115)]
    pub(super) mask1: Option<Handle<Image>>,
    #[texture(116)]
    pub(super) mask2: Option<Handle<Image>>,
    #[texture(134)]
    pub(super) specular0: Option<Handle<Image>>,
    #[texture(135)]
    pub(super) specular1: Option<Handle<Image>>,
    #[texture(136)]
    pub(super) specular2: Option<Handle<Image>>,
    #[texture(137)]
    pub(super) detail_bump: Option<Handle<Image>>,
    #[texture(138)]
    pub(super) emissive_map: Option<Handle<Image>>,
    #[texture(139)]
    pub(super) emissive_mask: Option<Handle<Image>>,
    #[texture(141)]
    #[sampler(140)]
    pub(super) anisotropic_sampler_image: Option<Handle<Image>>,
    #[texture(142)]
    pub(super) lightmap: Option<Handle<Image>>,
    #[texture(143)]
    pub(super) filling_diffuse: Option<Handle<Image>>,
    #[texture(144)]
    pub(super) filling_distortion1: Option<Handle<Image>>,
    #[texture(145)]
    pub(super) filling_distortion2: Option<Handle<Image>>,
    #[texture(146)]
    pub(super) filling_lookup: Option<Handle<Image>>,
    #[texture(147)]
    pub(super) filling_normal: Option<Handle<Image>>,
    #[texture(148)]
    pub(super) filling_fresnel: Option<Handle<Image>>,
    #[texture(150)]
    #[sampler(149)]
    pub(super) linear_clamp_image: Option<Handle<Image>>,
    #[texture(151)]
    pub(super) cloud_opacity: Option<Handle<Image>>,
    #[texture(152)]
    pub(super) cloud_density: Option<Handle<Image>>,
    #[texture(153)]
    pub(super) cloud_back_density: Option<Handle<Image>>,
    #[storage(168, read_only)]
    pub(super) vegetation_slots: Handle<ShaderBuffer>,
    #[storage(169, read_only)]
    pub(super) vegetation_instances: Handle<ShaderBuffer>,
    /// arkSSSRender images: SSS/SkinFresnelLookup, diffuseLookup, SSS/Mask,
    /// fuzz/mask (roles 34..37).
    #[texture(170)]
    pub(super) skin_fresnel_lookup: Option<Handle<Image>>,
    #[texture(171)]
    pub(super) diffuse_lookup: Option<Handle<Image>>,
    #[texture(172)]
    pub(super) sss_mask: Option<Handle<Image>>,
    #[texture(173)]
    pub(super) fuzz_mask: Option<Handle<Image>>,
    #[texture(174)]
    pub(super) translucency_mask: Option<Handle<Image>>,
    /// arkEyeball eye/causticMap (eye/internalCaustic), bound by
    /// eye_caustics::bind when the material is created.
    #[texture(176, dimension = "3d")]
    pub(super) eye_caustic: Option<Handle<Image>>,
    #[reflect(ignore)]
    pub(super) eye_caustic_source: Option<std::sync::Arc<str>>,
}

// Original common vertex shader transforms N/T/B independently with the
// model's linear rows. A separate bitangent avoids replacing that rule with
// inverse-transpose normals or a post-transform cross product under shear.
pub(super) const DH2_BITANGENT: MeshVertexAttribute =
    MeshVertexAttribute::new("DH2_Bitangent", 0x4448_3200, VertexFormat::Float32x3);
pub(super) const DH2_NORMAL_W: MeshVertexAttribute =
    MeshVertexAttribute::new("DH2_NormalW", 0x4448_3205, VertexFormat::Float32);
/// The render model's modelDepthHack (+0x18b8 / cb_modeldepthhack, published
/// by FUN_14087e0a0). Every installed vertex program multiplies only clip Z by
/// it. Bevy's per-instance record has no free slot (its tag is the probe
/// index), so the model's value travels with its vertices. Only meshes of a
/// model with a positive hack carry the attribute.
pub(super) const DH2_MODEL_DEPTH_HACK: MeshVertexAttribute =
    MeshVertexAttribute::new("DH2_ModelDepthHack", 0x4448_3206, VertexFormat::Float32);
/// Joints and weights 4..7 of the installed eight-weight skin stream; joints
/// 0..3 travel in Bevy's joint attributes.
pub(super) const DH2_JOINT_INDEX_B: MeshVertexAttribute =
    MeshVertexAttribute::new("DH2_JointIndexB", 0x4448_3207, VertexFormat::Uint32x4);
pub(super) const DH2_JOINT_WEIGHT_B: MeshVertexAttribute =
    MeshVertexAttribute::new("DH2_JointWeightB", 0x4448_3208, VertexFormat::Float32x4);

/// GPU-skinned surfaces with the installed eight-weight blend (DH2_SKIN8);
/// only once Bevy's skin binding is active for the mesh (SKINNED).
pub(super) fn specialize_skin8(
    descriptor: &mut RenderPipelineDescriptor,
    layout: &MeshVertexBufferLayoutRef,
) -> Result<(), SpecializedMeshPipelineError> {
    let skinned = descriptor.vertex.shader_defs.iter().any(
        |value| matches!(value, bevy::shader::ShaderDefVal::Bool(name, true) if name == "SKINNED"),
    );
    if !skinned || !layout.0.contains(DH2_JOINT_INDEX_B) {
        return Ok(());
    }
    let extra = layout.0.get_layout(&[
        DH2_JOINT_INDEX_B.at_shader_location(14),
        DH2_JOINT_WEIGHT_B.at_shader_location(15),
    ])?;
    descriptor.vertex.buffers[0]
        .attributes
        .extend(extra.attributes);
    descriptor.vertex.shader_defs.push("DH2_SKIN8".into());
    Ok(())
}

/// Depth-hacked models scale clip Z in the depth prepass and forward vertex
/// programs. In the prepass, FUN_1402fcff0's per-model partition
/// (`main_depth_surface_state`) also writes stencil bit 0 with reference 1;
/// the prepass binds that reference for the whole pass, which leaves every
/// pipeline without stencil writes unchanged.
pub(super) fn specialize_model_depth_hack(
    descriptor: &mut RenderPipelineDescriptor,
    layout: &MeshVertexBufferLayoutRef,
) -> Result<(), SpecializedMeshPipelineError> {
    if !layout.0.contains(DH2_MODEL_DEPTH_HACK) {
        return Ok(());
    }
    let extra = layout
        .0
        .get_layout(&[DH2_MODEL_DEPTH_HACK.at_shader_location(13)])?;
    descriptor.vertex.buffers[0]
        .attributes
        .extend(extra.attributes);
    descriptor
        .vertex
        .shader_defs
        .push("DH2_MODEL_DEPTH_HACK".into());
    let prepass = descriptor.vertex.shader_defs.iter().any(
        |value| matches!(value, bevy::shader::ShaderDefVal::Bool(name, true) if name == "PREPASS_PIPELINE"),
    );
    if let (true, Some(depth)) = (prepass, descriptor.depth_stencil.as_mut()) {
        // The attribute exists only for a positive hack; the partition
        // depends on nothing else (its stencil fields replace the source's).
        let mut source = [0; 9];
        crate::render_state::reset_render_state(&mut source);
        let (state, _reference) = crate::render_state::main_depth_surface_state(source, 1.0);
        match crate::rendering::bevy_backend::pipeline_state::depth_stencil_gpu(
            &state,
            depth.format,
        ) {
            Ok(partition) => depth.stencil = partition.stencil,
            Err(error) => error!("Depth-hacked prepass keeps no stencil partition: {error}"),
        }
    }
    Ok(())
}

use surface_gpu::SurfaceKey;

///Single-output world movies consume target0 blend plus stencil, depth and
///raster words. MRT1..3 have no output here and do not specialize this draw.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct MoviePipelineState([u32; 6]);
impl MoviePipelineState {
    fn from_state(state: &[u32; 9]) -> Self {
        Self([state[0], state[4], state[5], state[6], state[7], state[8]])
    }
    fn state(self) -> [u32; 9] {
        let [colour, stencil, depth, bias, clamp, slope] = self.0;
        [colour, 0, 0, 0, stencil, depth, bias, clamp, slope]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct ProbeKey {
    pub(super) surface: SurfaceKey,
    world_movie: Option<MoviePipelineState>,
}

impl From<&ProbeExtension> for ProbeKey {
    fn from(extension: &ProbeExtension) -> Self {
        Self {
            surface: SurfaceKey::from(&extension.surface),
            world_movie: extension
                .world_movie_state
                .as_deref()
                .map(MoviePipelineState::from_state),
        }
    }
}

pub(super) fn specialize_surface(
    descriptor: &mut RenderPipelineDescriptor,
    key: surface_gpu::SurfaceKey,
) {
    if key.0[6] == 14 {
        //The already-batched draw moves to the post-tone world-movie list.
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push("DH2_IGGY3D".into());
        }
    }
    if key.0[7]&24==24 && !descriptor.vertex.shader_defs.iter().any(
        |value| matches!(value,bevy::shader::ShaderDefVal::Bool(name,true) if name=="PREPASS_PIPELINE")
    ) {
        descriptor.vertex.shader_defs.push("DH2_FOG_VERTEX".into());
        if !descriptor.vertex.shader_defs.iter().any(
            |value| matches!(value,bevy::shader::ShaderDefVal::UInt(name,_) if name=="DH2_ALPHA_FLAGS")
        ) {
            descriptor.vertex.shader_defs.push(bevy::shader::ShaderDefVal::UInt("DH2_ALPHA_FLAGS".into(),key.0[7]));
        }
        if let Some(fragment)=descriptor.fragment.as_mut() {fragment.shader_defs.push("DH2_FOG_VERTEX".into());}
    }
    // Bevy omits opaque depth-only fragments unless its alpha-mask flag is
    // set. These original programs discard procedurally even with ONE/ZERO
    // blending: liquid clips its fill level; sky never contributes Z.
    if matches!(key.0[6], 6 | 7 | 8)
        && descriptor.fragment.is_none()
        && descriptor.vertex.shader_defs.iter().any(
            |v| matches!(v,bevy::shader::ShaderDefVal::Bool(name,true) if name=="PREPASS_PIPELINE"),
        )
    {
        descriptor.fragment = Some(bevy::render::render_resource::FragmentState {
            shader: PROBE_PREPASS_SHADER_HANDLE,
            shader_defs: descriptor.vertex.shader_defs.clone(),
            targets: Vec::new(),
            ..default()
        });
    }
    descriptor
        .vertex
        .shader_defs
        .push(bevy::shader::ShaderDefVal::UInt(
            "DH2_PROJECT_FAR".into(),
            key.0[15],
        ));
    // An absent project option must leave upstream materials compilable.
    // The composer evaluates nested numeric #if expressions even inside a
    // disabled #ifdef, so the mesh program uses a separate presence flag.
    if key.0[15] == 1 {
        descriptor
            .vertex
            .shader_defs
            .push(bevy::shader::ShaderDefVal::Bool(
                "DH2_FAR_DEPTH".into(),
                true,
            ));
    }
    // Particle renderer surfaces (1402bace0): presence flag for the
    // instancing paths, the renderer's instance group and the draw immediates.
    if key.0[16] == 1 {
        descriptor
            .vertex
            .shader_defs
            .push(bevy::shader::ShaderDefVal::Bool(
                "DH2_PARTICLE_INSTANCES".into(),
                true,
            ));
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push(bevy::shader::ShaderDefVal::Bool(
                "DH2_PARTICLE_INSTANCES".into(),
                true,
            ));
        }
        assert_eq!(
            descriptor.layout.len(),
            4,
            "particle surface instances need bind group 4"
        );
        descriptor
            .layout
            .push(crate::rendering::bevy_backend::particle_meshes::instance_layout());
        descriptor.immediate_size = crate::rendering::bevy_backend::particle_meshes::IMMEDIATE_SIZE;
    }
    if matches!(key.0[6], 7 | 8) {
        if let Some(depth) = descriptor.depth_stencil.as_mut() {
            depth.depth_write_enabled = Some(false);
        }
    }
    if let Some(fragment) = descriptor.fragment.as_mut() {
        for (name, value) in surface_gpu::SurfaceKey::NAMES.into_iter().zip(key.0) {
            fragment
                .shader_defs
                .push(bevy::shader::ShaderDefVal::UInt(name.into(), value));
        }
    }
}

/// arkSSSRender writes its specular to hdrBuffer and its diffuse irradiance
/// to sssBuffer (FUN_140311aa0 binds both for the sssSurf list), and the
/// main colour pass carries both targets plus the host's sssSurface target.
/// Only skin programs unmask them; other opaque programs leave them as is.
fn specialize_skin(descriptor: &mut RenderPipelineDescriptor, key: surface_gpu::SurfaceKey) {
    if key.0[6] == 12 {
        // arkHair: BRDF_hair in the light loop and its program textures.
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push("DH2_HAIR".into());
        }
        return;
    }
    if key.0[6] == 13 {
        // arkEyeball: BRDF_eye in the light loop; the VS exports the eye
        // joint's axis (@eye_EyeDir).
        descriptor.vertex.shader_defs.push("DH2_EYE".into());
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push("DH2_EYE".into());
        }
        return;
    }
    if key.0[6] != 11 {
        return;
    }
    let Some(fragment) = descriptor.fragment.as_mut() else {
        return;
    };
    fragment.shader_defs.push("DH2_SKIN".into());
    if fragment.targets.len() == 3 {
        fragment.shader_defs.push("DH2_SSS_TARGETS".into());
        for target in fragment.targets[1..].iter_mut().flatten() {
            target.write_mask = bevy::render::render_resource::ColorWrites::ALL;
        }
    }
}

pub(super) fn authored_basis_pipeline(
    descriptor: &mut RenderPipelineDescriptor,
    layout: &MeshVertexBufferLayoutRef,
) -> Result<(), SpecializedMeshPipelineError> {
    // Installed SNORM8 normals carry no bitangent attribute: the vertex
    // shader derives it from the same N, T and sign the CPU used to.
    let packed_basis = layout.0.contains(Mesh::ATTRIBUTE_NORMAL)
        && layout
            .0
            .get_layout(&[Mesh::ATTRIBUTE_NORMAL.at_shader_location(0)])?
            .attributes[0]
            .format
            == VertexFormat::Snorm8x4;
    if layout.0.contains(DH2_BITANGENT) || packed_basis {
        if layout.0.contains(DH2_BITANGENT) {
            let extra = layout
                .0
                .get_layout(&[DH2_BITANGENT.at_shader_location(8)])?;
            descriptor.vertex.buffers[0]
                .attributes
                .extend(extra.attributes);
        } else {
            descriptor
                .vertex
                .shader_defs
                .push("DH2_DERIVED_BITANGENT".into());
        }
        descriptor
            .vertex
            .shader_defs
            .push("DH2_AUTHORED_BASIS".into());
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push("DH2_AUTHORED_BASIS".into());
        }
    }
    if layout.0.contains(DH2_NORMAL_W) {
        let extra = layout.0.get_layout(&[DH2_NORMAL_W.at_shader_location(9)])?;
        descriptor.vertex.buffers[0]
            .attributes
            .extend(extra.attributes);
        descriptor.vertex.shader_defs.push("DH2_NORMAL_W".into());
    }
    Ok(())
}

pub(super) fn specialize_vertex_lighting(
    descriptor: &mut RenderPipelineDescriptor,
    layout: &MeshVertexBufferLayoutRef,
    key: surface_gpu::SurfaceKey,
) {
    let lighting = matches!(key.0[6], 1 | 2 | 6 | 11)
        && layout.0.contains(Mesh::ATTRIBUTE_NORMAL)
        && layout.0.contains(Mesh::ATTRIBUTE_TANGENT)
        && descriptor.fragment.as_ref().is_some_and(|fragment| {
            fragment.shader == PROBE_SHADER_HANDLE || fragment.shader == DECAL_SHADER_HANDLE
        });
    if lighting {
        descriptor
            .vertex
            .shader_defs
            .push("DH2_VERTEX_PROBE".into());
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push("DH2_VERTEX_PROBE".into());
        }
        for (name, value) in surface_gpu::SurfaceKey::NAMES.into_iter().zip(key.0) {
            descriptor
                .vertex
                .shader_defs
                .push(bevy::shader::ShaderDefVal::UInt(name.into(), value));
        }
    }
}

pub(super) fn depth_prepass_material_keys() -> bevy::pbr::DepthPrepassMaterialKeys {
    let mut keys = bevy::pbr::DepthPrepassMaterialKeys::default();
    keys.register::<super::ProbeMaterial>(|mut key| {
        key.extension.surface = key.extension.surface.depth_prepass();
        key
    });
    keys.register_material_free::<super::ProbeMaterial>(|key| {
        !key.extension.surface.depth_needs_material()
    });
    // arkHair keeps its zPrePass slot (finalize_material_programs clears
    // nothing for hairType) and draws in the opaque depth prepass at
    // r_hairAlphaTestOpaque (original menu capture events 691-763).
    keys.register_blended_prepass::<super::ProbeMaterial>(|key| key.extension.surface.0[6] == 12);
    keys
}

impl MaterialExtension for ProbeExtension {
    fn fragment_shader() -> ShaderRef {
        PROBE_SHADER_HANDLE.into()
    }

    fn prepass_fragment_shader() -> ShaderRef {
        PROBE_PREPASS_SHADER_HANDLE.into()
    }

    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push("DH2_LOCAL_SHADOWS".into());
        }
        specialize_vertex_lighting(descriptor, layout, key.bind_group_data.surface);
        specialize_surface(descriptor, key.bind_group_data.surface);
        specialize_skin(descriptor, key.bind_group_data.surface);
        if let Some(movie) = key.bind_group_data.world_movie {
            let state = movie.state();
            //Use the same decoded state owner as other installed programs.
            //The no-Z and with-Z Iggy materials intentionally differ here.
            let raster = crate::rendering::bevy_backend::pipeline_state::mesh_raster(&state, true);
            descriptor.primitive.front_face = raster.0;
            descriptor.primitive.cull_mode = raster.1;
            if let Some(depth) = descriptor.depth_stencil.as_mut() {
                *depth = crate::rendering::bevy_backend::pipeline_state::depth_stencil_gpu(
                    &state,
                    depth.format,
                )
                .expect("admitted world movie depth state");
            }
            let blend_state = crate::render_state::blend_state(&state);
            descriptor.multisample.alpha_to_coverage_enabled = blend_state.alpha_to_coverage;
            if let (Some(fragment), Some(blend)) =
                (descriptor.fragment.as_mut(), blend_state.targets[0])
            {
                if let Some(Some(target)) = fragment.targets.first_mut() {
                    target.blend =
                        crate::rendering::bevy_backend::pipeline_state::blend_target(blend)
                            .expect("admitted world movie blend state");
                    target.write_mask =
                        bevy::render::render_resource::ColorWrites::from_bits_truncate(u32::from(
                            blend.write_mask,
                        ));
                }
            }
        }
        authored_basis_pipeline(descriptor, layout)?;
        specialize_model_depth_hack(descriptor, layout)?;
        specialize_skin8(descriptor, layout)?;
        crate::rendering::bevy_backend::vegetation_wind::specialize(
            descriptor,
            layout,
            key.bind_group_data.surface.0[6],
        )
    }

    fn enable_prepass() -> bool {
        true
    }
}

#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
#[bind_group_data(DecalKey)]
pub(super) struct DecalExtension {
    /// Only FX projections carry these immutable installed program controls.
    #[reflect(ignore)]
    pub(super) projection: Option<std::sync::Arc<crate::rendering::decals::material::DecalProgram>>,
    #[texture(175)]
    pub(super) projection_opacity: Option<Handle<Image>>,
    pub(super) projected: bool,
    #[uniform(176)]
    pub(super) projection_parameters:
        crate::rendering::bevy_backend::projected_decals::ProjectionParameters,
    #[storage(167, read_only)]
    pub(super) fog_objects: Handle<ShaderBuffer>,
    #[storage(161, read_only)]
    pub(super) fog_parameters: Handle<ShaderBuffer>,
    #[texture(162)]
    pub(super) fog_world: Option<Handle<Image>>,
    #[texture(163)]
    #[sampler(166)]
    pub(super) fog_canvas: Option<Handle<Image>>,
    #[texture(164, dimension = "2d_array")]
    pub(super) fog_curve: Option<Handle<Image>>,
    #[texture(165, sample_type = "depth")]
    pub(super) fog_depth: Option<Handle<Image>>,
    #[texture(159)]
    #[sampler(160)]
    pub(super) reflection_brdf_lookup: Option<Handle<Image>>,
    #[texture(156, dimension = "cube_array")]
    #[sampler(157)]
    pub(super) reflections: Option<Handle<Image>>,
    #[storage(158, read_only)]
    pub(super) reflection_planes: Handle<ShaderBuffer>,
    #[storage(154, read_only)]
    pub(super) material_exposure: Handle<ShaderBuffer>,
    #[uniform(155)]
    pub(super) bias: f32,
    #[storage(100, read_only)]
    pub(super) sh: Handle<ShaderBuffer>,
    #[storage(119, read_only)]
    pub(super) vertex_probes: Handle<ShaderBuffer>,
    #[storage(120, read_only)]
    pub(super) shadow: Handle<ShaderBuffer>,
    #[storage(126, read_only)]
    pub(super) local_shadow: Handle<ShaderBuffer>,
    #[texture(127, dimension = "2d_array", sample_type = "depth")]
    #[sampler(128, sampler_type = "comparison")]
    pub(super) local_shadow_map: Option<Handle<Image>>,
    #[texture(121, dimension = "2d_array", sample_type = "depth")]
    #[sampler(122, sampler_type = "comparison")]
    pub(super) shadow_map: Option<Handle<Image>>,
    #[texture(123)]
    pub(super) screen_map: Option<Handle<Image>>,
    #[texture(124)]
    #[sampler(125)]
    pub(super) cloud_map: Option<Handle<Image>>,
    #[uniform(101)]
    pub(super) surface: surface_gpu::SurfaceUniform,
    #[texture(102)]
    #[sampler(117)]
    pub(super) diffuse0: Option<Handle<Image>>,
    #[texture(103)]
    pub(super) diffuse1: Option<Handle<Image>>,
    #[texture(104)]
    pub(super) diffuse2: Option<Handle<Image>>,
    #[texture(105)]
    pub(super) bump0: Option<Handle<Image>>,
    #[texture(106)]
    pub(super) bump1: Option<Handle<Image>>,
    #[texture(107)]
    pub(super) bump2: Option<Handle<Image>>,
    #[texture(108)]
    #[sampler(118)]
    pub(super) gloss0: Option<Handle<Image>>,
    #[texture(109)]
    pub(super) gloss1: Option<Handle<Image>>,
    #[texture(110)]
    pub(super) gloss2: Option<Handle<Image>>,
    #[texture(111)]
    pub(super) metallic0: Option<Handle<Image>>,
    #[texture(112)]
    pub(super) metallic1: Option<Handle<Image>>,
    #[texture(113)]
    pub(super) metallic2: Option<Handle<Image>>,
    #[texture(114)]
    pub(super) mask0: Option<Handle<Image>>,
    #[texture(115)]
    pub(super) mask1: Option<Handle<Image>>,
    #[texture(116)]
    pub(super) mask2: Option<Handle<Image>>,
    #[texture(134)]
    pub(super) specular0: Option<Handle<Image>>,
    #[texture(135)]
    pub(super) specular1: Option<Handle<Image>>,
    #[texture(136)]
    pub(super) specular2: Option<Handle<Image>>,
    #[texture(137)]
    pub(super) detail_bump: Option<Handle<Image>>,
    #[texture(138)]
    pub(super) emissive_map: Option<Handle<Image>>,
    #[texture(139)]
    pub(super) emissive_mask: Option<Handle<Image>>,
    #[texture(141)]
    #[sampler(140)]
    pub(super) anisotropic_sampler_image: Option<Handle<Image>>,
    #[texture(142)]
    pub(super) lightmap: Option<Handle<Image>>,
    #[texture(143)]
    pub(super) filling_diffuse: Option<Handle<Image>>,
    #[texture(144)]
    pub(super) filling_distortion1: Option<Handle<Image>>,
    #[texture(145)]
    pub(super) filling_distortion2: Option<Handle<Image>>,
    #[texture(146)]
    pub(super) filling_lookup: Option<Handle<Image>>,
    #[texture(147)]
    pub(super) filling_normal: Option<Handle<Image>>,
    #[texture(148)]
    pub(super) filling_fresnel: Option<Handle<Image>>,
    #[texture(150)]
    #[sampler(149)]
    pub(super) linear_clamp_image: Option<Handle<Image>>,
    #[texture(151)]
    pub(super) cloud_opacity: Option<Handle<Image>>,
    #[texture(152)]
    pub(super) cloud_density: Option<Handle<Image>>,
    #[texture(153)]
    pub(super) cloud_back_density: Option<Handle<Image>>,
}

pub(super) trait ImageAccess {
    fn image_mut(&mut self, role: surface_gpu::ImageRole) -> &mut Option<Handle<Image>>;
}
macro_rules! image_access {
    ($ty:ty $(, $role:literal => $field:ident)*) => {
        impl ImageAccess for $ty {
            fn image_mut(&mut self, role: surface_gpu::ImageRole) -> &mut Option<Handle<Image>> {
                match role.0 {
                    0 => &mut self.diffuse0,
                    1 => &mut self.diffuse1,
                    2 => &mut self.diffuse2,
                    3 => &mut self.bump0,
                    4 => &mut self.bump1,
                    5 => &mut self.bump2,
                    6 => &mut self.gloss0,
                    7 => &mut self.gloss1,
                    8 => &mut self.gloss2,
                    9 => &mut self.metallic0,
                    10 => &mut self.metallic1,
                    11 => &mut self.metallic2,
                    12 => &mut self.mask0,
                    13 => &mut self.mask1,
                    14 => &mut self.mask2,
                    16 => &mut self.specular0,
                    17 => &mut self.specular1,
                    18 => &mut self.specular2,
                    19 => &mut self.detail_bump,
                    20 => &mut self.emissive_map,
                    21 => &mut self.emissive_mask,
                    22 => &mut self.lightmap,
                    23 => &mut self.filling_diffuse,
                    24 => &mut self.filling_distortion1,
                    25 => &mut self.filling_distortion2,
                    26 => &mut self.filling_lookup,
                    27 => &mut self.filling_normal,
                    28 => &mut self.filling_fresnel,
                    29 => &mut self.cloud_opacity,
                    30 => &mut self.cloud_density,
                    31 => &mut self.cloud_back_density,
                    $($role => &mut self.$field,)*
                    _ => panic!("invalid authored image role"),
                }
            }
        }
    };
}
image_access!(ProbeExtension, 34 => skin_fresnel_lookup, 35 => diffuse_lookup, 36 => sss_mask, 37 => fuzz_mask, 38 => translucency_mask);
image_access!(DecalExtension, 39 => projection_opacity);

pub(super) trait ShadowImageAccess {
    fn sync_shadow_images(
        &mut self,
        target: &Option<Handle<Image>>,
        screen: &Option<Handle<Image>>,
        cloud: &Option<Handle<Image>>,
        local: &Option<Handle<Image>>,
    );
}
macro_rules! shadow_image_access {
    ($ty:ty) => {
        impl ShadowImageAccess for $ty {
            fn sync_shadow_images(
                &mut self,
                target: &Option<Handle<Image>>,
                screen: &Option<Handle<Image>>,
                cloud: &Option<Handle<Image>>,
                local: &Option<Handle<Image>>,
            ) {
                if &self.shadow_map != target {
                    self.shadow_map = target.clone();
                }
                if &self.screen_map != screen {
                    self.screen_map = screen.clone();
                }
                if &self.cloud_map != cloud {
                    self.cloud_map = cloud.clone();
                }
                if &self.local_shadow_map != local {
                    self.local_shadow_map = local.clone();
                }
            }
        }
    };
}
shadow_image_access!(ProbeExtension);
shadow_image_access!(DecalExtension);

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub(super) struct DecalKey {
    pub(super) surface: surface_gpu::SurfaceKey,
    projection: u8,
    use_fx: bool,
    state: Option<crate::render_state::RenderState>,
}

impl From<&DecalExtension> for DecalKey {
    fn from(extension: &DecalExtension) -> Self {
        Self {
            surface: surface_gpu::SurfaceKey::from(&extension.surface),
            projection: if extension.projected {
                extension
                    .projection
                    .as_ref()
                    .map_or(0, |p| p.kind as u8 + 1)
            } else {
                0
            },
            use_fx: extension.projected && extension.projection.as_ref().is_some_and(|p| p.use_fx),
            state: extension
                .projected
                .then(|| extension.projection.as_ref().map(|p| p.state))
                .flatten(),
        }
    }
}

impl MaterialExtension for DecalExtension {
    fn fragment_shader() -> ShaderRef {
        DECAL_SHADER_HANDLE.into()
    }

    fn enable_prepass() -> bool {
        false
    }
    fn enable_shadows() -> bool {
        false
    }
    fn specialize(
        _pipeline: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        descriptor.vertex.shader_defs.push("DH2_DECAL".into());
        if let Some(fragment) = descriptor.fragment.as_mut() {
            fragment.shader_defs.push("DH2_LOCAL_SHADOWS".into());
        }
        specialize_vertex_lighting(descriptor, layout, key.bind_group_data.surface);
        specialize_surface(descriptor, key.bind_group_data.surface);
        if key.bind_group_data.projection != 0 {
            let defs = [
                bevy::shader::ShaderDefVal::Bool("DH2_DECAL_INSTANCES".into(), true),
                bevy::shader::ShaderDefVal::Bool(
                    "DH2_DECAL_NONE".into(),
                    key.bind_group_data.projection == 1,
                ),
                bevy::shader::ShaderDefVal::Bool(
                    "DH2_DECAL_PROJECTS_UV".into(),
                    key.bind_group_data.projection >= 2,
                ),
                bevy::shader::ShaderDefVal::Bool("DH2_DECAL_FX".into(), key.bind_group_data.use_fx),
                bevy::shader::ShaderDefVal::Bool(
                    "DH2_DECAL_DEPTH_BOX".into(),
                    key.bind_group_data.projection == 4,
                ),
            ];
            descriptor.vertex.shader_defs.extend(defs.iter().cloned());
            if let Some(fragment) = descriptor.fragment.as_mut() {
                fragment.shader_defs.extend(defs);
            }
            descriptor
                .layout
                .push(crate::rendering::bevy_backend::projected_decals::instance_layout());
            descriptor.immediate_size = 8;
            specialize_skin8(descriptor, layout)?;
            if let Some(state) = key.bind_group_data.state {
                let native =
                    crate::rendering::bevy_backend::pipeline_state::mesh_raster(&state, true);
                descriptor.primitive.front_face = native.0;
                descriptor.primitive.cull_mode = native.1;
                if let Some(depth) = descriptor.depth_stencil.as_mut() {
                    *depth = crate::rendering::bevy_backend::pipeline_state::depth_stencil_gpu(
                        &state,
                        depth.format,
                    )
                    .unwrap_or_else(|error| panic!("projected decal depth state: {error}"));
                }
                if let Some(fragment) = descriptor.fragment.as_mut() {
                    if let Some(Some(target)) = fragment.targets.first_mut() {
                        let blend = crate::render_state::blend_state(&state).targets[0]
                            .expect("decal colour target");
                        target.blend =
                            crate::rendering::bevy_backend::pipeline_state::blend_target(blend)
                                .unwrap_or_else(|error| {
                                    panic!("projected decal blend state: {error}")
                                });
                        target.write_mask =
                            bevy::render::render_resource::ColorWrites::from_bits_truncate(
                                u32::from(blend.write_mask),
                            );
                    }
                }
            }
        }
        authored_basis_pipeline(descriptor, layout)
    }
}
