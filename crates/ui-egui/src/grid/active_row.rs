//! "Highlight the active cell's row" and "… column" (File ▸ Options ▸ General; both at once: View
//! ▸ Show ▸ Row and Column Highlight): a tint across the whole row and down the whole column of
//! the active cell, so the eye keeps its place in a wide or long table.

use super::geo::Geo;
use super::quadrant::QuadrantPaint;
use super::{Rect, Sheet, pos2};

/// The tinted band of `row` inside one quadrant (`rows` x `cols`): none when the row is outside
/// the quadrant or hidden.
pub fn active_row_band(geo: &Geo, sh: &Sheet, row: u32, rows: (u32, u32), cols: (u32, u32)) -> Option<Rect> {
    let height = sh.row_height(row) * geo.z;
    if row < rows.0 || row > rows.1 || height <= 0.0 {
        return None;
    }
    let top = geo.y(sh, row);
    let right = geo.x(sh, cols.1) + sh.col_width(cols.1) * geo.z;
    Some(Rect::from_min_max(pos2(geo.x(sh, cols.0), top), pos2(right, top + height)))
}

/// The tinted band of `col` inside one quadrant: none when the column is outside it or hidden.
pub fn active_col_band(geo: &Geo, sh: &Sheet, col: u32, rows: (u32, u32), cols: (u32, u32)) -> Option<Rect> {
    let width = sh.col_width(col) * geo.z;
    if col < cols.0 || col > cols.1 || width <= 0.0 {
        return None;
    }
    let left = geo.x(sh, col);
    let bottom = geo.y(sh, rows.1) + sh.row_height(rows.1) * geo.z;
    Some(Rect::from_min_max(pos2(left, geo.y(sh, rows.0)), pos2(left + width, bottom)))
}

/// Every rectangle to tint in one quadrant: the row band, and the column band above and below
/// it, so the cell where they cross is tinted once, like the rest.
pub fn active_bands(geo: &Geo, sh: &Sheet, row: Option<u32>, col: Option<u32>, rows: (u32, u32), cols: (u32, u32)) -> Vec<Rect> {
    let row_band = row.and_then(|r| active_row_band(geo, sh, r, rows, cols));
    let mut bands: Vec<Rect> = row_band.into_iter().collect();
    if let Some(c) = col.and_then(|c| active_col_band(geo, sh, c, rows, cols)) {
        match row_band {
            Some(r) if r.top() < c.bottom() && r.bottom() > c.top() => {
                bands.push(Rect::from_min_max(c.min, pos2(c.right(), r.top())));
                bands.push(Rect::from_min_max(pos2(c.left(), r.bottom()), c.max));
            }
            _ => bands.push(c),
        }
    }
    bands.retain(|b| b.is_positive());
    bands
}

/// Paints the bands of one quadrant, when the preferences are on. With `within`, only the part of
/// them inside that area (text running past its cell has just cleared it).
pub(super) fn paint_active_row(q: &QuadrantPaint<'_>, within: Option<Rect>) {
    for band in active_bands(q.geo, q.sheet, q.active_row, q.active_col, q.rows, q.cols) {
        let part = within.map_or(band, |area| band.intersect(area));
        if part.is_positive() {
            q.painter.rect_filled(part, 0.0, q.tokens.active_row);
        }
    }
}
