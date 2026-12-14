//! The rewrite's program number is part of the surface uniform ABI.
//! Register it once together with the material stage switches. Cargo
//! enumerates these same rows even when no level uses the material.

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stages {
    pub vertex: &'static str,
    pub fragment: &'static str,
}

impl Stages {
    pub fn forward(self, decal: bool, basis: bool) -> Self {
        let vertex = match self.vertex {
            "DH2_VERTEX_PROBE" if !basis => "",
            "DH2_VERTEX_PROBE" => self.vertex,
            _ if decal => "",
            _ => self.vertex,
        };
        Self {
            vertex,
            fragment: if decal { "" } else { self.fragment },
        }
    }
}

macro_rules! surface_programs {
    ($($name:ident = $id:literal => ($vertex:literal, $fragment:literal)),+ $(,)?) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(u32)]
        pub enum Program { $($name = $id,)+ }

        impl Program {
            pub const ALL: &'static [Self] = &[$(Self::$name,)+];

            pub fn from_uniform(value: u32) -> Self {
                Self::ALL.get(value as usize).copied().unwrap_or(Self::Unsupported)
            }

            pub const fn stages(self) -> Stages {
                match self {
                    $(Self::$name => Stages { vertex: $vertex, fragment: $fragment },)+
                }
            }
        }
        const _: () = {
            let mut index = 0;
            while index < Program::ALL.len() {
                assert!(Program::ALL[index] as usize == index);
                index += 1;
            }
        };
    }
}

// A vertex switch also selects the matching fragment input interface.
// The second switch applies only to the fragment.
surface_programs! {
    Unsupported = 0 => ("", ""),
    Default = 1 => ("DH2_VERTEX_PROBE", ""),
    Vegetation = 2 => ("DH2_VERTEX_PROBE", ""),
    Water = 3 => ("", ""),
    Vista = 4 => ("", ""),
    InteriorVolume = 5 => ("", ""),
    Filling = 6 => ("DH2_VERTEX_PROBE", ""),
    Sky = 7 => ("", ""),
    Clouds = 8 => ("", ""),
    SimpleSprite = 9 => ("", ""),
    BoatVolume = 10 => ("", ""),
    Skin = 11 => ("DH2_VERTEX_PROBE", "DH2_SKIN"),
    Hair = 12 => ("", "DH2_HAIR"),
    Eye = 13 => ("DH2_EYE", ""),
    InGameIggy = 14 => ("", "DH2_IGGY3D"),
}

impl Program {
    pub fn sky(self) -> bool {
        self.far_depth(true)
    }

    pub fn far_depth(self, project_clouds: bool) -> bool {
        self == Self::Sky || (self == Self::Clouds && project_clouds)
    }
}
