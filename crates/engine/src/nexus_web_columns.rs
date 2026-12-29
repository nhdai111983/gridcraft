//! NexusOffice: how wide the columns of a web page's tables are on a sheet: as wide as the page
//! says, else as wide as what they hold. At the standard width a long number is only `####`.

use std::collections::{BTreeMap, HashMap};

use gridcraft_core::Value;
use gridcraft_model::{LineInfo, Sheet, StyleId, Workbook};

use crate::TextWidth;
use crate::clip_html::{HtmlCell, attr, decode, find_ci, tag_end};
use crate::cmd::format::approx_text_width;

/// The widest a column gets for its text: longer text runs on or is cut, as in any cell.
/// Numbers get the room they need.
const WIDEST_TEXT: f32 = 360.0;
/// The widest a column can be.
const WIDEST: f32 = 1785.0;
/// Room beside the text, as `home.autofitColumnWidth` leaves.
const BESIDE: f32 = 6.0;
/// Distinct texts measured exactly; the rest are measured quickly.
const EXACT: usize = 2_000;

/// A tag's width in pixels, from its style or its `width`; none for a share of the page (`20%`).
pub(crate) fn width(attrs: &str) -> Option<u16> {
    let style = attr(attrs, "style").map(decode);
    let styled = style.as_deref().and_then(|css| {
        css.split(';').filter_map(|rule| rule.split_once(':')).find(|(key, _)| key.trim().eq_ignore_ascii_case("width")).map(|(_, value)| value)
    });
    let pixels = styled.and_then(pixels).or_else(|| attr(attrs, "width").and_then(pixels))?;
    // In range: a whole number of pixels from 1 to the widest.
    (pixels >= 1.0).then(|| pixels.min(WIDEST).round() as u16)
}

fn pixels(length: &str) -> Option<f32> {
    let length = length.trim();
    let unit = length.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(length.len());
    let (number, unit) = (length.get(..unit)?, length.get(unit..)?.split_whitespace().next().unwrap_or_default());
    let one = match unit.to_ascii_lowercase().as_str() {
        "" | "px" => 1.0,
        "pt" => 96.0 / 72.0,
        "in" => 96.0,
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        _ => return None,
    };
    number.parse::<f32>().ok().map(|n| n * one).filter(|n| n.is_finite())
}

/// The widths the page gives the columns of the table whose text is `html` and whose cells are
/// `rows`: on its `<col>`s, else on a cell of the column alone.
pub(crate) fn given(html: &str, rows: &[Vec<HtmlCell>]) -> Vec<Option<u16>> {
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let mut widths = listed(html, count);
    widths.resize(count, None);
    for row in rows {
        for (width, cell) in widths.iter_mut().zip(row) {
            *width = width.or(cell.width);
        }
    }
    widths
}

/// The widths on the `<col>` and `<colgroup>` tags before the table's first row, for at most
/// `count` columns.
fn listed(html: &str, count: usize) -> Vec<Option<u16>> {
    let head = html.get(..find_ci(html, "<tr").unwrap_or(html.len())).unwrap_or_default();
    let mut widths: Vec<Option<u16>> = Vec::new();
    // The open group: its first column, and the width its columns have unless they say another.
    let mut group = (0, None);
    let mut rest = head;
    while let Some(at) = rest.find('<') {
        rest = rest.get(at..).unwrap_or_default();
        if let Some(comment) = rest.strip_prefix("<!--") {
            rest = comment.find("-->").and_then(|end| comment.get(end..)).unwrap_or_default();
            continue;
        }
        let Some(end) = tag_end(rest) else { break };
        let tag = rest.get(1..end).unwrap_or_default();
        rest = rest.get(end..).unwrap_or_default();
        let (name, attrs) = tag.split_at(tag.find(|c: char| c.is_whitespace() || c == '/').unwrap_or(tag.len()));
        let own = width(attrs);
        let width = if name.eq_ignore_ascii_case("colgroup") {
            group = (widths.len(), own);
            own
        } else if name.eq_ignore_ascii_case("col") {
            // The group's own span counts only when it has no columns inside.
            widths.truncate(group.0);
            own.or(group.1)
        } else {
            if name.eq_ignore_ascii_case("/colgroup") {
                group = (widths.len(), None);
            }
            continue;
        };
        let span = attr(attrs, "span").and_then(|span| span.trim().parse::<usize>().ok()).unwrap_or(1).max(1);
        widths.extend(std::iter::repeat_n(width, span.min(count.saturating_sub(widths.len()))));
        if name.eq_ignore_ascii_case("col") {
            group.0 = widths.len();
        }
    }
    widths
}

