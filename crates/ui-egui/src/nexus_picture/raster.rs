//! egui's triangles as pixels, without a graphics card: what its shaders do, in the same colour
//! space (sRGB values with premultiplied alpha, blended as they are).

use std::collections::HashMap;

use egui::epaint::{ClippedPrimitive, ColorImage, ImageData, Mesh, Primitive, Vertex};
use egui::{Color32, Pos2, TextureFilter, TextureId, TexturesDelta};

struct Texture {
    image: ColorImage,
    smooth: bool,
}

/// The textures a frame draws with: the letters and the pictures.
#[derive(Default)]
pub(super) struct Textures(HashMap<TextureId, Texture>);

impl Textures {
    /// From the changes of a context's first frame, which hold every texture whole.
    pub(super) fn of(delta: &TexturesDelta) -> Textures {
        let mut all = Textures::default();
        for (id, change) in delta.set.iter().flat_map(|(id, changes)| changes.iter().map(move |c| (id, c))) {
            let ImageData::Color(image) = &change.image;
            let smooth = change.options.magnification == TextureFilter::Linear;
            match (change.pos, all.0.get_mut(id)) {
                (None, _) => {
                    all.0.insert(*id, Texture { image: ColorImage::clone(image), smooth });
                }
                (Some([x, y]), Some(whole)) => patch(&mut whole.image, image, x, y),
                (Some(_), None) => {}
            }
        }
        all
    }
}

fn patch(whole: &mut ColorImage, part: &ColorImage, x: usize, y: usize) {
    let (width, part_width) = (whole.size[0], part.size[0]);
    if part_width == 0 {
        return;
    }
    for (row, from) in part.pixels.chunks_exact(part_width).enumerate() {
        let start = (y + row) * width + x;
        if let Some(to) = whole.pixels.get_mut(start..start + part_width) {
            to.copy_from_slice(from);
        }
    }
}

impl Texture {
    fn texel(&self, x: i64, y: i64) -> [f32; 4] {
        let [w, h] = self.image.size;
        let at = |v: i64, n: usize| usize::try_from(v.max(0)).unwrap_or(0).min(n.saturating_sub(1));
        parts(self.image.pixels.get(at(y, h) * w + at(x, w)).copied().unwrap_or_default())
    }

    fn sample(&self, uv: Pos2) -> [f32; 4] {
        let (x, y) = (uv.x * self.image.size[0] as f32, uv.y * self.image.size[1] as f32);
        if !self.smooth {
            return self.texel(x.floor() as i64, y.floor() as i64);
        }
        let (x, y) = (x - 0.5, y - 0.5);
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (x0, y0) = (x0 as i64, y0 as i64);
        let (a, b) = (self.texel(x0, y0), self.texel(x0 + 1, y0));
        let (c, d) = (self.texel(x0, y0 + 1), self.texel(x0 + 1, y0 + 1));
        std::array::from_fn(|i| {
            let part = |of: &[f32; 4]| of.get(i).copied().unwrap_or(0.0);
            (part(&a) * (1.0 - fx) + part(&b) * fx) * (1.0 - fy) + (part(&c) * (1.0 - fx) + part(&d) * fx) * fy
        })
    }
}

fn parts(c: Color32) -> [f32; 4] {
    c.to_array().map(f32::from)
}

/// Draws `primitives` (in points, `ppp` pixels each) on white.
pub(super) fn draw(primitives: &[ClippedPrimitive], textures: &Textures, ppp: f32, [w, h]: [u32; 2]) -> image::RgbaImage {
    let mut out = image::RgbaImage::from_pixel(w, h, image::Rgba([255; 4]));
    for p in primitives {
        let Primitive::Mesh(mesh) = &p.primitive else { continue };
        let Some(texture) = textures.0.get(&mesh.texture_id) else { continue };
        let edge = |v: f32, n: u32| (v * ppp).round().clamp(0.0, n as f32) as u32;
        let clip = [edge(p.clip_rect.min.x, w), edge(p.clip_rect.min.y, h), edge(p.clip_rect.max.x, w), edge(p.clip_rect.max.y, h)];
        for corners in triangles(mesh) {
            triangle(&mut out, corners, texture, ppp, clip);
        }
    }
    out
}

