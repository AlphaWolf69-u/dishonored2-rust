//! Finite FX shader inputs shared by material decoding, drawing and the DXIL build.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Program {
    Default,
    Distortion,
    ScrollingWater,
    Liquid,
    Dissolve,
    Fire,
    AddLiquid,
    Water,
}

impl Program {
    pub const NAMES: &'static [(&'static str, Self)] = &[
        ("particle/add_default", Self::Default),
        ("particle/dist_blur", Self::Distortion),
        ("particle/scrolling_water", Self::ScrollingWater),
        ("particle/liquid", Self::Liquid),
        ("particle/dissolve", Self::Dissolve),
        ("particle/fire", Self::Fire),
        ("particle/add_liquid", Self::AddLiquid),
        ("particle/water", Self::Water),
        ("particle/blood", Self::Water),
    ];
    pub fn lighting_limit(self) -> u8 {
        match self {
            Self::Water | Self::Default | Self::ScrollingWater => 3,
            Self::Distortion | Self::Liquid | Self::Dissolve | Self::Fire | Self::AddLiquid => 0,
        }
    }
    pub fn supports_opaque(self, light: u8) -> bool {
        self == Self::Liquid || (self == Self::Water && light == 1)
    }
}

/// 1401fbad0 publishes non-alpha particle renderers as model surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ParticlePhase {
    Colour,
    Masking,
    OpaqueDepth,
    OpaqueColour,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Variant {
    program: Program,
    light: u8,
    water: u8,
    phase: ParticlePhase,
    accumulation: bool,
    strip: bool,
}

impl Variant {
    pub fn new(
        program: Program,
        light: u8,
        water: u8,
        phase: ParticlePhase,
        accumulation: bool,
        strip: bool,
    ) -> Option<Self> {
        use ParticlePhase::*;
        if light > program.lighting_limit()
            || water
                > if program == Program::ScrollingWater {
                    3
                } else {
                    0
                }
        {
            return None;
        }
        if accumulation && phase != Colour
            || program == Program::Distortion && (accumulation || phase != Colour)
        {
            return None;
        }
        if matches!(phase, OpaqueDepth | OpaqueColour) && !program.supports_opaque(light) {
            return None;
        }
        Some(Self {
            program,
            light,
            water,
            phase,
            accumulation,
            strip,
        })
    }
    pub fn vertex(self) -> &'static str {
        match (self.strip, self.phase == ParticlePhase::OpaqueDepth) {
            (true, true) => "particle_strip_depth_vertex",
            (true, false) => "particle_strip_vertex",
            (false, true) => "particle_depth_vertex",
            (false, false) => "particle_vertex",
        }
    }
    pub fn fragment(self) -> &'static str {
        if self.phase == ParticlePhase::OpaqueDepth {
            "particle_depth_fragment"
        } else if self.program == Program::Distortion {
            "particle_distortion_fragment"
        } else if self.accumulation {
            "particle_accumulation_fragment"
        } else {
            "particle_fragment"
        }
    }
    pub fn constants(self) -> [(&'static str, u32); 12] {
        use Program::*;
        let p = self.program;
        [
            ("particle_lighting_mode", self.light.into()),
            ("particle_distortion_mode", (p == Distortion) as u32),
            ("particle_scrolling_water", (p == ScrollingWater) as u32),
            ("particle_liquid", (p == Liquid) as u32),
            ("particle_dissolve", (p == Dissolve) as u32),
            ("particle_add_liquid", (p == AddLiquid) as u32),
            ("particle_fire", (p == Fire) as u32),
            ("particle_water", (p == Water) as u32),
            ("particle_water_alpha_mask_spec", u32::from(self.water & 1)),
            ("particle_water_mesh", u32::from(self.water >> 1)),
            (
                "particle_masking",
                (self.phase == ParticlePhase::Masking) as u32,
            ),
            (
                "particle_opaque",
                matches!(
                    self.phase,
                    ParticlePhase::OpaqueDepth | ParticlePhase::OpaqueColour
                ) as u32,
            ),
        ]
    }
}
