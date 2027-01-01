//! NexusOffice: a small TrueType font made of the glyphs a document uses, to embed in a PDF.
//!
//! It is built from outlines rather than cut out of the font's file, so a variable font (at one
//! weight), a font with PostScript outlines and a slanted or composed letter are all embedded the
//! same way. Hinting is left out: PDF readers draw embedded outlines unhinted.

use skrifa::outline::OutlinePen;

/// Most points one glyph keeps; a damaged font can describe more.
const MAX_POINTS: usize = 20_000;

/// A point of a closed contour: where, and whether the curve goes through it.
pub(crate) type Node = (f32, f32, bool);

/// The closed contours of a glyph, in font units, with lines and quadratic curves only.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Outline {
    pub(crate) contours: Vec<Vec<Node>>,
    at: (f32, f32),
    points: usize,
}

impl Outline {
    pub(crate) fn of(contours: Vec<Vec<Node>>) -> Self {
        Self { points: contours.iter().map(Vec::len).sum(), contours, at: (0.0, 0.0) }
    }

    fn push(&mut self, x: f32, y: f32, on: bool) {
        if self.points < MAX_POINTS
            && let Some(contour) = self.contours.last_mut()
        {
            self.points += 1;
            contour.push((x, y, on));
        }
    }

    pub(crate) fn full(&self) -> bool {
        self.points >= MAX_POINTS
    }

    /// Left, bottom, right and top of the points; `None` without any.
    pub(crate) fn bounds(&self) -> Option<[f32; 4]> {
        self.contours
            .iter()
            .flatten()
            .fold(None, |b: Option<[f32; 4]>, &(x, y, _)| Some(b.map_or([x, y, x, y], |[l, d, r, u]| [l.min(x), d.min(y), r.max(x), u.max(y)])))
    }

    /// Every point scaled, then moved.
    pub(crate) fn placed(mut self, scale: f32, dx: f32, dy: f32) -> Self {
        for (x, y, _) in self.contours.iter_mut().flatten() {
            (*x, *y) = (*x * scale + dx, *y * scale + dy);
        }
        self
    }

    /// Slanted to the right by `shear` of the height.
    pub(crate) fn slanted(mut self, shear: f32) -> Self {
        for (x, y, _) in self.contours.iter_mut().flatten() {
            *x += *y * shear;
        }
        self
    }

    pub(crate) fn with(mut self, other: Self) -> Self {
        self.points += other.points;
        self.contours.extend(other.contours);
        self
    }
}

impl OutlinePen for Outline {
    fn move_to(&mut self, x: f32, y: f32) {
        self.contours.push(Vec::new());
        self.push(x, y, true);
        self.at = (x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.push(x, y, true);
        self.at = (x, y);
    }
    fn quad_to(&mut self, cx: f32, cy: f32, x: f32, y: f32) {
        self.push(cx, cy, false);
        self.push(x, y, true);
        self.at = (x, y);
    }
    /// A cubic curve as four quadratic ones, each leaving and arriving in the cubic's direction.
    fn curve_to(&mut self, ax: f32, ay: f32, bx: f32, by: f32, x: f32, y: f32) {
        let (sx, sy) = self.at;
        let point = |t: f32| {
            let u = 1.0 - t;
            let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
            (a * sx + b * ax + c * bx + d * x, a * sy + b * ay + c * by + d * y)
        };
        let slope = |t: f32| {
            let u = 1.0 - t;
            let (a, b, c) = (3.0 * u * u, 6.0 * u * t, 3.0 * t * t);
            (a * (ax - sx) + b * (bx - ax) + c * (x - bx), a * (ay - sy) + b * (by - ay) + c * (y - by))
        };
        for i in 0..4_u8 {
            let (t0, t1) = (f32::from(i) / 4.0, f32::from(i + 1) / 4.0);
            let ((x0, y0), (x1, y1), (dx0, dy0), (dx1, dy1)) = (point(t0), point(t1), slope(t0), slope(t1));
            // The control point that fits a quarter of a cubic best is the mean of its two tangents'.
            let h = (t1 - t0) / 2.0;
            self.push((x0 + dx0 * h + x1 - dx1 * h) / 2.0, (y0 + dy0 * h + y1 - dy1 * h) / 2.0, false);
            self.push(x1, y1, true);
        }
        self.at = (x, y);
    }
    fn close(&mut self) {
        // A closing point on the starting one is implied.
        if let Some(contour) = self.contours.last_mut()
            && contour.len() > 1
            && contour.first() == contour.last()
        {
            contour.pop();
        }
    }
}

/// One glyph of the font to build: its advance in font units and its outline.
pub(crate) struct Glyph {
    pub(crate) advance: u16,
    pub(crate) outline: Outline,
}

fn short(v: f32) -> i16 {
    // A float-to-integer cast saturates, and NaN is 0.
    v.round() as i16
}

/// The `glyf` entry of `outline` with its box; empty for a glyph that draws nothing.
fn glyph_entry(outline: &Outline) -> (Vec<u8>, [i16; 4]) {
    let contours: Vec<Vec<(i16, i16, bool)>> = outline
        .contours
        .iter()
        .filter(|contour| contour.len() > 1)
        .map(|contour| contour.iter().map(|&(x, y, on)| (short(x), short(y), on)).collect())
        .collect();
    let (Some(&(x, y, _)), Ok(count)) = (contours.iter().flatten().next(), i16::try_from(contours.len())) else { return (Vec::new(), [0; 4]) };
    let bounds = contours.iter().flatten().fold([x, y, x, y], |[l, d, r, u], &(x, y, _)| [l.min(x), d.min(y), r.max(x), u.max(y)]);
    let mut out = count.to_be_bytes().to_vec();
    out.extend(bounds.iter().flat_map(|v| v.to_be_bytes()));
    let mut end = 0_usize;
    for contour in &contours {
        end += contour.len();
        out.extend(u16::try_from(end.saturating_sub(1)).unwrap_or(u16::MAX).to_be_bytes());
    }
    // No instructions.
    out.extend([0, 0]);
    let (mut flags, mut xs, mut ys) = (Vec::with_capacity(end), Vec::new(), Vec::new());
    let (mut px, mut py) = (0_i16, 0_i16);
    for &(x, y, on) in contours.iter().flatten() {
        let mut flag = u8::from(on);
        flag |= delta(x.wrapping_sub(px), 0x02, 0x10, &mut xs);
        flag |= delta(y.wrapping_sub(py), 0x04, 0x20, &mut ys);
        flags.push(flag);
        (px, py) = (x, y);
    }
    out.extend(flags);
    out.extend(xs);
    out.extend(ys);
    while !out.len().is_multiple_of(4) {
        out.push(0);
    }
    (out, bounds)
}

/// Appends a coordinate's step in its shortest form and returns the flags that say which.
fn delta(step: i16, one_byte: u8, same_or_positive: u8, out: &mut Vec<u8>) -> u8 {
    if step == 0 {
        return same_or_positive;
    }
    match u8::try_from(step.unsigned_abs()) {
        Ok(size) => {
            out.push(size);
            if step > 0 { one_byte | same_or_positive } else { one_byte }
        }
        Err(_) => {
            out.extend(step.to_be_bytes());
            0
        }
    }
}

fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0, |sum: u32, word| {
        let mut bytes = [0; 4];
        for (to, from) in bytes.iter_mut().zip(word) {
            *to = *from;
        }
        sum.wrapping_add(u32::from_be_bytes(bytes))
    })
}

