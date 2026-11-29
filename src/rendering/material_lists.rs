//! World material-list selection after program, visibility and instance admission.
//! World surfaces use 339160's exact-value key; models use 3386a0's intervals.

/// 14033b350 at 14033ba23..14033bab8 adds a second model draw to the
/// masking list after ordinary surface admission. The selected masking bank
/// must exist; 140342640 reads the object's bend-time parameter with zero
/// fallback. The first runtime stage-sort threshold excludes boat volumes.
/// Keep the ordered positive comparison: NaN factors are rejected, while
/// the original unordered stage-sort comparison admits NaN sort values.
pub fn model_masking_admitted(
    masking_program_present: bool,
    bend_time_factor: f32,
    stage_sort: [f32; 2],
    boat_sort: f32,
) -> bool {
    masking_program_present
        && bend_time_factor > 0.0
        && stage_sort[0] + stage_sort[1] != boat_sort
}

/// Destinations identified by 33bf30's worldSort context and list diagnostics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WorldDrawList {
    Blend,
    Decal,
    Opaque,
    /// Zero-based index into the caller's dark-vision layer lists.
    DarkVision(u8),
    Water,
    BoatVolume,
    SkyClouds,
    OpaqueWind,
    InteriorVolume,
}

/// The finalized fields read by 339160. Shader bank admission and ordinary
/// visibility remain with the source owner; these fields do not imply either.
#[derive(Clone, Copy, Debug)]
pub struct WorldMaterial {
    pub flags_48: u8,
    pub flags_4a: u8,
    pub flags_4b: u8,
    pub main_blend_state: u32,
    pub stage_sort: [f32; 2],
    /// Material+140, base-bank slot20, independent of ordinary MAIN presence.
    pub darkvision_program_present: bool,
}

/// 339160's switch kernel. The input key is composed by world_draw_list below.
/// A raw key selecting a layer with layer==0 is outside the source contract;
/// return None rather than reproducing its unchecked negative pointer index.
pub fn select_world_draw_list(
    key: u32,
    decal_front: bool,
    darkvision_layer: u8,
) -> Option<WorldDrawList> {
    Some(match key {
        0 => WorldDrawList::Blend,
        1 if !decal_front => WorldDrawList::Blend,
        1 | 3 => WorldDrawList::Decal,
        4..=7 => WorldDrawList::DarkVision(darkvision_layer.checked_sub(1)?),
        8 | 10 => WorldDrawList::Water,
        0x12 => WorldDrawList::BoatVolume,
        0x20 | 0x22 => WorldDrawList::SkyClouds,
        0x42 => WorldDrawList::OpaqueWind,
        0x80 | 0x82 => WorldDrawList::InteriorVolume,
        _ => WorldDrawList::Opaque,
    })
}

/// 339160's material key and dark-vision admission. `darkvision_mask` is the
/// caller's view mask OR the renderer's global mask; neither is invented here.
/// Threshold indices follow 351210: boat0, water5. stageSortAdjust participates
/// in both ordered equality tests; this is not the model interval predicate.
pub fn world_draw_list(
    material: WorldMaterial,
    thresholds: [f32; 10],
    darkvision_mask: u32,
) -> Option<WorldDrawList> {
    let layer = material.flags_4a >> 5;
    let implicit_layer = layer != 0 && !material.darkvision_program_present;
    if implicit_layer && darkvision_mask.wrapping_mul(2) >> layer & 1 == 0 {
        return None;
    }
    let is_decal = material.flags_48 & 0x10 != 0;
    let decal_type = material.flags_4a >> 2 & 3;
    let decal_front = is_decal && matches!(decal_type, 0 | 3);
    let sort = material.stage_sort[1] + material.stage_sort[0];
    let key = u32::from(is_decal)
        + u32::from(material.flags_48 & 0x80)
        + u32::from(material.flags_48 & 0x40)
        + (u32::from(material.flags_4b & 3 != 0) << 5)
        + (u32::from(sort == thresholds[0]) << 4)
        + (u32::from(sort == thresholds[5]) << 3)
        + (u32::from(implicit_layer) << 2)
        + (u32::from(material.main_blend_state & 1 == 0) << 1);
    select_world_draw_list(key, decal_front, layer)
}

