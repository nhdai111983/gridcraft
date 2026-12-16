//! NexusOffice: Insert › Diagram. A list, process, cycle, hierarchy, pyramid or matrix of the
//! given items, drawn as ordinary shapes (boxes, ovals, arrows and lines with their text), so
//! each stays editable, prints and saves to .xlsx. It is not a linked diagram: there is no outline
//! pane, and changing the items later means editing the shapes.

use gridcraft_core::CellRef;
use gridcraft_model::{Anchor, Color, Shape, ShapeFormat, ShapeKind, Sheet};
use serde_json::{Value as Json, json};

use super::{Result, Session, bad, cell_param, edit};

const CMD: &str = "insert.smartArt";
/// Most items a diagram takes (a matrix takes four).
pub(super) const MAX_ITEMS: usize = 12;
/// Longest item text.
const MAX_ITEM_CHARS: usize = 255;

/// One shape of the diagram, placed in points from the diagram's top-left corner.
struct Piece {
    kind: ShapeKind,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    rotation: f32,
    text: String,
    /// Connectors (arrows, lines) take the outline colour and no fill.
    connector: bool,
}

fn boxed(kind: ShapeKind, x: f64, y: f64, w: f64, h: f64, text: &str) -> Piece {
    Piece { kind, x, y, w, h, rotation: 0.0, text: text.to_string(), connector: false }
}

/// A line or arrow from (x1, y1) to (x2, y2): a flat shape as long as the segment, centred on its
/// midpoint and turned to its angle (shapes draw from their top-left to their bottom-right).
fn segment(kind: ShapeKind, (x1, y1): (f64, f64), (x2, y2): (f64, f64)) -> Piece {
    let len = (x2 - x1).hypot(y2 - y1);
    let (cx, cy) = ((x1 + x2) / 2.0, (y1 + y2) / 2.0);
    let deg = (y2 - y1).atan2(x2 - x1).to_degrees().rem_euclid(360.0);
    Piece { kind, x: cx - len / 2.0, y: cy, w: len, h: 0.0, rotation: deg as f32, text: String::new(), connector: true }
}

/// The shapes of `kind` for `items`, or why it can't be drawn.
fn layout(kind: &str, items: &[String]) -> std::result::Result<Vec<Piece>, String> {
    let n = items.len();
    let mut out = Vec::new();
    match kind {
        "list" => {
            for (i, t) in items.iter().enumerate() {
                out.push(boxed(ShapeKind::RoundedRectangle, i as f64 * 132.0, 0.0, 120.0, 72.0, t));
            }
        }
        "process" => {
            for (i, t) in items.iter().enumerate() {
                let x = i as f64 * 150.0;
                out.push(boxed(ShapeKind::Rectangle, x, 0.0, 110.0, 64.0, t));
                if i + 1 < n {
                    out.push(segment(ShapeKind::Arrow, (x + 114.0, 32.0), (x + 146.0, 32.0)));
                }
            }
        }
        "cycle" => {
            let r = 60.0 + 14.0 * n as f64;
            let (w, h) = (104.0, 60.0);
            // Each oval's top-left corner, on a circle of radius `r`.
            let at = |i: usize| {
                let a = -std::f64::consts::FRAC_PI_2 + std::f64::consts::TAU * i as f64 / n as f64;
                (r + r * a.cos(), r + r * a.sin())
            };
            for (i, t) in items.iter().enumerate() {
                let (x, y) = at(i);
                out.push(boxed(ShapeKind::Ellipse, x, y, w, h, t));
            }
            if n >= 2 {
                for i in 0..n {
                    let (ax, ay) = at(i);
                    let (bx, by) = at((i + 1) % n);
                    // Centre to centre, short of both ovals.
                    let (dx, dy) = (bx - ax, by - ay);
                    let len = dx.hypot(dy).max(1.0);
                    let (ux, uy) = (dx / len, dy / len);
                    let gap = (len * 0.3).min(56.0);
                    let o = (w / 2.0, h / 2.0);
                    out.push(segment(ShapeKind::Arrow, (ax + o.0 + ux * gap, ay + o.1 + uy * gap), (bx + o.0 - ux * gap, by + o.1 - uy * gap)));
                }
            }
        }
        "hierarchy" => {
            // The first item heads the chart; the others report to it, in a row under it.
            let Some((head, rest)) = items.split_first() else { return Err("a diagram needs at least one item".into()) };
            let (w, h, gap) = (110.0, 56.0, 16.0);
            let row = rest.len().max(1) as f64 * (w + gap) - gap;
            let head_x = (row - w) / 2.0;
            out.push(boxed(ShapeKind::Rectangle, head_x, 0.0, w, h, head));
            for (i, t) in rest.iter().enumerate() {
                let x = i as f64 * (w + gap);
                out.push(segment(ShapeKind::Line, (head_x + w / 2.0, h), (x + w / 2.0, h + 48.0)));
                out.push(boxed(ShapeKind::Rectangle, x, h + 48.0, w, h, t));
            }
        }
        "pyramid" => {
            // The first item at the top, each level wider than the one above.
            let base = 120.0 + 60.0 * n as f64;
            for (i, t) in items.iter().enumerate() {
                let w = base * (i + 1) as f64 / n as f64;
                out.push(boxed(ShapeKind::Rectangle, (base - w) / 2.0, i as f64 * 50.0, w, 46.0, t));
            }
        }
        "matrix" => {
            if n > 4 {
                return Err("a matrix takes at most 4 items".into());
            }
            for (i, t) in items.iter().enumerate() {
                out.push(boxed(ShapeKind::RoundedRectangle, (i % 2) as f64 * 136.0, (i / 2) as f64 * 88.0, 130.0, 82.0, t));
            }
        }
        _ => return Err("`kind` must be list, process, cycle, hierarchy, pyramid or matrix".into()),
    }
    Ok(out)
}