/// A TrueType file with `glyphs` in order, after an empty glyph 0. `ascent` and `descent` (negative
/// below the line) are in font units, as everything.
pub(crate) fn build(units_per_em: u16, ascent: i16, descent: i16, glyphs: &[Glyph]) -> Vec<u8> {
    let (mut glyf, mut loca, mut hmtx) = (Vec::new(), vec![0_u32, 0], vec![0_u8; 4]);
    let (mut bounds, mut most_points, mut most_contours, mut widest) = ([0_i16; 4], 0_usize, 0_usize, 0_u16);
    for glyph in glyphs {
        let (entry, [l, d, r, u]) = glyph_entry(&glyph.outline);
        glyf.extend(entry);
        loca.push(u32::try_from(glyf.len()).unwrap_or(u32::MAX));
        hmtx.extend(glyph.advance.to_be_bytes());
        hmtx.extend(l.to_be_bytes());
        bounds = [bounds[0].min(l), bounds[1].min(d), bounds[2].max(r), bounds[3].max(u)];
        most_points = most_points.max(glyph.outline.contours.iter().map(Vec::len).sum());
        most_contours = most_contours.max(glyph.outline.contours.len());
        widest = widest.max(glyph.advance);
    }
    let count = u16::try_from(glyphs.len().saturating_add(1)).unwrap_or(u16::MAX);
    let word = |v: usize| u16::try_from(v).unwrap_or(u16::MAX);

    let mut head = Vec::with_capacity(54);
    head.extend([0, 1, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0x5F, 0x0F, 0x3C, 0xF5, 0, 0]);
    head.extend(units_per_em.to_be_bytes());
    head.extend([0; 16]);
    head.extend(bounds.iter().flat_map(|v| v.to_be_bytes()));
    // Plain style, 8 pixels at least, mixed directions, long `loca` offsets.
    head.extend([0, 0, 0, 8, 0, 2, 0, 1, 0, 0]);

    let mut hhea = vec![0, 1, 0, 0];
    hhea.extend(ascent.to_be_bytes());
    hhea.extend(descent.to_be_bytes());
    hhea.extend([0, 0]);
    hhea.extend(widest.to_be_bytes());
    hhea.extend([0; 4]);
    hhea.extend(bounds[2].to_be_bytes());
    hhea.extend([0, 1, 0, 0, 0, 0]);
    hhea.extend([0; 10]);
    hhea.extend(count.to_be_bytes());

    let mut maxp = vec![0, 1, 0, 0];
    for v in [count, word(most_points), word(most_contours), 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0] {
        maxp.extend(v.to_be_bytes());
    }
    let loca: Vec<u8> = loca.iter().flat_map(|v| v.to_be_bytes()).collect();
    let tables: [(&[u8; 4], Vec<u8>); 6] = [(b"glyf", glyf), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx), (b"loca", loca), (b"maxp", maxp)];

    let mut out = vec![0, 1, 0, 0, 0, 6, 0, 64, 0, 2, 0, 32];
    let mut at = out.len() + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend(*tag);
        for v in [checksum(data), u32::try_from(at).unwrap_or(u32::MAX), u32::try_from(data.len()).unwrap_or(u32::MAX)] {
            out.extend(v.to_be_bytes());
        }
        at += data.len().next_multiple_of(4);
    }
    let mut head_at = 0;
    for (tag, data) in &tables {
        if *tag == b"head" {
            head_at = out.len();
        }
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    let adjustment = 0xB1B0_AFBA_u32.wrapping_sub(checksum(&out));
    if let Some(field) = out.get_mut(head_at + 8..head_at + 12) {
        field.copy_from_slice(&adjustment.to_be_bytes());
    }
    out
}
