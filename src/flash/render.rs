//! Display-list traversal into GPU-ready triangle batches (Iggy's GDraw
//! input). Fill texgen follows `FUN_141089760`/`FUN_141088fa0`/`FUN_141088c80`.
//!
//! Masks and clip layers follow `FUN_141037100`: stencil bits per mask slot,
//! carried on each batch as GDraw's stencil test and set bits.
//!
//! Not yet drawn: filters, cacheAsBitmap, non-normal blend modes beyond the
//! batch flag.
use hashbrown::HashMap;

use super::{
    avm2::{object::Obj, Vm},
    display::{children, concatenated, display_ref, DisplayKind},
    geom::{Affine, Colour},
    player::{self, CharRef},
    tessellate::{fill_edges, triangulate},
    three_d,
};
use crate::assets::iggy::shape::{Fill, Gradient, Shape};

/// Fill sampling mode in the shader.
pub mod mode {
    pub const TEXTURE: u32 = 0;
    pub const RADIAL: u32 = 1;
    pub const FOCAL: u32 = 2;
    /// Texture coordinates into a premultiplied gradient ramp.
    pub const LINEAR_RAMP: u32 = 3;
    /// GDraw's glyph program replicates its R8 coverage into RGBA.
    pub const GLYPH: u32 = 4;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[repr(C)]
pub struct Vertex {
    pub position: [f32; 2],
    pub uv: [f32; 2],
    pub mul: [f32; 4],
    pub add: [f32; 4],
    /// Sampling mode and focal point.
    pub params: [f32; 2],
    /// Perspective divisor `(Z + f·Wh) / f` of 3D content, 1 in 2D: the
    /// GDraw vertex shader divides by it and interpolates texture
    /// coordinates perspective-correctly.
    pub w: f32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Texture {
    White,
    Bitmap(CharRef),
    /// An installed game image bound by IggyFunctions.setTextureForBitmap.
    Game(String),
    /// Index into `DrawList::ramps`.
    Ramp(usize),
    /// Index into `DrawList::glyph_pages`.
    Glyphs(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Batch {
    pub texture: Texture,
    pub repeat: bool,
    pub smooth: bool,
    /// Iggy blend code (1 normal).
    pub blend: u8,
    pub first: u32,
    pub count: u32,
    /// GDraw stencil state: the bits that must be set where this draws (the
    /// finished masks), and the bits it writes instead of colour (a mask
    /// being drawn). Both 0: no stencil.
    pub stencil_test: u8,
    pub stencil_set: u8,
    /// Non-zero: a full-target draw that clears these stencil bits (GDraw
    /// slot `+0x28`), not colour.
    pub stencil_clear: u8,
}

/// Mask slots: GDraw's stencil bits (`FUN_14109a670` resets eight).
const MASK_SLOTS: usize = 8;
/// A free slot whose stencil bit is clean (`-1`) or still set (`-2`).
const FREE: i16 = -1;
const DIRTY: i16 = -2;

/// An object drawn through a filter render target (`FUN_141037930`'s
/// filter branch): its batches go to an offscreen target covering their
/// bounds, the filters run in order, and the result is drawn back with the
/// object's colour transform and blend.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// Batches `first..end` belong to the layer (layers nest).
    pub first: u32,
    pub end: u32,
    /// Stage-space bounds of the layer's vertices.
    pub bounds: [f32; 4],
    pub filters: Vec<super::filter_passes::FilterRecord>,
    /// The colour transform and blend of the composite.
    pub mul: [f32; 4],
    pub add: [f32; 4],
    pub blend: u8,
    /// The stencil test bits in effect for the composite.
    pub stencil_test: u8,
}

fn interpolate_vertex(a: Vertex, b: Vertex, t: f32) -> Vertex {
    let mix = |x: f32, y: f32| x + (y - x) * t;
    Vertex {
        position: [mix(a.position[0], b.position[0]), mix(a.position[1], b.position[1])],
        uv: [mix(a.uv[0], b.uv[0]), mix(a.uv[1], b.uv[1])],
        mul: std::array::from_fn(|index| mix(a.mul[index], b.mul[index])),
        add: std::array::from_fn(|index| mix(a.add[index], b.add[index])),
        params: [mix(a.params[0], b.params[0]), mix(a.params[1], b.params[1])],
        w: mix(a.w, b.w),
    }
}

fn clip_near_plane(polygon: &mut Vec<Vertex>, near: f32) {
    let input = std::mem::take(polygon);
    if input.is_empty() {
        return;
    }
    let mut output = Vec::with_capacity(input.len() + 1);
    let mut previous = *input.last().unwrap();
    let mut previous_inside = previous.w >= near;
    for current in input {
        let current_inside = current.w >= near;
        if current_inside != previous_inside {
            let denominator = current.w - previous.w;
            let t = if denominator.abs() > f32::EPSILON {
                (near - previous.w) / denominator
            } else {
                0.0
            };
            output.push(interpolate_vertex(previous, current, t.clamp(0.0, 1.0)));
        }
        if current_inside {
            output.push(current);
        }
        previous = current;
        previous_inside = current_inside;
    }
    *polygon = output;
}

#[derive(Clone, Debug, Default)]
pub struct DrawList {
    pub vertices: Vec<Vertex>,
    pub batches: Vec<Batch>,
    /// Filtered objects, in the order they begin.
    pub layers: Vec<Layer>,
    /// 64×1 RGBA8 gradient ramps.
    pub ramps: Vec<[u8; 256]>,
    /// Glyph cache pages (`glyph_cache`), as of the end of the build.
    pub glyph_pages: Vec<std::sync::Arc<super::glyph_cache::Page>>,
    /// Keep named images alive until this submitted list retires, even if
    /// its movie is already closed or a map registry has been purged.
    pub named_images: HashMap<String, super::iggy_functions::BoundTexture>,
    pub stage: (f32, f32),
}

/// `FUN_1410947c0`: a 64-texel ramp sampled at ratio `i*4 + 2`, then
/// premultiplied with `(c*a + 0x80 + ((c*a + 0x80) >> 8)) >> 8`.
pub fn gradient_ramp(g: &Gradient) -> [u8; 256] {
    let mut out = [0u8; 256];
    for i in 0..64 {
        let ratio = (i * 4 + 2) as f32;
        let c = match g.stops.iter().position(|(_, r)| *r as f32 >= ratio) {
            Some(0) => g.stops[0].0.map(|v| v as f32),
            Some(k) => {
                let (c0, r0) = g.stops[k - 1];
                let (c1, r1) = g.stops[k];
                let t = if r1 > r0 {
                    (ratio - r0 as f32) / (r1 as f32 - r0 as f32)
                } else {
                    0.0
                };
                std::array::from_fn(|j| c0[j] as f32 + (c1[j] as f32 - c0[j] as f32) * t)
            }
            None => g.stops.last().map_or([0.0; 4], |s| s.0.map(|v| v as f32)),
        };
        let a = c[3].round() as u32;
        for j in 0..3 {
            let v = c[j].round() as u32 * a + 0x80;
            out[i * 4 + j] = ((v + (v >> 8)) >> 8) as u8;
        }
        out[i * 4 + 3] = a as u8;
    }
    out
}

fn matrix(m: &[f32; 6]) -> Affine {
    Affine {
        a: m[0] as f64,
        c: m[1] as f64,
        b: m[2] as f64,
        d: m[3] as f64,
        tx: m[4] as f64,
        ty: m[5] as f64,
    }
}

type Triangles = std::rc::Rc<Vec<[f32; 2]>>;

/// What draw lists of one player reuse from frame to frame: parsed shape
/// characters, and the triangles of each shape fill and glyph layer at the
/// exact scale they were tessellated for (so they are the same triangles a
/// fresh tessellation gives). Script `Graphics` shapes change and are not
/// kept.
#[derive(Default)]
pub struct Cache {
    shapes: HashMap<(usize, u16), Option<std::rc::Rc<Shape>>>,
    /// (library, character, layer, fill, scale bits).
    fills: HashMap<(usize, u16, usize, usize, u32), Triangles>,
    /// (font, glyph, layer, scale bits); the font is held so its address
    /// stays its identity.
    glyphs: HashMap<
        (usize, usize, usize, u32),
        (std::rc::Rc<crate::assets::iggy::font::Font>, Triangles),
    >,
    /// The player's glyph bitmap cache, when the movie sets one
    /// (`IggyPlayerSetBitmapFontCaching`).
    glyph_cache: Option<super::glyph_cache::GlyphCache>,
    /// Fonts with cached glyphs, held so their addresses stay their identity.
    cached_fonts: Vec<std::rc::Rc<crate::assets::iggy::font::Font>>,
}

/// Entries kept before the cache starts over (animated scales add new ones).
const CACHE_LIMIT: usize = 50_000;

impl Cache {
    /// The movie's bitmap font caching (`FUN_14002c440`); `None` draws every
    /// glyph as vectors.
    pub fn set_font_caching(&mut self, caching: Option<super::glyph_cache::FontCaching>) {
        if self.glyph_cache.as_ref().map(|c| c.caching()) != caching {
            self.glyph_cache = caching.map(super::glyph_cache::GlyphCache::new);
            self.cached_fonts.clear();
        }
    }

    fn trim(&mut self) {
        if self.fills.len() > CACHE_LIMIT {
            self.fills.clear();
        }
        if self.glyphs.len() > CACHE_LIMIT {
            self.glyphs.clear();
        }
    }
}

struct Builder<'a> {
    vm: &'a Vm,
    cache: &'a mut Cache,
    /// Batches before this index are closed (a layer began or ended).
    batch_floor: usize,
    /// Per slot: the clip depth it lasts to (`P+0x2290`; FREE / DIRTY) and
    /// the parent whose clip layer claimed it (`P+0x2250`; none for a
    /// script mask).
    slots: [(i16, Option<Obj>); MASK_SLOTS],
    /// Level bytes `P+0x1f94..0x1f97`: allocated, test, set, dirty bits.
    allocated: u8,
    test: u8,
    set: u8,
    dirty: u8,
    /// Objects that are another object's script mask (`DO+0x70`).
    script_masks: Vec<Obj>,
    /// Diagnostic: draw objects whose `visible` is false.
    debug_ignore_visibility: bool,
    out: DrawList,
    ramps: HashMap<Vec<u8>, usize>,
    /// The current 3D world (`P+0x2488`) in stage pixels, inside a 3D subtree.
    world: Option<three_d::Mat4>,
    projection: three_d::Projection,
}

impl Builder<'_> {
    fn push(
        &mut self,
        texture: Texture,
        repeat: bool,
        smooth: bool,
        blend: u8,
        vertices: impl IntoIterator<Item = Vertex>,
    ) {
        let first = self.out.vertices.len() as u32;
        match self.world {
            // 3D content reaches the projection in local units (`FUN_14103b040`).
            Some(world) => {
                let projection = self.projection;
                let projected: Vec<Vertex> = vertices
                    .into_iter()
                    .map(|mut v| {
                        let (p, w) = projection.project(&world, v.position[0], v.position[1]);
                        v.position = p;
                        v.w = w;
                        v
                    })
                    .collect();
                // Flash world movies contain ordinary triangle lists. Clip
                // each triangle against the camera plane before it reaches
                // the GPU. Without this, a point crossing the plane produces
                // an unbounded perspective divisor and a bright diagonal
                // strip across the weapon wheel and other HUD movies.
                for triangle in projected.chunks_exact(3) {
                    let mut polygon = triangle.to_vec();
                    clip_near_plane(&mut polygon, 1e-3);
                    if polygon.len() < 3 {
                        continue;
                    }
                    for index in 1..polygon.len() - 1 {
                        self.out.vertices.extend([
                            polygon[0],
                            polygon[index],
                            polygon[index + 1],
                        ]);
                    }
                }
            }
            None => self.out.vertices.extend(vertices),
        }
        let count = self.out.vertices.len() as u32 - first;
        if count == 0 {
            return;
        }
        let (stencil_test, stencil_set) = (self.test, self.set);
        let mergeable = self.out.batches.len() > self.batch_floor;
        if let Some(last) = self.out.batches.last_mut().filter(|_| mergeable) {
            if last.texture == texture
                && last.repeat == repeat
                && last.smooth == smooth
                && last.blend == blend
                && last.first + last.count == first
                && last.stencil_test == stencil_test
                && last.stencil_set == stencil_set
                && last.stencil_clear == 0
            {
                last.count += count;
                return;
            }
        }
        self.out.batches.push(Batch {
            texture,
            repeat,
            smooth,
            blend,
            first,
            count,
            stencil_test,
            stencil_set,
            stencil_clear: 0,
        });
    }
    /// `FUN_14109a670`: clear every dirty bit (GDraw `+0x28`); dirty slots
    /// become clean.
    fn clear_dirty(&mut self) {
        push_clear(&mut self.out, self.dirty);
        for slot in &mut self.slots {
            if slot.0 == DIRTY {
                slot.0 = FREE;
            }
        }
        self.dirty = 0;
    }

