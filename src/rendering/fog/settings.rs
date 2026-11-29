//! 306840's environment inputs, retaining the original units and defaults.
use super::world::{FogRamp, WorldFog, WorldFogEffects, WorldFogInput};
use crate::assets::{
    archive::Catalog,
    entities::EnvironmentRenderParameters,
    environment::{ParameterReader, ParameterSource},
};
use bevy_math::{Vec3, Vec4};

pub struct FogSettings {
    pub shadow: FogShadowSettings,
    pub fog: WorldFog,
    pub effects: WorldFogEffects,
    pub inverse_frequency: f32,
    pub focus_distance: f32,
    pub light_canvas: LightCanvasSettings,
    pub color_lut: String,
    pub noise_map: String,
    pub rays: super::rays::RaySettings,
    pub sun_sprite: super::sun_sprite::SunSpriteSettings,
}

#[derive(Clone, Debug, PartialEq)]
pub struct FogShadowSettings {
    pub image: String,
    pub extent: f32,
}

/// 3110e0's second 2ff520 call uses its own environment parameters,
/// independently of the first canvas's renderer world wind.
#[derive(Debug, PartialEq)]
pub struct LightCanvasSettings {
    pub inverse_frequency: f32,
    pub focus_distance: f32,
    pub wind: Vec3,
}
impl FogSettings {
    /// Sun values are the renderer's current toward-sun direction and color,
    /// supplied by the same environment producer as clouds and parallel lights.
    pub fn load(
        catalog: &Catalog,
        parameters: &EnvironmentRenderParameters,
        sun: Option<(Vec3, Vec3)>,
        far_clip: f32,
    ) -> Result<Self, String> {
        let read = ParameterReader {
            catalog,
            parameters,
        };
        Self::resolve(&read, sun, far_clip)
    }

    pub fn resolve(
        read: &impl ParameterSource,
        sun: Option<(Vec3, Vec3)>,
        far_clip: f32,
    ) -> Result<Self, String> {
        let ramp = |prefix: &str| -> Result<FogRamp, String> {
            Ok(FogRamp {
                start: read.scalar(&format!("{prefix}/startdistance"))?,
                end: read.scalar(&format!("{prefix}/enddistance"))?,
                extinction: read.scalar(&format!("{prefix}/extinctioncoefficient"))?,
                color_start: Vec4::from_array(read.vector(&format!("{prefix}/colorstart"))?),
                color_end: Vec4::from_array(read.vector(&format!("{prefix}/colorend"))?),
                use_color_end: read.boolean(&format!("{prefix}/usecolorend"))?,
            })
        };
        // 306840 reads these inputs before selecting the actual-sun values.
        let theta = read.scalar("atm/worldfog/scatteringangletheta")?;
        let phi = read.scalar("atm/worldfog/scatteringanglephi")?;
        // 306840 reads the artist-facing colour, not the separate renderer
        // scatteringColor parameter (live metadata key 1422aebc8).
        let authored_color =
            Vec4::from_array(read.vector("atm/worldfog/artistscatteringcolor")?).truncate();
        let direction = if read.boolean("atm/worldfog/useactualsundirection")? {
            sun.ok_or("fog requests unresolved current sun direction")?
                .0
        } else {
            Vec3::from_array(crate::render_shadow::environment_sun_direction(theta, phi))
        };
        let color = if read.boolean("atm/worldfog/useactualsuncolor")? {
            sun.ok_or("fog requests unresolved current sun color")?.1
        } else {
            authored_color
        };
        let input = WorldFogInput {
            distance: ramp("atm/worlddistancefog")?,
            vertical: ramp("atm/worldverticalfog")?,
            height_start: read.scalar("atm/worldverticalfog/verticalstartdistance")?,
            height_end: read.scalar("atm/worldverticalfog/verticalenddistance")?,
            density_falloff: read.scalar("atm/worldverticalfog/densityfalloffspeed")?,
            scattering_intensity: read.scalar("atm/worldfog/scatteringintensity")?,
            scattering_phase: read.scalar("atm/worldfog/scatteringphase")?,
            scattering_direction: direction,
            scattering_color: color,
            god_rays: read.boolean("atm/worldfog/enablegodrays")?,
            turbulence: read.boolean("atm/worldfogturbulence/useturbulence")?,
        };
        Ok(Self {
            shadow: FogShadowSettings {
                image: read.image_source("ocean/projectedshadowheightmap")?,
                extent: read.scalar("ocean/projectedshadowheightmapextent")?,
            },
            fog: WorldFog::prepare(input),
            rays: super::rays::RaySettings::resolve(read, sun.map(|(direction, _)| direction))?,
            sun_sprite: super::sun_sprite::SunSpriteSettings::resolve(
                read,
                sun.map(|(direction, _)| direction),
            )?,
            effects: WorldFogEffects {
                far_clip,
                scattering_depth_start: read.scalar("atm/worldfog/scatteringdepthdist")?,
                god_ray_shadow: read.scalar("atm/worldfog/godrayshadow")?,
                turbulence_start: read.scalar("atm/worldfogturbulence/startdistance")?,
                turbulence_end: read.scalar("atm/worldfogturbulence/enddistance")?,
                turbulence_color: Vec4::from_array(read.vector("atm/worldfogturbulence/color")?)
                    .truncate(),
            },
            inverse_frequency: read.scalar("atm/worldfogturbulence/inversebasefrequency")?,
            focus_distance: read.scalar("atm/worldfogturbulence/focusdistance")?,
            light_canvas: LightCanvasSettings {
                inverse_frequency: read
                    .scalar("atm/lightscatteringturbulence/inversebasefrequency")?,
                focus_distance: read.scalar("atm/lightscatteringturbulence/focusdistance")?,
                wind: Vec4::from_array(read.vector("atm/lightscatteringturbulence/winddirection")?)
                    .truncate(),
            },
            noise_map: read.image_source("noisemap")?,
            color_lut: read
                .image_source("atm/worlddistancefog/colorlut")?
                .trim_matches('"')
                .trim_end_matches(".curvefloat")
                .to_owned(),
        })
    }
}

