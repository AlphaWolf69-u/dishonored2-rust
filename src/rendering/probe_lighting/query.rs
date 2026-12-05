//! Native CPU Voronoi selection: 382d90,383d80,383750,382f90.
use super::ProbeLightingSet;
#[derive(Clone, Debug)]
pub struct CellGeometry {
    pub center: [f32; 3],
    pub quads: Vec<Quad>,
}
#[derive(Clone, Debug)]
pub struct Quad {
    position: [f32; 3],
    normal: [f32; 3],
    u: [f32; 3],
    v: [f32; 3],
}

pub(super) fn geometry_crc(cells: &[CellGeometry]) -> u32 {
    let mut crc = flate2::Crc::new();
    for cell in cells {
        crc.update(&(cell.quads.len() as u64).to_le_bytes());
        for word in cell.center.iter().chain(cell.quads.iter().flat_map(|quad| {
            quad.position
                .iter()
                .chain(&quad.normal)
                .chain(&quad.u)
                .chain(&quad.v)
        })) {
            crc.update(&word.to_le_bytes());
        }
    }
    crc.sum()
}
fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn geometry(
    center: [f32; 3],
    samples: &[crate::bprobe::Sample],
    indices: &[usize],
) -> Result<CellGeometry, String> {
    let mut quads = Vec::new();
    for &i in indices {
        let sample = samples.get(i).ok_or("Voronoi sample index outside probe")?;
        if sample.values[0] < 0.001 {
            continue;
        }
        let normal = sample.direction;
        let t = cross(sub(center, sample.position), normal);
        let l2 = dot(t, t);
        let (t, b) = if l2 <= 1e-6 {
            // FUN_140111840's pole-safe orthogonal basis.
            if normal[2] < -0.9999998807907104 {
                ([0., -1., 0.], [-1., 0., 0.])
            } else {
                let a = 1. / (normal[2] + 1.);
                let xy = -normal[0] * normal[1] * a;
                (
                    [1. - normal[0] * normal[0] * a, xy, -normal[0]],
                    [xy, 1. - normal[1] * normal[1] * a, -normal[1]],
                )
            }
        } else {
            let t = t.map(|v| v / l2.sqrt());
            (t, cross(normal, t))
        };
        // Native r_ILBuild_VoronoiSampleRadiusGrowFactor defaults to1.5.
        quads.push(Quad {
            position: sample.position,
            normal,
            u: t.map(|v| v / (1.5 * sample.values[0])),
            v: b.map(|v| v / (1.5 * sample.values[1])),
        });
    }
    Ok(CellGeometry { center, quads })
}
fn classify(cell: &crate::pnetwork::Cell, g: &CellGeometry, p: [f32; 3]) -> (usize, f32) {
    let mut inside = true;
    let mut score = f32::MAX;
    let mut sum = 0.;
    let mut count = 0;
    for &(origin, normal, skip) in &cell.planes {
        if skip {
            continue;
        }
        let d = dot(sub(p, origin), normal);
        if d >= -0.0 {
            sum += d;
            count += 1;
        } else {
            score = score.min(-d);
            inside = false;
        }
    }
    if !inside {
        return (2, score);
    }
    let delta = sub(p, g.center);
    let distance = dot(delta, delta).sqrt();
    let mut hit = -1.;
    if distance >= 1e-6 {
        let ray = delta.map(|v| v / distance);
        for q in &g.quads {
            let denom = dot(q.normal, ray);
            if denom >= -1e-6 {
                continue;
            }
            let t = dot(q.normal, sub(q.position, g.center)) / denom;
            let d = std::array::from_fn(|a| g.center[a] + ray[a] * t - q.position[a]);
            if dot(d, q.u).abs() < 1. && dot(d, q.v).abs() < 1. {
                hit = f32::max(hit, t);
                if distance < t {
                    sum += t - distance;
                    count += 1;
                }
            }
        }
    }
    if hit > 0. && hit < distance {
        return (1, distance - hit);
    }
    (0, -sum / if count > 1 { count as f32 } else { 1. })
}
fn select_cell(set: &ProbeLightingSet, p: [f32; 3]) -> Option<usize> {
    let (nearest, _) = set.cell_tree.nearest(&set.cell_geometry, p);
    let mut best = [(f32::MAX, usize::MAX); 3];
    for (_, i) in nearest {
        if i == usize::MAX {
            continue;
        }
        let (kind, score) = classify(&set.spatial.cells[i], &set.cell_geometry[i], p);
        if score < best[kind].0 {
            best[kind] = (score, i);
        }
    }
    best.into_iter().find(|v| v.1 != usize::MAX).map(|v| v.1)
}
fn distance(set: &ProbeLightingSet, index: usize, p: [f32; 3]) -> f32 {
    set.spatial.runtime_tetrahedra[index].plane_distance(p)
}
fn select_tetrahedron(set: &ProbeLightingSet, cell: usize, p: [f32; 3]) -> Option<usize> {
    let cell = &set.spatial.cells[cell];
    if cell.tetrahedron_count == 0 {
        return None;
    }
    let mut chosen = cell.first_tetrahedron;
    let mut score = f32::MAX;
    // The first tetrahedron is the cell's fallback; regular tetrahedra start+1.
    for i in 1..cell.tetrahedron_count {
        let index = cell.first_tetrahedron + i;
        let d = distance(set, index, p);
        if d < score {
            score = d;
            chosen = index;
            if d < 0. {
                break;
            }
        }
    }
    Some(chosen)
}