    /// `FUN_141036460`: the first clean slot, else the last dirty one after
    /// clearing the dirty bits. Claiming sets its allocated and set bits.
    fn allocate(&mut self, owner: Option<Obj>, limit: i16) -> Option<usize> {
        let slot = match self.slots.iter().position(|s| s.0 == FREE) {
            Some(i) => i,
            None => {
                let i = self.slots.iter().rposition(|s| s.0 == DIRTY);
                if i.is_some() {
                    self.clear_dirty();
                }
                match i {
                    Some(i) => i,
                    None => {
                        player::state(self.vm).borrow_mut().uncaught.push(
                            "Iggy error 0x6a: Too many masks are nested inside each other".into(),
                        );
                        return None;
                    }
                }
            }
        };
        self.slots[slot] = (limit, owner);
        self.allocated |= 1 << slot;
        self.set |= 1 << slot;
        Some(slot)
    }

    /// `FUN_14103b5b0`: the mask is drawn; later draws test its bit.
    fn finish_mask(&mut self, slot: usize) {
        self.set &= !(1 << slot);
        self.test |= 1 << slot;
    }

    /// Release a slot: its bit stays set in the stencil until cleared.
    fn release(&mut self, slot: usize) {
        self.slots[slot] = (DIRTY, None);
        self.dirty |= 1 << slot;
        self.test &= !(1 << slot);
        self.allocated &= !(1 << slot);
    }

