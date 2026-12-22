//! NexusOffice: Review › Language › Convert Encoding (`tools.vietnameseEncoding`).
//!
//! Cells typed in the old TCVN3 (`.VnTime`…) or VNI (`VNI-Times`…) fonts become Unicode text in
//! the matching Unicode font (Times New Roman, Arial…), so they read right on any computer. By
//! default every text cell whose font names a legacy encoding is converted, on every sheet. With
//! `from` the encoding is given and the selected text cells are converted whatever their font.
//! Formulas are left as they are (their text is computed). One undo step.

use std::collections::BTreeMap;

use gridcraft_core::{CellRef, Value};
use serde_json::{Value as Json, json};

use super::{CommandSpec, Result, Session, bad, cmd, edit, has_doc, str_param, target_ranges};
use crate::nexus_vn_legacy::{Legacy, legacy_of_font, to_unicode, unicode_font_for};
use crate::nexus_vn_reading::{Reading, Votes, reading};

/// The command id.
pub const ID: &str = "tools.vietnameseEncoding";

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "tools.vietnameseEncoding",
        "Convert Vietnamese Encoding",
        ["Review", "Language"],
        None,
        "{from?: \"auto\" | \"tcvn3\" | \"vni\", font?: name, range?} → {cells, sheets, skipped, fonts: {old: new}}: text cells in TCVN3 (.Vn… fonts, .Vn…H in capitals) or VNI (VNI-… fonts) become Unicode in the matching Unicode font (or `font`). \"auto\" (the default) converts every such cell on every sheet; \"tcvn3\" or \"vni\" converts the selected text cells whatever their font. Formulas are left alone, and so are cells that already hold Unicode Vietnamese (counted in `skipped`). One undo step.",
        has_doc,
        convert
    )]
}

/// One cell to rewrite: sheet, cell, new text, new font.
type Change = (usize, CellRef, String, String);

/// One text cell in an old font: where it is, its text and font, the encoding, whether the font
/// is all capitals, and how the text reads.
type Found = (usize, CellRef, String, String, Legacy, bool, Reading);