fn triangles(mesh: &Mesh) -> impl Iterator<Item = [&Vertex; 3]> {
    mesh.indices.as_chunks::<3>().0.iter().filter_map(|i| {
        let at = |k: usize| i.get(k).and_then(|i| mesh.vertices.get(*i as usize));
        Some([at(0)?, at(1)?, at(2)?])
    })
}

/// Twice the area of the triangle a, b, p; its sign says which side of a→b `p` is on.
fn side(a: Pos2, b: Pos2, p: Pos2) -> f32 {
    (b.x - a.x) * (p.y - a.y) - (b.y - a.y) * (p.x - a.x)
}

/// Whether a pixel exactly on the edge a→b belongs to this triangle, and not to the one that
/// shares the edge (which has it the other way round): no pixel is drawn twice or left out.
fn owns(a: Pos2, b: Pos2) -> bool {
    (a.y == b.y && b.x > a.x) || b.y < a.y
}

fn triangle(out: &mut image::RgbaImage, [a, b, c]: [&Vertex; 3], texture: &Texture, ppp: f32, [x0, y0, x1, y1]: [u32; 4]) {
    let px = |v: &Vertex| Pos2::new(v.pos.x * ppp, v.pos.y * ppp);
    let area = side(px(a), px(b), px(c));
    if !area.is_finite() || area == 0.0 {
        return;
    }
    // One way round, whichever way it came.
    let (b, c, area) = if area < 0.0 { (c, b, -area) } else { (b, c, area) };
    let (pa, pb, pc) = (px(a), px(b), px(c));
    let low = |v: f32, limit: u32| (v.floor().max(limit as f32)) as u32;
    let high = |v: f32, limit: u32| (v.ceil().clamp(0.0, limit as f32)) as u32;
    let (left, right) = (low(pa.x.min(pb.x).min(pc.x), x0), high(pa.x.max(pb.x).max(pc.x), x1));
    let (top, bottom) = (low(pa.y.min(pb.y).min(pc.y), y0), high(pa.y.max(pb.y).max(pc.y), y1));
    let inside = |w: f32, from: Pos2, to: Pos2| w > 0.0 || (w == 0.0 && owns(from, to));
    let colors = [parts(a.color), parts(b.color), parts(c.color)];
    // Most triangles are one colour, and those of plain fills one spot of the texture too.
    let flat = a.color == b.color && b.color == c.color;
    let plain = (flat && a.uv == b.uv && b.uv == c.uv).then(|| texture.sample(a.uv));
    for y in top..bottom {
        for x in left..right {
            let p = Pos2::new(x as f32 + 0.5, y as f32 + 0.5);
            let (wa, wb, wc) = (side(pb, pc, p), side(pc, pa, p), side(pa, pb, p));
            if !(inside(wa, pb, pc) && inside(wb, pc, pa) && inside(wc, pa, pb)) {
                continue;
            }
            let (wa, wb, wc) = (wa / area, wb / area, wc / area);
            let mix = |f: [f32; 3]| f[0] * wa + f[1] * wb + f[2] * wc;
            let texel = plain.unwrap_or_else(|| texture.sample(Pos2::new(mix([a.uv.x, b.uv.x, c.uv.x]), mix([a.uv.y, b.uv.y, c.uv.y]))));
            let color: [f32; 4] = if flat { colors[0] } else { std::array::from_fn(|i| mix(colors.map(|k| k.get(i).copied().unwrap_or(0.0)))) };
            blend(out, x, y, std::array::from_fn(|i| color.get(i).copied().unwrap_or(0.0) * texel.get(i).copied().unwrap_or(0.0) / 255.0));
        }
    }
}

/// Puts a colour with premultiplied alpha over the (opaque) pixel at `x`, `y`.
fn blend(out: &mut image::RgbaImage, x: u32, y: u32, color: [f32; 4]) {
    if color[3] <= 0.0 && color[0] <= 0.0 && color[1] <= 0.0 && color[2] <= 0.0 {
        return;
    }
    let Some(pixel) = out.get_pixel_mut_checked(x, y) else { return };
    let under = 1.0 - color[3] / 255.0;
    for (to, over) in pixel.0.iter_mut().zip(color).take(3) {
        *to = (over + f32::from(*to) * under).round().clamp(0.0, 255.0) as u8;
    }
}