    /// Release the slots `owner`'s clip layers claimed whose clip depth is
    /// below `depth` (all of them for `None`).
    fn release_owned(&mut self, owner: &Obj, depth: Option<i32>) {
        for i in 0..MASK_SLOTS {
            let (limit, ref slot_owner) = self.slots[i];
            if limit >= 0
                && slot_owner.as_ref() == Some(owner)
                && depth.is_none_or(|d| (limit as i32) < d)
            {
                self.release(i);
            }
        }
    }

    fn ramp(&mut self, g: &Gradient) -> usize {
        let ramp = gradient_ramp(g);
        let key = ramp.to_vec();
        if let Some(&i) = self.ramps.get(&key) {
            return i;
        }
        self.out.ramps.push(ramp);
        self.ramps.insert(key, self.out.ramps.len() - 1);
        self.out.ramps.len() - 1
    }

    /// `script` names the library bitmaps of script bitmap fills
    /// (`Graphics.beginBitmapFill`): (layer, fill number, character).
    /// `character` is the shape's character when it is one (its fills'
    /// triangles are cached).
    fn shape(
        &mut self,
        shape: &Shape,
        library: usize,
        character: Option<u16>,
        m: &Affine,
        c: &Colour,
        blend: u8,
        script: &[(usize, u16, CharRef)],
    ) {
        let scale = ((m.a * m.a + m.b * m.b)
            .sqrt()
            .max((m.c * m.c + m.d * m.d).sqrt())) as f32;
        let file = player::state(self.vm).borrow().file(library);
        for (layer_index, layer) in shape.layers.iter().enumerate() {
            for (i, fill) in layer.fills.iter().enumerate() {
                // A script bitmap fill draws its BitmapData's character.
                let resolved;
                let (fill, file) = match fill {
                    Fill::Bitmap {
                        matrix,
                        bitmap: None,
                        repeat,
                        smooth,
                    } => {
                        match script
                            .iter()
                            .find(|s| s.0 == layer_index && s.1 == i as u16 + 1)
                        {
                            Some(&(_, _, ch)) => {
                                resolved = Fill::Bitmap {
                                    matrix: *matrix,
                                    bitmap: Some(ch.id),
                                    repeat: *repeat,
                                    smooth: *smooth,
                                };
                                (&resolved, player::state(self.vm).borrow().file(ch.library))
                            }
                            None => continue,
                        }
                    }
                    other => (other, file.clone()),
                };
                let library = match fill {
                    Fill::Bitmap { .. } => script
                        .iter()
                        .find(|s| s.0 == layer_index && s.1 == i as u16 + 1)
                        .map_or(library, |s| s.2.library),
                    _ => library,
                };
                let tris: Triangles = match character {
                    Some(id) => self
                        .cache
                        .fills
                        .entry((library, id, layer_index, i, scale.to_bits()))
                        .or_insert_with(|| {
                            std::rc::Rc::new(triangulate(&fill_edges(layer, i as u16 + 1, scale)))
                        })
                        .clone(),
                    None => std::rc::Rc::new(triangulate(&fill_edges(layer, i as u16 + 1, scale))),
                };
                if tris.is_empty() {
                    continue;
                }
                let (texture, repeat, smooth, colour, texgen): (
                    Texture,
                    bool,
                    bool,
                    [f32; 4],
                    Box<dyn Fn([f32; 2]) -> ([f32; 2], [f32; 2])>,
                ) = match fill {
                    Fill::Solid(rgba) => (
                        Texture::White,
                        false,
                        true,
                        rgba.map(|v| v as f32 / 255.0),
                        Box::new(|_| ([0.0, 0.0], [mode::TEXTURE as f32, 0.0])),
                    ),
                    Fill::Bitmap {
                        matrix: fm,
                        bitmap: Some(id),
                        repeat,
                        smooth,
                    } => {
                        let Ok(Some(b)) = file.bitmap(*id as usize) else {
                            continue;
                        };
                        let inv = matrix(fm).invert();
                        let (w, h, uv) = (b.width as f64, b.height as f64, b.uv);
                        (
                            Texture::Bitmap(CharRef { library, id: *id }),
                            *repeat,
                            *smooth,
                            [1.0; 4],
                            Box::new(move |p| {
                                let (x, y) = inv.apply(p[0] as f64, p[1] as f64);
                                (
                                    [
                                        (x / w) as f32 * uv[0] + uv[2],
                                        (y / h) as f32 * uv[1] + uv[3],
                                    ],
                                    [mode::TEXTURE as f32, 0.0],
                                )
                            }),
                        )
                    }
                    Fill::Bitmap { bitmap: None, .. } => continue,
                    Fill::Linear {
                        matrix: fm,
                        gradient,
                    } => {
                        let ramp = self.ramp(gradient);
                        let inv = matrix(fm).invert();
                        (
                            Texture::Ramp(ramp),
                            false,
                            true,
                            [1.0; 4],
                            Box::new(move |p| {
                                let (x, _) = inv.apply(p[0] as f64, p[1] as f64);
                                (
                                    [(x / 32768.0 + 0.5) as f32, 0.5],
                                    [mode::LINEAR_RAMP as f32, 0.0],
                                )
                            }),
                        )
                    }
                    Fill::Radial {
                        matrix: fm,
                        gradient,
                    }
                    | Fill::Focal {
                        matrix: fm,
                        gradient,
                    } => {
                        let ramp = self.ramp(gradient);
                        let inv = matrix(fm).invert();
                        let (sampling, focal) = match fill {
                            Fill::Focal { gradient, .. } => (mode::FOCAL, gradient.focal * -0.999),
                            _ => (mode::RADIAL, 0.0),
                        };
                        (
                            Texture::Ramp(ramp),
                            false,
                            true,
                            [1.0; 4],
                            Box::new(move |p| {
                                let (x, y) = inv.apply(p[0] as f64, p[1] as f64);
                                (
                                    [(x / 16384.0) as f32, (y / 16384.0) as f32],
                                    [sampling as f32, focal],
                                )
                            }),
                        )
                    }
                };
                let mul = std::array::from_fn(|k| colour[k] * c.mul[k] as f32);
                let add = c.add.map(|v| v as f32 / 255.0);
                let vertices = tris.iter().map(|&p| {
                    let (uv, params) = texgen(p);
                    let (x, y) = m.apply(p[0] as f64, p[1] as f64);
                    Vertex {
                        position: [x as f32, y as f32],
                        uv,
                        mul,
                        add,
                        params,
                        w: 1.0,
                    }
                });
                self.push(texture, repeat, smooth, blend, vertices);
            }
        }
    }