/// Gives the columns of `sheet` the widths the page gives them.
pub(crate) fn set(sheet: &mut Sheet, widths: &[Option<u16>]) {
    for (col, width) in (0..).zip(widths) {
        if let Some(width) = width {
            sheet.cols.insert(col, LineInfo { size: Some(f32::from(*width)), ..Default::default() });
        }
    }
}

/// Makes the columns of every sheet of `wb` as wide as what they hold.
pub(crate) fn fit_all(wb: &mut Workbook, measure: Option<&TextWidth>) {
    for i in 0..wb.sheets.len() {
        fit(wb, i, measure);
    }
}

/// Makes the columns of a sheet as wide as what they hold, none narrower than before. A column
/// that has a width already only grows for a number, as a page's own column does.
pub(crate) fn fit(wb: &mut Workbook, sheet: usize, measure: Option<&TextWidth>) {
    let Some(sh) = wb.sheet(sheet) else { return };
    let mut widest: BTreeMap<u32, f32> = BTreeMap::new();
    let mut known: HashMap<(StyleId, String), f32> = HashMap::new();
    for (at, cell) in sh.cells.iter() {
        let set = sh.cols.get(&at.col).is_some_and(|col| col.size.is_some());
        let text = matches!(cell.value, Value::Text(_));
        let now = widest.get(&at.col).copied().unwrap_or(0.0);
        if cell.value.is_empty() || (text && (set || now >= WIDEST_TEXT)) {
            continue;
        }
        let style = wb.styles.get(cell.style);
        let shown = (cell.style, crate::display::cell_text(wb, sh, at));
        let measured = known.len() < EXACT;
        let width = known.get(&shown).copied().unwrap_or_else(|| match measure {
            Some(measure) => measure(&shown.1, &style.font, measured),
            None => approx_text_width(&shown.1, style.font.size, style.font.bold),
        });
        if measured {
            known.insert(shown, width);
        }
        let width = width + BESIDE + sh.filter_button_space(at);
        let width = if text { width.min(WIDEST_TEXT) } else { width.min(WIDEST) };
        widest.insert(at.col, now.max(width));
    }
    let wider: Vec<(u32, f32)> = widest.into_iter().filter(|&(col, width)| width > sh.col_width(col)).collect();
    let Some(sh) = wb.sheet_mut(sheet).filter(|_| !wider.is_empty()) else { return };
    for (col, width) in wider {
        sh.cols.entry(col).or_default().size = Some(width.ceil());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_width_is_read_in_its_unit() {
        assert_eq!(width(r#"width="85""#), Some(85));
        assert_eq!(width("width=64 style='mso-width-alt:2340;width:48pt'"), Some(64));
        assert_eq!(width(r#"style="max-width:9px; WIDTH: 1in !important""#), Some(96));
        for none in ["", r#"width="20%""#, "width=0", "width=*", "style='width:auto'", "width=-5", "width=1e9"] {
            assert_eq!(width(none), None, "{none}");
        }
        assert_eq!(width("width=99999999999999999999"), Some(1785));
    }

    #[test]
    fn columns_are_listed_with_their_groups() {
        let widths = |html: &str| listed(html, 5);
        assert_eq!(widths("<table><col width=10><col><col width=30 span=2><tr><td width=9>"), [Some(10), None, Some(30), Some(30)]);
        assert_eq!(
            widths("<table><colgroup span=2 width=20></colgroup><colgroup width=5><col><col width=7></colgroup><tr>"),
            [Some(20), Some(20), Some(5), Some(7)]
        );
        assert_eq!(widths("<table><!-- <col width=1> --><col width=3 span=99999999>"), [Some(3); 5]);
        assert_eq!(widths("<table><col width=3"), []);
    }
}
