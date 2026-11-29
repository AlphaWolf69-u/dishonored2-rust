//! Finite wave collision-height raster mesh from 1402fa4e0.

pub struct WaveCollisionMesh {
    pub vertices: Vec<[f32; 2]>,
    pub indices: Vec<u32>,
}

/// The wave factory passes simulation_resolution/4 (128). The extra 48 cells
/// on each side allow displaced triangles to cover the collision target edges.
pub fn build_wave_collision_mesh(resolution: u32) -> Result<WaveCollisionMesh, String> {
    if resolution < 2 {
        return Err("wave collision resolution must exceed one".into());
    }
    let width = resolution
        .checked_add(96)
        .ok_or("wave collision width overflow")?;
    let vertex_count = width
        .checked_mul(width)
        .ok_or("wave collision vertex count overflow")?;
    let index_count = (u64::from(width) + 1) * u64::from(width - 1) * 2 - 2;
    if index_count > u64::from(u32::MAX) {
        return Err("wave collision index count overflow".into());
    }
    let mut vertices = Vec::with_capacity(vertex_count as usize);
    for y in 0..width {
        for x in 0..width {
            vertices.push([
                (x as f32 - 48.) / (resolution - 1) as f32,
                (y as f32 - 48.) / (resolution - 1) as f32,
            ]);
        }
    }
    let mut indices = Vec::with_capacity(index_count as usize);
    let mut next = 0;
    for y in 0..width - 1 {
        for _ in 0..width {
            indices.extend([next, next + width]);
            next += 1;
        }
        if y < width - 2 {
            indices.extend([next + width - 1, next]);
        }
    }
    Ok(WaveCollisionMesh { vertices, indices })
}