    fn bitmap(
        &mut self,
        texture: Texture,
        w: f32,
        h: f32,
        uv: [f32; 4],
        m: &Affine,
        col: &Colour,
        smooth: bool,
        blend: u8,
    ) {
        let mul = col.mul.map(|v| v as f32);
        let add = col.add.map(|v| v as f32 / 255.0);
        let corner = |x: f32, y: f32| {
            let (px, py) = m.apply(x as f64, y as f64);
            Vertex {
                position: [px as f32, py as f32],
                uv: [x / w * uv[0] + uv[2], y / h * uv[1] + uv[3]],
                mul,
                add,
                params: [0.0; 2],
                w: 1.0,
            }
        };
        let (a, b, cc, d) = (
            corner(0.0, 0.0),
            corner(w, 0.0),
            corner(w, h),
            corner(0.0, h),
        );
        self.push(texture, false, smooth, blend, [a, b, cc, a, cc, d]);
    }

    /// `FUN_14102dcd0`: the engine's visible glyphs, tessellated as vectors
    /// (the glyph bitmap cache is not ported).
    fn text(&mut self, o: &Obj, m: &Affine, c: &Colour, blend: u8) {
        let glyphs = super::text::text_object(o)
            .map(|t| t.glyphs())
            .unwrap_or_default();
        // `FUN_14102e950`: text filters are emulated by drawing the glyphs
        // again, before the text, around the drop shadow's offset
        // ((cos, sin)(angle) × distance in stage pixels).
        for Shadow {
            colour,
            blur,
            angle,
            distance,
            strength,
        } in text_shadows(o).unwrap_or_default()
        {
            let base = (
                (angle.cos() * distance) as f64,
                (angle.sin() * distance) as f64,
            );
            for (offset, alpha) in shadow_copies(blur, strength, colour[3]) {
                let rgba = [
                    colour[0] as f32 / 255.0,
                    colour[1] as f32 / 255.0,
                    colour[2] as f32 / 255.0,
                    alpha as f32 / 255.0,
                ];
                self.glyphs(
                    &glyphs,
                    m,
                    c,
                    blend,
                    (base.0 + offset.0 as f64, base.1 + offset.1 as f64),
                    Some(rgba),
                );
            }
        }
        self.glyphs(&glyphs, m, c, blend, (0.0, 0.0), None);
    }

