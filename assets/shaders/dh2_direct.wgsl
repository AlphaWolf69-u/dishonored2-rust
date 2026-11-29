#define_import_path dh2_direct
#ifdef DH2_EYE
// arkEyeball image roles 34 and 35: Layer1_bumpMap (cornea normal) and
// eye/sssLut (sclera diffuse by vertex N.L).
@group(#{MATERIAL_BIND_GROUP}) @binding(170) var eye_cornea_normal:texture_2d<f32>;
#endif
#ifdef DH2_HAIR
// arkHair reuses image roles 34..36: hairFlowMap (170), hairSpecularMask
// (171), hairSpecularNoiseMask (172).
@group(#{MATERIAL_BIND_GROUP}) @binding(171) var hair_specular_mask:texture_2d<f32>;
#endif

// arkDefaultHelpers::ComputeGlassTransmittance for $isAlpha surfaces: .x
// scales accumDiffuse/accumAmbient (refraction exit), .y accumSpecular.
var<private> glass_scale:vec2<f32>=vec2(1.0);
// ward::CreateWardContext.
fn ward_inverse_roughness_squared(roughness:f32)->f32 {
    let inverse=1.0/(1e-5+max(0.01,roughness*roughness));
    return inverse*inverse;
}
fn ward_term(n:vec3<f32>,l:vec3<f32>,v:vec3<f32>,inverse_roughness_squared:f32)->f32 {
    let h=l+v;let hn=max(1e-4,dot(h,n));
    let inverse_n2=1.0/(hn*hn);let inverse_n4=inverse_n2*inverse_n2;
    let hh=dot(h,h);
    return (1.0/3.14159265358979323846)*inverse_roughness_squared
        *exp(inverse_roughness_squared*(1.0-inverse_n2*hh))*hh*inverse_n4;
}
struct HairSurface {
    normal:vec3<f32>, roughness:f32,
    view:vec3<f32>, sheen_importance:f32,
    vertex_normal:vec3<f32>, fresnel_strength:f32,
    // m_Kajiya.wsTangent: cos(angle) * tangent + sin(angle) * bitangent.
    tangent:vec3<f32>, luminance_hack:f32,
    albedo:vec3<f32>, noise_shift:f32,
    sheen_color:vec3<f32>, noise_mask:f32,
    // userData.specularMask, already INVPI-scaled.
    specular_mask:vec3<f32>, translucency_flags:u32,
    transmittance:vec3<f32>, primary_power:f32,
    // primary intensity, shift; secondary power, intensity, shift.
    lobes:vec4<f32>, secondary_shift:f32,
    // translucency/intensity, distortion, power, min.
    translucency:vec4<f32>, translucency_onset:f32,
}
var<private> hair_surface:HairSurface;
// ShiftTangent.
fn hair_shift(tangent:vec3<f32>,normal:vec3<f32>,shift:f32)->vec3<f32> {
    return normalize(tangent+shift*normal);
}
// BRDF::SpecularTerm (Kajiya-Kay).
fn hair_kajiya(tangent:vec3<f32>,light:vec3<f32>,view:vec3<f32>,exponent:f32)->f32 {
    let h=normalize(light+view);let th=dot(tangent,h);
    let sin_th=sqrt(max(0.0,1.0-th*th));
    return smoothstep(-1.0,0.0,th)*pow(sin_th,exponent);
}
// BRDF_eye's surface: the cornea (exterior) frame for specular, the
// interior frame (sclera blended to the iris plane by the iris mask) for
// diffuse, and the SSBump occlusion along the interior HL2 basis.
struct EyeSurface {
    normal:vec3<f32>, inverse_roughness_squared:f32,
    view:vec3<f32>, iris_mask:f32,
    interior_normal:vec3<f32>, specular_factor:f32,
    albedo:vec3<f32>, ambient_occlusion:f32,
    occlusion:vec3<f32>,
    basis_r:vec3<f32>, basis_g:vec3<f32>, basis_b:vec3<f32>,
    // Internal caustic: the gaze, the iris (interior) tangent frame, the
    // unrefracted UV, and (eye/causticStrength, eye/internalCaustic).
    eye_direction:vec3<f32>, iris_tangent:vec3<f32>, iris_bitangent:vec3<f32>,
    caustic_uv:vec2<f32>, caustic:vec2<f32>,
}
var<private> eye_surface:EyeSurface;
