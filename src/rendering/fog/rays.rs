//! Sun mask inputs and 309da0's projected mask quad. Sunlight inside the fog
//! uses a separate shadow march; this projection is the radial light-ray path.
use crate::assets::environment::ParameterSource;
use bevy_math::{Mat4, UVec2, Vec3, Vec4};
#[derive(Clone, Copy, Debug)]
pub struct RaySettings {
    pub mask_size: f32,
    pub direction: Option<Vec3>,
    pub add_scattering: bool,
    pub depth_start: f32,
    pub threshold_bias: Vec3,
    pub threshold_scale: Vec3,
    pub color: Vec4,
    pub density: f32,
    pub decay: f32,
    pub weight: f32,
}
impl RaySettings {
    pub fn resolve(read: &impl ParameterSource, sun: Option<Vec3>) -> Result<Self, String> {
        // Retain all authored branches in prepared area tracks, even when the
        // current world disables its mask or selects the actual sun direction.
        let theta = read.scalar("godraysmask/angletheta")?;
        let phi = read.scalar("godraysmask/anglephi")?;
        let direction = if read.boolean("godraysmask/usesundirection")? {
            sun
        } else {
            Some(Vec3::from_array(
                crate::render_shadow::environment_sun_direction(theta, phi),
            ))
        };
        Ok(Self {
            mask_size: read.scalar("atm/worldfog/godraymasksize")?,
            direction,
            add_scattering: read.boolean("godraysmask/addsunscattering")?,
            depth_start: read.scalar("godraysmask/depthdist")?,
            threshold_bias: Vec4::from_array(read.vector("godraysmask/thresholdbias")?).truncate(),
            threshold_scale: Vec4::from_array(read.vector("godraysmask/thresholdscale")?)
                .truncate(),
            color: Vec4::from_array(read.vector("atm/worldfog/godraycolor")?),
            density: read.scalar("godraysmask/density")?,
            decay: read.scalar("godraysmask/decay")?,
            weight: read.scalar("godraysmask/weight")?,
        })
    }
    /// Input matrix takes game Z-up positions. The original projects an
    /// absolute point at 90% of r_zfar, rather than adding the camera position.
    pub fn project(
        &self,
        clip_from_game_world: Mat4,
        far_clip: f32,
        extent: UVec2,
    ) -> Result<Option<RayProjection>, String> {
        RayProjection::project(
            self.direction,
            self.mask_size,
            clip_from_game_world,
            far_clip,
            extent,
        )
    }
}
#[derive(Clone, Copy, Debug)]
pub struct RayProjection {
    pub transform1: Vec4,
    pub transform2: Vec4,
}
impl RayProjection {
    /// 309da0 and 30a800 use the same absolute point and percent-size quad.
    pub fn project(
        direction: Option<Vec3>,
        size: f32,
        clip_from_game_world: Mat4,
        far_clip: f32,
        extent: UVec2,
    ) -> Result<Option<Self>, String> {
        if !(size > 0.) {
            return Ok(None);
        }
        let direction =
            direction.ok_or("atmosphere projection requests unresolved world sun direction")?;
        let position = direction * far_clip * f32::from_bits(0x3f666666);
        let clip = clip_from_game_world * position.extend(1.);
        let rcp = 1. / clip.w;
        if !(clip.z * rcp > 0.) {
            return Ok(None);
        }
        let radius = size * f32::from_bits(0x3c23d70a);
        let aspect = extent.x as f32 / extent.y as f32;
        Ok(Some(Self {
            transform1: Vec4::new(radius, 0., 0., radius * aspect),
            transform2: Vec4::new(clip.x * rcp, clip.y * rcp, 0., aspect),
        }))
    }
}