    /// `FUN_14102dcd0`: the glyphs in their colours, or all in `colour`
    /// (a filter pass), moved by `offset` stage pixels.
    fn glyphs(
        &mut self,
        glyphs: &[super::text_engine::PlacedGlyph],
        m: &Affine,
        c: &Colour,
        blend: u8,
        offset: (f64, f64),
        colour: Option<[f32; 4]>,
    ) {
        for glyph in glyphs {
            let colour = colour.unwrap_or([
                ((glyph.colour >> 16) & 0xff) as f32 / 255.0,
                ((glyph.colour >> 8) & 0xff) as f32 / 255.0,
                (glyph.colour & 0xff) as f32 / 255.0,
                1.0,
            ]);
            let mut gm = Affine {
                a: glyph.size as f64,
                b: 0.0,
                c: 0.0,
                d: glyph.size as f64,
                tx: glyph.x as f64,
                ty: glyph.y as f64,
            }
            .then(m);
            gm.tx += offset.0;
            gm.ty += offset.1;
            let scale = ((gm.a * gm.a + gm.b * gm.b).sqrt()) as f32;
            if self.cached_glyph(glyph, &gm, colour, c, blend) {
                continue;
            }
            for (li, layer) in glyph.font.glyphs[glyph.glyph].layers.iter().enumerate() {
                // Glyph paths reference fill 1 and carry no fill list.
                let key = (
                    std::rc::Rc::as_ptr(&glyph.font) as usize,
                    glyph.glyph,
                    li,
                    scale.to_bits(),
                );
                let tris = self
                    .cache
                    .glyphs
                    .entry(key)
                    .or_insert_with(|| {
                        (
                            glyph.font.clone(),
                            std::rc::Rc::new(triangulate(&fill_edges(layer, 1, scale))),
                        )
                    })
                    .1
                    .clone();
                let mul = std::array::from_fn(|k| colour[k] * c.mul[k] as f32);
                let add = c.add.map(|v| v as f32 / 255.0);
                let vertices = tris.iter().map(|&p| {
                    let (x, y) = gm.apply(p[0] as f64, p[1] as f64);
                    Vertex {
                        position: [x as f32, y as f32],
                        uv: [0.0; 2],
                        mul,
                        add,
                        params: [0.0; 2],
                        w: 1.0,
                    }
                });
                self.push(Texture::White, false, true, blend, vertices);
            }
        }
    }

    /// `FUN_141097d50`'s bitmap path: a glyph within the cache limits as a
    /// textured quad from the cache page. False draws it as vectors (no
    /// cache, too large, empty or a full page). Inside 3D the current 2D
    /// matrix is the local chain (`FUN_14103b040` projects local units), so
    /// the pixel scale is local and the quad is projected like any vertex.
    fn cached_glyph(
        &mut self,
        glyph: &super::text_engine::PlacedGlyph,
        gm: &Affine,
        colour: [f32; 4],
        c: &Colour,
        blend: u8,
    ) -> bool {
        let Some(cache) = self.cache.glyph_cache.as_mut() else {
            return false;
        };
        let Some(layer) = glyph.font.glyphs[glyph.glyph].layers.first() else {
            return false;
        };
        let points = &layer.points;
        let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in points {
            minx = minx.min(p.x);
            miny = miny.min(p.y);
            maxx = maxx.max(p.x);
            maxy = maxy.max(p.y);
        }
        // Pixel scales: the em size through the text's world matrix
        // (`player+0x1f4c` / `+0x1f50` times the size).
        let scale = (
            (gm.a * gm.a + gm.b * gm.b).sqrt() as f32,
            (gm.c * gm.c + gm.d * gm.d).sqrt() as f32,
        );
        if points.is_empty() || !cache.allowed((maxx - minx, maxy - miny), scale) {
            return false;
        }
        let key = (std::rc::Rc::as_ptr(&glyph.font) as usize, glyph.glyph);
        let Some(entry) = cache.glyph(key, points, scale) else {
            return false;
        };
        if !self
            .cache
            .cached_fonts
            .iter()
            .any(|f| std::rc::Rc::ptr_eq(f, &glyph.font))
        {
            self.cache.cached_fonts.push(glyph.font.clone());
        }
        // The glyph matrix maps em units: the quad's corners are in em.
        let [q0, q1, q2, q3] = entry.quad;
        let [u0, v0, u1, v1] = entry.uv;
        let mul = std::array::from_fn(|k| colour[k] * c.mul[k] as f32);
        let add = c.add.map(|v| v as f32 / 255.0);
        let corner = |x: f32, y: f32, u: f32, v: f32| {
            let (px, py) = gm.apply(x as f64, y as f64);
            Vertex {
                position: [px as f32, py as f32],
                uv: [u, v],
                mul,
                add,
                params: [mode::GLYPH as f32, 0.0],
                w: 1.0,
            }
        };
        let (a, b, cc, d) = (
            corner(q0, q1, u0, v0),
            corner(q2, q1, u1, v0),
            corner(q2, q3, u1, v1),
            corner(q0, q3, u0, v1),
        );
        self.push(Texture::Glyphs(0), false, true, blend, [a, b, cc, a, cc, d]);
        true
    }

    /// `FUN_141037930` for a child: its matrix and colour from the parent's.
    fn node(&mut self, o: &Obj, parent_m: &Affine, parent_c: &Colour) {
        let Some(d) = display_ref(o) else { return };
        let own = d.matrix;
        let c = d.colour.then(parent_c);
        drop(d);
        // The first object with a Matrix3D starts the 3D world from its
        // parent's 2D world and ignores its own 2D matrix; deeper objects
        // concatenate their Matrix3D or their 2D matrix. Inside 3D the 2D
        // matrices are identity.
        let outer = self.world;
        let (m, world) = match (three_d::matrix(o), outer) {
            (Some(m3), None) => (
                Affine::default(),
                Some(three_d::multiply(&three_d::from_affine(parent_m), &m3)),
            ),
            (Some(m3), Some(w)) => (Affine::default(), Some(three_d::multiply(&w, &m3))),
            (None, Some(w)) => (
                Affine::default(),
                Some(three_d::multiply(&w, &three_d::from_affine(&own))),
            ),
            (None, None) => (own.then(parent_m), None),
        };
        self.world = world;
        self.draw(o, &m, &c);
        self.world = outer;
    }

