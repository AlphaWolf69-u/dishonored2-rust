//! 325d80's inclusive mip traversal and separable bloom draw schedule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BloomDraw {
    pub source_extent: [u32; 2],
    pub target_extent: [u32; 2],
    pub delta: [f32; 2],
}

#[derive(Clone, Debug, PartialEq)]
pub struct BloomSchedule {
    pub source_mip: usize,
    pub draws: Vec<BloomDraw>,
}

impl BloomSchedule {
    /// `mips` describes the actual shared luminance image's floor-sized views.
    /// Disabled bloom publishes the intrinsic black image instead of any draws.
    pub fn new(
        mips: &[[u32; 2]],
        source_mip: u32,
        target_mip: i32,
        flags: u32,
        resolution_scale: [f32; 2],
    ) -> Result<Option<Self>, String> {
        if flags & 0x100001 != 0 {
            return Ok(None);
        }
        let base = *mips.first().ok_or("bloom needs a luminance image")?;
        if mips.iter().flatten().any(|&v| v == 0) {
            return Err("bloom mip dimensions must be positive".into());
        }
        let source_mip = (source_mip as usize).min(mips.len() - 1);
        let target_mip = (target_mip.max(0) as usize).min(source_mip);
        let mut previous = mips[source_mip];
        let aspect = base[0] as f32 / base[1] as f32;
        let mut draws = Vec::with_capacity(2 * (source_mip - target_mip + 1));
        for level in (target_mip..=source_mip).rev() {
            // Source views floor each mip; temporary targets repeatedly ceil
            // the base, level-1 times. Neither can substitute for the other.
            let mut next = base;
            for _ in 1..level {
                next = next.map(|v| v.div_ceil(2));
            }
            let horizontal = [next[0], previous[1]];
            draws.push(BloomDraw {
                source_extent: previous,
                target_extent: horizontal,
                delta: [(aspect / previous[0] as f32) * resolution_scale[0], 0.0],
            });
            draws.push(BloomDraw {
                source_extent: horizontal,
                target_extent: next,
                delta: [0.0, (1.0 / previous[1] as f32) * resolution_scale[1]],
            });
            previous = next;
        }
        Ok(Some(Self { source_mip, draws }))
    }
}