/// Per-object state used by 385da0. A nearest-cell query alone omits both
/// neighbor traversal and the retained cell/tetrahedron containment checks.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct ProbeQuery {
    cell: Option<usize>,
    tetrahedron: Option<usize>,
}
fn visible(set: &ProbeLightingSet, cell: usize, p: [f32; 3]) -> bool {
    let g = &set.cell_geometry[cell];
    let delta = sub(p, g.center);
    let distance = dot(delta, delta).sqrt();
    if distance < 1e-6 {
        return true;
    }
    let ray = delta.map(|x| x / distance);
    let mut hit = -1f32;
    for q in &g.quads {
        let denom = dot(q.normal, ray);
        if denom >= -1e-6 {
            continue;
        }
        let t = dot(q.normal, sub(q.position, g.center)) / denom;
        if t > distance {
            continue;
        }
        let d = std::array::from_fn(|i| g.center[i] + ray[i] * t - q.position[i]);
        if dot(d, q.u).abs() <= 1. && dot(d, q.v).abs() <= 1. && hit <= t {
            hit = t;
        }
    }
    !(hit > 0. && hit < distance)
}
fn contains(set: &ProbeLightingSet, cell: usize, p: [f32; 3]) -> bool {
    set.spatial.cells[cell]
        .planes
        .iter()
        .all(|&(origin, normal, skip)| skip || dot(sub(p, origin), normal) >= -0.)
}
fn neighbor(set: &ProbeLightingSet, cell: usize, p: [f32; 3]) -> Option<usize> {
    let cell = &set.spatial.cells[cell];
    cell.planes
        .iter()
        .zip(&cell.neighbors)
        .find_map(|(&(origin, normal, _), &neighbor)| {
            let neighbor = neighbor?;
            (dot(sub(p, origin), normal) < 0.
                && contains(set, neighbor, p)
                && visible(set, neighbor, p))
            .then_some(neighbor)
        })
}
impl ProbeQuery {
    pub fn select(&mut self, set: &ProbeLightingSet, p: [f32; 3]) -> Option<usize> {
        if self.cell.is_none() {
            self.cell = select_cell(set, p);
            self.tetrahedron = None;
        }
        let cell = self.cell?;
        if !contains(set, cell, p) || !visible(set, cell, p) {
            self.cell = neighbor(set, cell, p).or_else(|| select_cell(set, p));
            self.tetrahedron = None;
        }
        let cell = self.cell?;
        if self
            .tetrahedron
            .is_none_or(|index| distance(set, index, p) > f32::from_bits(0x3a83126f))
        {
            self.tetrahedron = select_tetrahedron(set, cell, p);
        }
        self.tetrahedron
    }
}