    /// Draw `o` at `m` with colour `c`, then its children. An object with
    /// filters the render-target path draws (any but text whose filters are
    /// all emulated drop shadows) goes through a layer; its colour transform
    /// applies when the layer is drawn back.
    fn draw(&mut self, o: &Obj, m: &Affine, c: &Colour) {
        if c.mul[3] <= 0.0 && c.add[3] <= 0.0 {
            return;
        }
        let filters = self.layer_filters(o);
        if !filters.is_empty() {
            let blend = display_ref(o).map_or(1, |d| d.blend);
            let first = self.out.batches.len();
            let first_vertex = self.out.vertices.len();
            let stencil_test = self.test;
            self.batch_floor = first;
            self.draw_content(o, m, &Colour::default());
            self.batch_floor = self.out.batches.len();
            let vertices = &self.out.vertices[first_vertex..];
            if vertices.is_empty() {
                return;
            }
            let mut bounds = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
            for v in vertices {
                bounds = [
                    bounds[0].min(v.position[0]),
                    bounds[1].min(v.position[1]),
                    bounds[2].max(v.position[0]),
                    bounds[3].max(v.position[1]),
                ];
            }
            self.out.layers.push(Layer {
                first: first as u32,
                end: self.out.batches.len() as u32,
                bounds,
                filters,
                mul: c.mul.map(|v| v as f32),
                add: c.add.map(|v| v as f32 / 255.0),
                blend,
                stencil_test,
            });
            // Layers record in the order they begin.
            let Some(layer) = self.out.layers.pop() else {
                return;
            };
            let at = self
                .out
                .layers
                .iter()
                .position(|l| {
                    l.first > layer.first || (l.first == layer.first && l.end < layer.end)
                })
                .unwrap_or(self.out.layers.len());
            self.out.layers.insert(at, layer);
            return;
        }
        self.draw_content(o, m, c);
    }

    /// The filters a layer draws for `o`: its script filters' records, else
    /// its timeline filters; none for text whose filters are all drop
    /// shadows without inner/knockout (`FUN_14102e950` emulates those).
    fn layer_filters(&self, o: &Obj) -> Vec<super::filter_passes::FilterRecord> {
        use super::filter_passes::FilterRecord;
        use crate::assets::iggy::timeline::Filter;
        if text_shadows(o).is_some() {
            return Vec::new();
        }
        let Some(d) = display_ref(o) else {
            return Vec::new();
        };
        if !d.filters.is_empty() {
            return d
                .filter_records
                .iter()
                .filter(|r| matches!(r, FilterRecord::Blur { .. } | FilterRecord::ColourMatrix(_)))
                .cloned()
                .collect();
        }
        d.timeline_filters
            .iter()
            .filter_map(|f| match f {
                Filter::Blur { blur, passes } => Some(FilterRecord::Blur {
                    blur: *blur,
                    passes: *passes,
                }),
                _ => None,
            })
            .collect()
    }

    /// The object's own drawing and its children.
    fn draw_content(&mut self, o: &Obj, m: &Affine, c: &Colour) {
        let Some(d) = display_ref(o) else { return };
        let (kind, character, graphics, blend, game_texture, game_size, binding) = (
            d.kind,
            d.character,
            d.graphics.clone(),
            d.blend,
            d.game_texture.clone(),
            d.game_texture_size,
            d.game_texture_binding.clone(),
        );
        drop(d);
        let (m, c) = (*m, *c);
        if let Some(g) = graphics {
            if let Some(state) = super::graphics::state(&g) {
                let shape = state.shape();
                let script = state.bitmap_chars.clone();
                drop(state);
                self.shape(&shape, 0, None, &m, &c, blend, &script);
            }
        }
        match (kind, character) {
            (DisplayKind::Shape, Some(ch)) => {
                let vm = self.vm;
                let shape = self
                    .cache
                    .shapes
                    .entry((ch.library, ch.id))
                    .or_insert_with(|| {
                        player::state(vm)
                            .borrow()
                            .file(ch.library)
                            .shape(ch.id as usize)
                            .ok()
                            .flatten()
                            .map(std::rc::Rc::new)
                    })
                    .clone();
                if let Some(shape) = shape {
                    self.shape(&shape, ch.library, Some(ch.id), &m, &c, blend, &[]);
                }
            }
            (DisplayKind::Bitmap, _) => {
                // A placed bitmap draws its character record (DO +0xa8);
                // script bitmaps draw their BitmapData's character.
                let data = o
                    .host::<super::Native>()
                    .and_then(|n| n.target_value.clone());
                let smooth = o.host::<super::Native>().is_some_and(|n| n.flag);
                let from_data = data
                    .as_ref()
                    .and_then(|v| v.as_object()?.host::<super::Native>()?.bitmap_data.clone())
                    .and_then(|s| s.character);
                if let (Some(name), Some([width, height])) = (game_texture, game_size) {
                    if let Some(binding) = binding {
                        self.out.named_images.entry(name.clone()).or_insert(binding);
                    }
                    // The external texture has its own extent and full UVs;
                    // the embedded placeholder's rectangle/UVs do not apply.
                    self.bitmap(
                        Texture::Game(name),
                        width as f32,
                        height as f32,
                        [1.0, 1.0, 0.0, 0.0],
                        &m,
                        &c,
                        smooth,
                        blend,
                    );
                } else if let Some(ch) = character.or(from_data) {
                    let file = player::state(self.vm).borrow().file(ch.library);
                    if let Ok(Some(b)) = file.bitmap(ch.id as usize) {
                        self.bitmap(
                            Texture::Bitmap(ch),
                            b.width as f32,
                            b.height as f32,
                            b.uv,
                            &m,
                            &c,
                            smooth,
                            blend,
                        );
                    }
                }
            }
            (DisplayKind::Text, _) => self.text(o, &m, &c, blend),
            _ => {}
        }
        self.children(o, &m, &c);
    }

