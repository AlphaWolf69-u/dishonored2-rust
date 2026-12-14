/// Verified native vertex/fragment pairs; layout is part of each program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShadowDepthProgram {
    Skinned {
        influences: u8,
        alpha: bool,
        dither: bool,
    },
    Opaque,
    /// vertex.decl useMultiInstancing=1, no skinning/look-at/wind/alpha branch.
    WorldOpaque,
    WorldAlpha,
    WorldVistaAlpha,
    /// Installed dfe9d6cb: real per-instance current wind, remap and matrix rows.
    WorldVegetation,
    WorldVegetationFixed,
    RigidAlpha,
    /// Installed VS14200/PS14201: raw color.xyz/normal.xy and 208-byte CB.
    Vegetation,
}

impl ShadowDepthProgram {
    // All supported model, world and skinned vertex/fragment interfaces.
    // Unknown skin weight counts and opaque dither have no program.
    pub(crate) const ALL: &[Self] = &[
        Self::Opaque,
        Self::WorldOpaque,
        Self::WorldAlpha,
        Self::WorldVistaAlpha,
        Self::WorldVegetation,
        Self::WorldVegetationFixed,
        Self::RigidAlpha,
        Self::Vegetation,
        Self::Skinned {
            influences: 4,
            alpha: false,
            dither: false,
        },
        Self::Skinned {
            influences: 4,
            alpha: true,
            dither: false,
        },
        Self::Skinned {
            influences: 4,
            alpha: true,
            dither: true,
        },
        Self::Skinned {
            influences: 8,
            alpha: false,
            dither: false,
        },
        Self::Skinned {
            influences: 8,
            alpha: true,
            dither: false,
        },
        Self::Skinned {
            influences: 8,
            alpha: true,
            dither: true,
        },
    ];

    pub(crate) fn vertex(self) -> &'static str {
        match self {
            Self::WorldAlpha | Self::WorldVistaAlpha => "vertex_alpha",
            Self::WorldVegetationFixed => "vertex_fixed",
            _ => "vertex",
        }
    }

    pub(crate) fn fragment(self) -> Option<&'static str> {
        match self {
            Self::Opaque | Self::WorldOpaque | Self::Skinned { alpha: false, .. } => None,
            Self::WorldVistaAlpha => Some("fragment_vista"),
            _ => Some("fragment"),
        }
    }

    pub(crate) fn sources(self) -> &'static [(&'static str, &'static str)] {
        macro_rules! units {
            ($($name:literal),+) => {
                &[$(($name, include_str!(concat!("../../../assets/shaders/dh2_", $name, ".wgsl")))),+]
            };
        }
        match self {
            Self::Opaque => units!("shadow_opaque"),
            Self::WorldOpaque | Self::WorldAlpha | Self::WorldVistaAlpha => {
                units!("shadow_world_project", "shadow_world")
            }
            Self::WorldVegetation | Self::WorldVegetationFixed => units!(
                "animate_vegetation",
                "shadow_world_project",
                "shadow_world_vegetation"
            ),
            Self::RigidAlpha => units!("shadow_alpha"),
            Self::Vegetation => units!("animate_vegetation", "shadow_vegetation"),
            Self::Skinned { .. } => units!("shadow_skin"),
        }
    }

    pub(crate) fn source(self) -> String {
        let mut source = if let Self::Skinned {
            influences, dither, ..
        } = self
        {
            format!("const SKIN_INFLUENCES:u32={influences}u;\nconst SKIN_DITHER:bool={dither};\n")
        } else {
            String::new()
        };
        for &(_, unit) in self.sources() {
            source.push_str(unit);
            source.push('\n');
        }
        source
    }
}