/// The cell under the point `x`, `y` (sheet points) and the offset into it.
fn place(sheet: &Sheet, x: f64, y: f64) -> (CellRef, f32, f32) {
    let col = sheet.col_at(x.max(0.0));
    let row = sheet.row_at(y.max(0.0));
    (CellRef::new(row, col), (x - sheet.col_left(col)).max(0.0) as f32, (y - sheet.row_top(row)).max(0.0) as f32)
}

/// Where a diagram put at the active cell starts so that it covers no shape already on the sheet
/// (a second diagram inserted at the same cell went on top of the first): moved down below the
/// shapes it would cover, a few times at most.
fn below_shapes(sheet: &Sheet, pieces: &[Piece], x0: f64, y0: f64) -> f64 {
    let w = pieces.iter().map(|p| p.x + p.w).fold(0.0, f64::max);
    let h = pieces.iter().map(|p| p.y + p.h).fold(0.0, f64::max);
    let rects: Vec<(f64, f64, f64, f64)> = sheet
        .shapes
        .iter()
        .map(|sh| {
            let a = &sh.anchor;
            let (x, y) = (sheet.col_left(a.cell.col) + f64::from(a.dx), sheet.row_top(a.cell.row) + f64::from(a.dy));
            (x, y, x + f64::from(a.width), y + f64::from(a.height.max(1.0)))
        })
        .collect();
    let mut y = y0;
    for _ in 0..64 {
        let hit = rects.iter().filter(|r| r.0 < x0 + w && x0 < r.2 && r.1 < y + h && y < r.3).map(|r| r.3).fold(f64::NAN, f64::max);
        if hit.is_nan() {
            break;
        }
        y = hit + 12.0;
    }
    y
}

