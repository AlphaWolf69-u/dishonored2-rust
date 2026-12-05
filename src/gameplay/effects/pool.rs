//! 221b80's shared free-list to group-list transfer. The owner retains the
//! pool's lock; mutable borrows prevent concurrent edits through this function.

/// Links belong to the shared pool, not to a single running group. Initialization
/// is supplied by its owner; this type does not guess a free-chain layout.
pub struct EffectPoolLinks {
    pub next: Vec<u16>,
    pub free_head: u16,
    pub allocated_count: u16,
}
impl EffectPoolLinks {
    /// 19a1d0 -> 19f3d0 initializes this family's 64 slots in ascending order.
    /// Other FX families have their own capacities and must not reuse this limit.
    pub fn environment() -> Self {
        Self::ascending(64)
    }
    ///19a250/19f4a0:64 shared FSDisto parameter-family slots.
    pub fn screen_distortion() -> Self {
        Self::ascending(64)
    }
    ///19a3f0/19f710:32 shared fullscreen-quad runtimes.
    pub fn screen_quads() -> Self {
        Self::ascending(32)
    }
    ///19a010/19f160: 32 shared camera-shake slots (FX manager +0x8d9d8,
    ///acquired by 222f80 through 221940 for 22d700's start).
    pub fn camera_shakes() -> Self {
        Self::ascending(32)
    }
    ///19a6e0: 32 shared screen-fade slots (FX manager +0x8c970, acquired by
    ///222f80 through 222180 for 22a570's start).
    pub fn screen_fades() -> Self {
        Self::ascending(32)
    }
    ///19a760/19fbf0: 64 shared skin-decal slots (FX manager +0x727c8,
    ///acquired by 222f80 through 222240 for 22e8e0's start).
    pub fn skin_decals() -> Self {
        Self::ascending(64)
    }
    ///19a2f0/19f570: sixteen shared FOV-family slots.
    pub fn fov() -> Self {
        Self::ascending(16)
    }
    ///19a650/19fa50:32 shared rumble-family slots.
    pub fn rumble() -> Self {
        Self::ascending(32)
    }

    /// 19a470 -> 19f7e0: shared parent FX-instance storage.
    pub fn instances() -> Self {
        Self::ascending(1024)
    }

    /// 19a5b0 -> 19f980: shared particle-system family storage.
    pub fn particles() -> Self {
        Self::ascending(1024)
    }

    ///19a510 ->19f8b0: 128 shared light-family slots. Runtime slots retain
    ///their renderer allocation across releases; links are reused in source order.
    pub fn lights() -> Self {
        Self::ascending(128)
    }

    /// 19a0b0 -> 19f230: 256 live decal-FX entries. This family pool is
    /// distinct from the renderer's configurable 4..128 projection records.
    pub fn decals() -> Self {
        Self::ascending(256)
    }

    /// 19a7e0 ->19fcc0 initializes each ordinary/attached sound family.
    pub fn sounds() -> Self {
        Self::ascending(512)
    }

    fn ascending(capacity: u16) -> Self {
        Self {
            next: (1..capacity).chain(std::iter::once(u16::MAX)).collect(),
            free_head: 0,
            allocated_count: 0,
        }
    }

    pub fn acquire(&mut self, group_head: &mut u16) -> Result<bool, String> {
        acquire(
            &mut self.free_head,
            group_head,
            &mut self.next,
            &mut self.allocated_count,
        )
    }

    ///21eb00/21eec0 share this ordered active-chain traversal. The callback
    ///updates a live entry and returns true, or retires an inactive entry and
    ///returns false. Retirement completes before its link returns to the pool.
    ///An entry becoming inactive during update stays linked until the next tick.
    pub fn update_chain(
        &mut self,
        head: &mut u16,
        mut update_or_retire: impl FnMut(u16) -> Result<bool, String>,
    ) -> Result<u32, String> {
        let mut current = *head;
        let mut previous = None;
        let mut updated = 0;
        let mut visited = 0;
        while current != u16::MAX {
            visited += 1;
            if visited > self.next.len() {
                return Err("FX chain contains a cycle".into());
            }
            let next = *self
                .next
                .get(usize::from(current))
                .ok_or_else(|| format!("FX link {current} exceeds pool capacity"))?;
            if update_or_retire(current)? {
                updated += 1;
                previous = Some(current);
            } else if let Some(previous) = previous {
                self.release(current)?;
                self.next[usize::from(previous)] = next;
            } else {
                self.release_head(head)?;
            }
            current = next;
        }
        Ok(updated)
    }

    /// 2225f0's head release. Returned storage is pushed onto the free chain.
    pub fn release_head(&mut self, group_head: &mut u16) -> Result<(), String> {
        let index = *group_head;
        let next = self.release(index)?;
        *group_head = next;
        Ok(())
    }

    /// The same transfer is used for an inactive interior link by 21eec0;
    /// its caller reconnects the previous node to this returned successor.
    pub(super) fn release(&mut self, index: u16) -> Result<u16, String> {
        let link = self
            .next
            .get_mut(usize::from(index))
            .ok_or_else(|| format!("FX release index {index} exceeds pool capacity"))?;
        let next = *link;
        *link = self.free_head;
        self.free_head = index;
        self.allocated_count = self.allocated_count.wrapping_sub(1);
        Ok(next)
    }
}
pub fn acquire(
    free_head: &mut u16,
    group_head: &mut u16,
    links: &mut [u16],
    allocated_count: &mut u16,
) -> Result<bool, String> {
    if *free_head == u16::MAX {
        return Ok(false);
    }
    let index = *free_head;
    let link = links
        .get_mut(usize::from(index))
        .ok_or_else(|| format!("FX free-list index {index} exceeds pool capacity"))?;
    *free_head = *link;
    *link = *group_head;
    *group_head = index;
    *allocated_count = allocated_count.wrapping_add(1);
    Ok(true)
}
