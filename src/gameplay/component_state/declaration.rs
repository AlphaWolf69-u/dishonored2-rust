//! Component declaration scheduling fields (00cc90/00cd20/74f770).
#[derive(Clone, Debug)]
pub struct DeclarationScheduling {
    pub update_mask: u32,
    pub start_phases: u32,
    pub priority: i32,
    pub flags: u8,
}
impl DeclarationScheduling {
    /// Reflected98ff10/990570 property, independent of the update-mask setter.
    pub fn starts_on_spawn(&self) -> bool {
        self.flags & 4 != 0
    }
    pub fn set_start_on_spawn(&mut self, enabled: bool) {
        self.flags = (self.flags & !4) | (u8::from(enabled) << 2);
    }
    /// 00cc90 initializes these fields after the generic resource/declaration
    /// constructor. Unrelated upper flag bits survive construction.
    pub fn from_base_flags(flags: u8) -> Self {
        Self {
            update_mask: 0,
            start_phases: 0x1f,
            priority: 8,
            flags: (flags & 0xfc) | 4,
        }
    }
    /// 74f770 adds the reference-frame component's scheduling mask.
    pub fn reference_frame(flags: u8) -> Self {
        let mut state = Self::from_base_flags(flags);
        state.add_updates(0x10);
        state
    }
    /// Complete00cd20: OR update phases and derive flag4 from mask bits0/2.
    pub fn add_updates(&mut self, mask: u32) {
        self.flags &= !4;
        self.update_mask |= mask;
        if self.update_mask & 5 == 0 {
            self.flags |= 4;
        }
    }
}

