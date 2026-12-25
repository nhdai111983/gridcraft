//! NexusOffice: how large a chart's text is, and how category labels that don't fit side by side
//! are placed: slanted or spaced out, never smaller.

use gridcraft_model::Chart;

use super::frame::{Bx, CatAxis};
use super::{Ctx, HAlign, PI, Prim, TEXT, VAlign};

/// One point in the chart's units, pixels at 96 dpi.
const POINT: f32 = 96.0 / 72.0;
/// The title's size when the file gives none.
const TITLE: f32 = 14.0;
/// Every other text's size when the file gives none.
const BODY: f32 = 10.0;
/// The share of a chart's height that slanted category labels may take.
const MAX_DEPTH: f32 = 0.5;
/// The share of its width that the room left of the plot may take for the first slanted label.
const MAX_LEFT: f32 = 0.3;
/// sin 45° and cos 45°.
const SLANT: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// The sizes a chart's text is drawn at, in the chart's units.
#[derive(Clone, Copy, Debug)]
pub(super) struct Sizes {
    pub(super) title: f32,
    pub(super) axis_title: f32,
    /// The labels of the category (or x) axis, and of the value axis.
    pub(super) categories: f32,
    pub(super) values: f32,
    pub(super) legend: f32,
    /// Data labels, the names inside a treemap, a data table's cells.
    pub(super) labels: f32,
}

impl Sizes {
    pub(super) fn of(chart: &Chart) -> Sizes {
        let f = &chart.font_sizes;
        let px = |points: Option<f32>, default: f32| points.filter(|p| p.is_finite() && *p >= 1.0).unwrap_or(default).min(400.0) * POINT;
        Sizes {
            title: px(f.title, TITLE),
            axis_title: px(f.axis_title, BODY),
            categories: px(f.categories, BODY),
            values: px(f.values, BODY),
            legend: px(f.legend, BODY),
            labels: px(f.labels, BODY),
        }
    }
}

impl Default for Sizes {
    /// The sizes of a chart whose file gives none.
    fn default() -> Sizes {
        let (title, body) = (TITLE * POINT, BODY * POINT);
        Sizes { title, axis_title: body, categories: body, values: body, legend: body, labels: body }
    }
}

/// How the labels of a category axis that runs across are placed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Placement {
    /// Level, one label every `step` categories.
    Level { step: usize },
    /// At 45°, ending at their categories, one every `step`; the longest takes `depth` below the axis.
    Slanted { step: usize, depth: f32 },
}

impl Placement {
    /// How far slanted labels reach below the axis; `None` for level ones, which take one line.
    pub(super) fn depth(self) -> Option<f32> {
        match self {
            Placement::Slanted { depth, .. } => Some(depth),
            Placement::Level { .. } => None,
        }
    }
}

/// Chooses the placement of the labels of `axis`, `width` long: level while each fits its slot;
/// else whichever of slanting and spacing out shows more of them. Labels with outer levels under
/// them, and those of a data table, stay level. `height` is the chart area's.
pub(super) fn place(ctx: &Ctx, axis: &CatAxis, width: f32, height: f32) -> Placement {
    let CatAxis::Labels(labels, []) = axis else { return Placement::Level { step: 1 } };
    let size = ctx.size.categories;
    let n = labels.len().max(1);
    let slot = width / n as f32;
    let longest = labels.iter().take(2000).map(|t| ctx.tw(t, size)).fold(0.0f32, f32::max);
    let every = |room: f32| ((room / slot.max(1e-3)).ceil() as usize).clamp(1, n);
    let level = every(longest + 6.0);
    // Slanted labels stand a line apart, measured across them.
    let slanted = every(size * 1.25 / SLANT);
    if slanted < level {
        let depth = ((longest + size) * SLANT + 4.0).min(height * MAX_DEPTH);
        Placement::Slanted { step: slanted, depth }
    } else {
        Placement::Level { step: level }
    }
}

/// The room left of a plot `width` wide (both together) that its first slanted label reaches into;
/// 0 when the labels are level.
pub(super) fn left_reach(ctx: &Ctx, axis: &CatAxis, placement: Placement, width: f32) -> f32 {
    let (CatAxis::Labels(labels, _), Placement::Slanted { .. }) = (axis, placement) else { return 0.0 };
    let size = ctx.size.categories;
    let first = labels.first().map_or(0.0, |t| ctx.tw(t, size));
    let half_slot = width / labels.len().max(1) as f32 / 2.0;
    ((first + size) * SLANT - half_slot).clamp(0.0, width * MAX_LEFT)
}

/// Draws the labels slanted under `plot`, each cut to the room it has: `depth` below the axis, and
/// what lies left of its category from `left` on.
pub(super) fn draw_slanted(ctx: &mut Ctx, labels: &[String], size: f32, plot: Bx, left: f32, (step, depth): (usize, f32)) {
    let slot = plot.w / labels.len().max(1) as f32;
    let y = plot.bottom() + 3.0 + size * 0.5 * SLANT;
    for (j, label) in labels.iter().enumerate().step_by(step.max(1)) {
        let x = plot.x + (j as f32 + 0.5) * slot + size * 0.25;
        let room = (depth - 4.0 - size * SLANT).min(x - left - size * 0.5 * SLANT) / SLANT;
        let text = ctx.fit(label, size, room.max(0.0) + 0.5);
        if text.is_empty() {
            continue;
        }
        ctx.out.push(Prim::Text { x, y, text, size, color: TEXT, bold: false, align: HAlign::Right, valign: VAlign::Middle, rotation: -PI / 4.0 });
    }
}