pub(super) fn insert_smart_art(s: &mut Session, p: &Json) -> Result<Json> {
    let kind = p.get("kind").and_then(Json::as_str).unwrap_or("list");
    let items: Vec<String> = match p.get("items") {
        None => vec!["1".into(), "2".into(), "3".into()],
        Some(Json::Array(a)) => a
            .iter()
            .map(|v| v.as_str().map(|t| t.replace(['\r', '\n'], " ").trim().to_string()).ok_or_else(|| bad(CMD, "`items` must be a list of text")))
            .collect::<Result<Vec<_>>>()?
            .into_iter()
            .filter(|t| !t.is_empty())
            .collect(),
        Some(_) => return Err(bad(CMD, "`items` must be a list of text")),
    };
    if items.is_empty() {
        return Err(bad(CMD, "a diagram needs at least one item"));
    }
    if items.len() > MAX_ITEMS {
        return Err(bad(CMD, format!("a diagram takes at most {MAX_ITEMS} items")));
    }
    if items.iter().any(|t| t.chars().nth(MAX_ITEM_CHARS).is_some()) {
        return Err(bad(CMD, format!("an item is longer than {MAX_ITEM_CHARS} characters")));
    }
    let pieces = layout(kind, &items).map_err(|e| bad(CMD, e))?;
    let d = s.doc()?;
    let given = cell_param(s, p, "at")?;
    let at = given.unwrap_or(d.selection.active);
    let sheet_ix = d.wb.active_sheet();
    let sheet = d.wb.active().ok_or_else(|| bad(CMD, "no active sheet"))?;
    let (x0, mut y0) = (sheet.col_left(at.col), sheet.row_top(at.row));
    if given.is_none() {
        y0 = below_shapes(sheet, &pieces, x0, y0);
    }
    let first = d.wb.next_object_id();
    let shapes: Vec<Shape> = pieces
        .into_iter()
        .enumerate()
        .map(|(i, pc)| {
            let (cell, dx, dy) = place(sheet, x0 + pc.x, y0 + pc.y);
            Shape {
                id: first + i as u32,
                kind: pc.kind,
                anchor: Anchor { cell, dx, dy, width: pc.w as f32, height: pc.h as f32, mode: Default::default() },
                fill: if pc.connector { Color::Auto } else { Color::Theme(4, 0) },
                line: Color::Theme(4, -250),
                text: pc.text,
                format: ShapeFormat::default(),
                rotation: pc.rotation,
                math: Default::default(),
            }
        })
        .collect();
    let ids: Vec<u32> = shapes.iter().map(|sh| sh.id).collect();
    edit(s, |cx| {
        cx.sheet_mut(sheet_ix)?.shapes.extend(shapes);
        Ok(json!({"shapes": ids, "note": "drawn as shapes: edit each shape's text, there is no outline pane"}))
    })
}

#[cfg(test)]
mod tests {
    use super::layout;

    fn items(n: usize) -> Vec<String> {
        (1..=n).map(|i| format!("Mục {i}")).collect()
    }

    #[test]
    fn every_kind_draws_each_item_once_and_no_two_boxes_overlap() {
        for kind in ["list", "process", "cycle", "hierarchy", "pyramid", "matrix"] {
            let n = if kind == "matrix" { 4 } else { 6 };
            let pieces = layout(kind, &items(n)).unwrap();
            let boxes: Vec<_> = pieces.iter().filter(|p| !p.connector).collect();
            assert_eq!(boxes.len(), n, "{kind}");
            for (i, t) in items(n).iter().enumerate() {
                assert!(boxes.iter().any(|b| &b.text == t), "{kind}: item {i}");
            }
            for (i, a) in boxes.iter().enumerate() {
                for b in &boxes[i + 1..] {
                    let apart = a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                    assert!(apart, "{kind}: “{}” and “{}” overlap", a.text, b.text);
                }
            }
            assert!(pieces.iter().all(|p| p.x >= -1.0 && p.y >= -1.0), "{kind}: drawn right and below the cell");
        }
    }

    #[test]
    fn a_process_and_a_cycle_join_their_steps_with_arrows() {
        let process = layout("process", &items(4)).unwrap();
        assert_eq!(process.iter().filter(|p| p.connector).count(), 3, "one arrow between each pair of steps");
        let cycle = layout("cycle", &items(4)).unwrap();
        assert_eq!(cycle.iter().filter(|p| p.connector).count(), 4, "and back to the start in a cycle");
        assert!(layout("matrix", &items(5)).is_err());
        assert!(layout("spiral", &items(2)).is_err());
    }
}