fn convert(s: &mut Session, p: &Json) -> Result<Json> {
    let forced = match str_param(p, "from").unwrap_or("auto") {
        "auto" => None,
        "tcvn3" => Some(Legacy::Tcvn3),
        "vni" => Some(Legacy::Vni),
        other => return Err(bad(ID, format!("from: {other:?} isn't auto, tcvn3 or vni"))),
    };
    let chosen = str_param(p, "font").map(str::trim).filter(|f| !f.is_empty()).map(str::to_string);
    let mut fonts: BTreeMap<String, String> = BTreeMap::new();
    let mut changes: Vec<Change> = Vec::new();
    let mut found: Vec<Found> = Vec::new();
    let mut skipped = 0usize;
    {
        let wb = &s.doc()?.wb;
        let mut look = |sheet: usize, at: CellRef, cell: &gridcraft_model::Cell| {
            let (Value::Text(text), None) = (&cell.value, &cell.formula) else { return };
            let font = &wb.styles.get(cell.style).font.name;
            let (legacy, capitals) = match (forced, legacy_of_font(font)) {
                (Some(f), Some((l, caps))) if f == l => (l, caps),
                (Some(f), _) => (f, false),
                (None, Some(found)) => found,
                (None, None) => return,
            };
            found.push((sheet, at, text.to_string(), font.clone(), legacy, capitals, reading(text, legacy)));
        };
        if forced.is_some() {
            let sheet = wb.active_sheet();
            if let Some(sh) = wb.sheet(sheet) {
                for r in target_ranges(s, p)? {
                    for (at, cell) in sh.cells.iter_range(r) {
                        look(sheet, at, cell);
                    }
                }
            }
        } else {
            for (i, sh) in wb.sheets.iter().enumerate() {
                for (at, cell) in sh.cells.iter() {
                    look(i, at, cell);
                }
            }
        }
    }
    // A cell that could be either follows the others in the same encoding's fonts; a given
    // encoding is believed.
    let mut votes = Votes::default();
    if forced.is_none() {
        for (.., legacy, _, r) in &found {
            votes.add(*legacy, *r);
        }
    }
    for (sheet, at, text, font, legacy, capitals, r) in found {
        if votes.keep(legacy, r) {
            skipped += 1;
            continue;
        }
        let new_font =
            chosen.clone().unwrap_or_else(|| if legacy_of_font(&font).is_some() { unicode_font_for(&font) } else { font.as_str() }.to_string());
        fonts.insert(font, new_font.clone());
        changes.push((sheet, at, to_unicode(&text, legacy, capitals), new_font));
    }
    let cells = changes.len();
    let sheets = changes.iter().map(|c| c.0).collect::<std::collections::BTreeSet<_>>().len();
    if cells > 0 {
        edit(s, |cx| {
            for (sheet, at, text, font) in changes {
                let style = cx.wb.sheet(sheet).and_then(|sh| sh.cells.get(at)).map(|c| c.style).unwrap_or_default();
                let style = cx.wb.styles.derive(style, |st| {
                    st.font.name = font.clone();
                    st.font.charset = None;
                    st.font.family = None;
                });
                if let Some(cell) = cx.sheet_mut(sheet)?.cells.get_mut(at) {
                    cell.value = Value::Text(text.into());
                    cell.style = style;
                }
                cx.touch(sheet, at);
            }
            Ok(())
        })?;
    }
    Ok(json!({"cells": cells, "sheets": sheets, "skipped": skipped, "fonts": fonts}))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sheet typed in the old fonts: a TCVN3 title in the capitals font, a TCVN3 cell, a VNI
    /// cell, a Unicode cell and a formula that must not change.
    fn old_book() -> Session {
        let mut s = Session::new();
        s.new_workbook();
        let put = |s: &mut Session, cell: &str, text: &str, font: &str| {
            s.execute("cell.set", json!({"cell": cell, "input": text})).unwrap();
            s.execute("home.fontName", json!({"range": cell, "name": font})).unwrap();
        };
        put(&mut s, "A1", "b¶ng l\u{00AD}\u{00AC}ng th¸ng 12", ".VnTimeH");
        put(&mut s, "A2", "Hä vµ tªn", ".VnTime");
        put(&mut s, "A3", "Tieáng Vieät", "VNI-Times");
        put(&mut s, "A4", "Tiếng Việt", "Times New Roman");
        s.execute("cell.set", json!({"cell": "A5", "input": "=A2"})).unwrap();
        s
    }

    fn text(s: &Session, cell: &str) -> String {
        let d = s.doc().unwrap();
        let sh = d.wb.sheet(d.wb.active_sheet()).unwrap();
        sh.value(CellRef::parse(cell).unwrap()).display()
    }

    fn font(s: &Session, cell: &str) -> String {
        let d = s.doc().unwrap();
        let sh = d.wb.sheet(d.wb.active_sheet()).unwrap();
        let style = sh.cells.get(CellRef::parse(cell).unwrap()).map(|c| c.style).unwrap_or_default();
        d.wb.styles.get(style).font.name.clone()
    }

    /// BR-VNENC-01/02: cells in TCVN3 or VNI fonts read as Vietnamese in a Unicode font, the
    /// capitals font comes out in capitals, Unicode cells stay, formulas follow; one undo step.
    #[test]
    fn legacy_cells_become_unicode() {
        let mut s = old_book();
        let out = s.execute(ID, json!({})).unwrap();
        assert_eq!(text(&s, "A1"), "BẢNG LƯƠNG THÁNG 12");
        assert_eq!(text(&s, "A2"), "Họ và tên");
        assert_eq!(text(&s, "A3"), "Tiếng Việt");
        assert_eq!(text(&s, "A4"), "Tiếng Việt");
        assert_eq!(text(&s, "A5"), "Họ và tên", "the formula reads the converted cell");
        assert_eq!(font(&s, "A2"), "Times New Roman");
        assert_eq!(out["cells"], 3, "{out}");
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(text(&s, "A2"), "Hä vµ tªn");
        assert_eq!(s.execute(ID, json!({})).unwrap()["cells"], 3);
        assert_eq!(s.execute(ID, json!({})).unwrap()["cells"], 0, "a second run finds nothing");
    }

    /// Text typed in Unicode into a cell that still has an old font (Unikey over `.VnTime`) is
    /// left as it is and counted as skipped, rather than read as TCVN3 or VNI and garbled.
    #[test]
    fn unicode_text_in_an_old_font_is_kept() {
        let mut s = Session::new();
        s.new_workbook();
        for (cell, font) in [("A1", ".VnTime"), ("A2", "VNI-Times")] {
            s.execute("cell.set", json!({"cell": cell, "input": "Tiếng Việt có dấu"})).unwrap();
            s.execute("home.fontName", json!({"range": cell, "name": font})).unwrap();
        }
        let out = s.execute(ID, json!({})).unwrap();
        assert_eq!(text(&s, "A1"), "Tiếng Việt có dấu");
        assert_eq!(text(&s, "A2"), "Tiếng Việt có dấu");
        assert_eq!(out["skipped"], 2, "{out}");
        s.execute(ID, json!({"from": "tcvn3", "range": "A1"})).unwrap();
        assert_eq!(text(&s, "A1"), "Tiếng Việt có dấu", "a given encoding doesn't garble it either");
    }

    /// Short words typed in Unicode over an old font (a header row, one-word cells) are kept, and
    /// a word that could be either follows them; the same sheet's old text is still converted.
    #[test]
    fn short_unicode_cells_are_kept() {
        let mut s = Session::new();
        s.new_workbook();
        let words = ["Có", "Không", "Tên", "Giá", "Tháng", "mét"];
        for (i, word) in words.iter().enumerate() {
            let cell = format!("A{}", i + 1);
            s.execute("cell.set", json!({"cell": cell, "input": word})).unwrap();
            s.execute("home.fontName", json!({"range": cell, "name": ".VnTime"})).unwrap();
        }
        s.execute("cell.set", json!({"cell": "B1", "input": "Sè l\u{AD}îng"})).unwrap();
        s.execute("home.fontName", json!({"range": "B1", "name": ".VnTime"})).unwrap();
        s.execute(ID, json!({})).unwrap();
        for (i, word) in words.iter().enumerate() {
            assert_eq!(text(&s, &format!("A{}", i + 1)), *word);
        }
        assert_eq!(text(&s, "B1"), "Số lượng");
    }

    /// BR-VNENC-04: a given encoding converts the selected text cells whatever their font.
    #[test]
    fn a_given_encoding_converts_the_selection() {
        let mut s = Session::new();
        s.new_workbook();
        s.execute("cell.set", json!({"cell": "B2", "input": "Tieáng Vieät"})).unwrap();
        s.execute("cell.set", json!({"cell": "B3", "input": "naêm"})).unwrap();
        s.execute(ID, json!({"from": "vni", "range": "B2"})).unwrap();
        assert_eq!(text(&s, "B2"), "Tiếng Việt");
        assert_eq!(text(&s, "B3"), "naêm", "outside the range");
        assert!(s.execute(ID, json!({"from": "big5"})).is_err());
    }
}