    /// `FUN_141037100`: the children in display order with their clip
    /// layers and script masks.
    fn children(&mut self, o: &Obj, m: &Affine, c: &Colour) {
        let mut depth = -1;
        for child in children(o) {
            let Some(d) = display_ref(&child) else {
                continue;
            };
            let (visible, clip_depth, child_depth, mask) =
                (d.visible, d.clip_depth, d.depth, d.mask.clone());
            let has_content = !d.children.is_empty()
                || d.graphics.is_some()
                || matches!(d.kind, DisplayKind::Shape | DisplayKind::Bitmap);
            drop(d);
            // The depth index (DO+0xc4): the last placed depth.
            if let Some(cd) = child_depth.filter(|&cd| cd >= 0) {
                depth = cd;
            }
            // Clip layers of this parent end below the current depth.
            self.release_owned(o, Some(depth));
            let clip_layer = clip_depth > 0;
            // Drawn when visible or a clip layer, unless it is another
            // object's script mask.
            if !(visible || self.debug_ignore_visibility || clip_layer)
                || self.script_masks.contains(&child)
            {
                continue;
            }
            // A clip layer is drawn into a new slot, which then masks the
            // siblings up to its clip depth.
            let clip_slot = if clip_layer && depth < clip_depth as i32 && has_content {
                self.allocate(Some(o.clone()), clip_depth as i16)
            } else {
                None
            };
            // A script mask is drawn at its own world (its matrices up to the
            // Stage) into a slot that lasts for this child only. Inside a 3D
            // subtree (`P+0x22a5`) `FUN_141037930` ignores that chain: the
            // mask's own matrix goes onto the current 3D world (`P+0x2488`),
            // the world of this parent.
            let mask_slot = match mask {
                Some(mask) => {
                    let slot = self.allocate(None, 0x7fff);
                    if let Some(slot) = slot {
                        if self.world.is_some() {
                            self.node(&mask, &Affine::default(), &Colour::default());
                        } else {
                            self.draw(&mask, &concatenated(&mask), &Colour::default());
                        }
                        self.finish_mask(slot);
                    }
                    slot
                }
                None => None,
            };
            self.node(&child, m, c);
            if let Some(slot) = clip_slot {
                self.finish_mask(slot);
            }
            if let Some(slot) = mask_slot {
                self.release(slot);
            }
        }
        self.release_owned(o, None);
    }
}

/// The copies `FUN_14102e950` draws for a drop shadow: (offset from the
/// shadow position, alpha byte). Both blurs at most 2 (`DAT_141ab3b20`): one
/// copy in the filter's alpha. Otherwise three rings around the shadow
/// position, b = max(blurX, blurY): counts (1.5b, b, 0.5b) capped at 30, 20
/// and 10; radii r = 0.5b + strength, r - r/3, r - 2r/3; copy j of a ring
/// of n at angle j·2π/n, offset (sin, cos) × radius; each copy's alpha
/// A / (n · k · {3.5, 2.5, 1.3}) with k = min(1/strength, 1), truncated to a
/// byte.
/// A drop shadow the text emulation draws.
struct Shadow {
    colour: [u8; 4],
    blur: [f32; 2],
    angle: f32,
    distance: f32,
    strength: f32,
}

/// `FUN_141037930`'s text test: a text object whose filter records (script
/// `filters` replace the timeline's) are all drop shadows without inner,
/// knockout or hideObject is drawn by `FUN_14102e950`'s emulation; `None`
/// otherwise (no filters also gives an empty emulation).
fn text_shadows(o: &Obj) -> Option<Vec<Shadow>> {
    use super::filter_passes::FilterRecord;
    use crate::assets::iggy::timeline::Filter;
    let d = display_ref(o)?;
    if d.kind != DisplayKind::Text {
        return None;
    }
    if !d.filters.is_empty() {
        return d
            .filter_records
            .iter()
            .map(|r| match *r {
                FilterRecord::DropShadow {
                    colour,
                    blur,
                    angle,
                    distance,
                    strength,
                    inner: false,
                    knockout: false,
                    hide_object: false,
                    ..
                } => Some(Shadow {
                    colour,
                    blur,
                    angle,
                    distance,
                    strength,
                }),
                _ => None,
            })
            .collect();
    }
    d.timeline_filters
        .iter()
        .map(|f| match *f {
            Filter::DropShadow {
                colour,
                blur,
                angle,
                distance,
                strength,
                inner: false,
                knockout: false,
                ..
            } => Some(Shadow {
                colour,
                blur,
                angle,
                distance,
                strength,
            }),
            _ => None,
        })
        .collect()
}

pub fn shadow_copies(blur: [f32; 2], strength: f32, alpha: u8) -> Vec<((f32, f32), u8)> {
    if blur[0] <= 2.0 && blur[1] <= 2.0 {
        return vec![((0.0, 0.0), alpha)];
    }
    let b = blur[0].max(blur[1]);
    let counts = [
        ((b * 1.5) as i64 as u8).min(30),
        (b as i64 as u8).min(20),
        ((b * 0.5) as i64 as u8).min(10),
    ];
    let k = (1.0 / strength).clamp(0.0, 1.0);
    let r = b * 0.5 + strength;
    let radii = [r, r - r * (1.0 / 3.0), r - r * 2.0 * (1.0 / 3.0)];
    let divisors = [3.5f32, 2.5, 1.3];
    let mut out = Vec::new();
    for ((&n, &radius), &divisor) in counts.iter().zip(&radii).zip(&divisors) {
        if n == 0 {
            continue;
        }
        let a = (alpha as f32 / (n as f32 * k * divisor)) as i64 as u8;
        let step = std::f32::consts::TAU / n as f32;
        for j in 0..n {
            let angle = j as f32 * step;
            out.push(((angle.sin() * radius, angle.cos() * radius), a));
        }
    }
    out
}

/// A full-target stencil clear of `bits` (GDraw `+0x28` / the render start's
/// `ClearDepthStencilView`): a quad over the stage, drawn with no colour.
fn push_clear(out: &mut DrawList, bits: u8) {
    if bits == 0 {
        return;
    }
    let (w, h) = out.stage;
    let first = out.vertices.len() as u32;
    let corner = |x: f32, y: f32| Vertex {
        position: [x, y],
        uv: [0.0; 2],
        mul: [1.0; 4],
        add: [0.0; 4],
        params: [0.0; 2],
        w: 1.0,
    };
    // Generous: the stage may be letterboxed inside the target.
    let (x0, y0, x1, y1) = (-w, -h, 2.0 * w, 2.0 * h);
    out.vertices.extend([
        corner(x0, y0),
        corner(x1, y0),
        corner(x1, y1),
        corner(x0, y0),
        corner(x1, y1),
        corner(x0, y1),
    ]);
    out.batches.push(Batch {
        texture: Texture::White,
        repeat: false,
        smooth: true,
        blend: 1,
        first,
        count: 6,
        stencil_test: 0,
        stencil_set: 0,
        stencil_clear: bits,
    });
}

/// Every object some display object uses as its script mask (`DO+0x70`).
fn script_masks(o: &Obj, out: &mut Vec<Obj>) {
    for child in children(o) {
        if let Some(mask) = display_ref(&child).and_then(|d| d.mask.clone()) {
            out.push(mask);
        }
        script_masks(&child, out);
    }
}

/// Build the draw list for the stage.
pub fn draw_list(vm: &Vm) -> DrawList {
    build(vm, &mut Cache::default(), false)
}

/// The draw list reusing `cache` (one cache per player, kept across frames).
pub fn draw_list_cached(vm: &Vm, cache: &mut Cache) -> DrawList {
    build(vm, cache, false)
}

/// Diagnostic draw list that ignores `visible` (inspection of hidden screens).
pub fn debug_draw_all(vm: &Vm) -> DrawList {
    build(vm, &mut Cache::default(), true)
}

pub fn debug_draw_all_cached(vm: &Vm, cache: &mut Cache) -> DrawList {
    build(vm, cache, true)
}

fn build(vm: &Vm, cache: &mut Cache, debug_ignore_visibility: bool) -> DrawList {
    cache.trim();
    if let Some(glyphs) = cache.glyph_cache.as_mut() {
        glyphs.begin_frame();
    }
    let (stage, size, projection) = {
        let shared = player::state(vm);
        let p = shared.borrow();
        (p.stage.clone(), p.stage_size, p.stage_projection)
    };
    // `FUN_14103a4f0`: the Stage projection, rebuilt every draw.
    let projection = three_d::Projection::stage(size, projection.0, projection.1);
    let mut masks = Vec::new();
    if let Some(stage) = &stage {
        script_masks(stage, &mut masks);
    }
    let mut b = Builder {
        vm,
        cache,
        batch_floor: 0,
        slots: std::array::from_fn(|_| (FREE, None)),
        allocated: 0,
        test: 0,
        set: 0,
        dirty: 0,
        script_masks: masks,
        debug_ignore_visibility,
        out: DrawList {
            stage: (size.0 as f32, size.1 as f32),
            ..DrawList::default()
        },
        ramps: HashMap::new(),
        world: None,
        projection,
    };
    if let Some(stage) = stage {
        b.node(&stage, &Affine::default(), &Colour::default());
    }
    if b.out
        .batches
        .iter()
        .any(|batch| batch.texture == Texture::Glyphs(0))
    {
        if let Some(cache) = b.cache.glyph_cache.as_ref() {
            b.out.glyph_pages.push(cache.page().clone());
        }
    }
    b.out
}

/// Library indices of a movie drawn above the first one are shifted by
/// this much, so both movies' bitmaps share one image map.
pub const LAYER_LIBRARY_OFFSET: usize = 1000;

/// Append `top` (a movie on a higher layer, e.g. `global.iggy` at layer 3
/// over the pause movie at 2) to `base`.
pub fn stack(base: &mut DrawList, mut top: DrawList) {
    // Each player's render starts with a cleared stencil (GDraw's render
    // begin, `FUN_1402e5b80`).
    if base.batches.iter().any(|b| b.stencil_set != 0) {
        push_clear(base, 0xff);
    }
    let batch_offset = base.batches.len() as u32;
    for l in &mut top.layers {
        l.first += batch_offset;
        l.end += batch_offset;
    }
    base.layers.append(&mut top.layers);
    let first = base.vertices.len() as u32;
    let ramps = base.ramps.len();
    let pages = base.glyph_pages.len();
    for b in &mut top.batches {
        b.first += first;
        match &mut b.texture {
            Texture::Bitmap(c) => c.library += LAYER_LIBRARY_OFFSET,
            Texture::Ramp(i) => *i += ramps,
            Texture::Glyphs(i) => *i += pages,
            Texture::White | Texture::Game(_) => {}
        }
    }
    base.vertices.append(&mut top.vertices);
    base.batches.append(&mut top.batches);
    base.ramps.append(&mut top.ramps);
    base.glyph_pages.append(&mut top.glyph_pages);
    base.named_images.extend(top.named_images);
}
