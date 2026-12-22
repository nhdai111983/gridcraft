//! NexusOffice: a workbook another program wrote, with a big title merged across the table and no
//! row heights: the title's row opens tall enough for its font, and the merged title is selected
//! whole.

use gridcraft_engine::Session;
use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::io::{base64_decode, base64_encode};
use gridcraft_engine::model::{LineInfo, StyleId, Workbook};
use serde_json::json;

/// `merge` holds a title of `size` points on each of two sheets; `row` is row 1's height.
fn titled(size: f32, row: Option<LineInfo>, merge: &str) -> Session {
    let mut wb = Workbook::new();
    let style = wb.styles.derive(StyleId::DEFAULT, |s| s.font.size = size);
    let mut second = gridcraft_engine::model::Sheet::new("Second");
    let sheet = wb.sheet_mut(0).unwrap();
    for sh in [sheet, &mut second] {
        sh.set_value(CellRef::new(0, 0), Value::text("BẢNG THEO DÕI BÁN HÀNG"));
        sh.set_style(CellRef::new(0, 0), style);
        sh.set_value(CellRef::new(3, 0), Value::text("Gạo"));
        sh.merges.push(RangeRef::parse(merge).unwrap());
        if let Some(info) = &row {
            sh.rows.insert(0, *info);
        }
    }
    wb.sheets.push(std::sync::Arc::new(second));
    let bytes = gridcraft_engine::io::save_bytes(&wb, "title.xlsx").unwrap();
    let mut s = Session::new();
    s.execute("file.open", json!({"name": "title.xlsx", "base64": base64_encode(&bytes)})).unwrap();
    s
}

fn row_height(s: &Session, row: u32) -> f32 {
    s.active().unwrap().wb.active().unwrap().row_height(row)
}

#[test]
fn a_title_merged_across_columns_opens_in_a_row_that_fits_its_font() {
    let s = titled(16.0, None, "A1:G1");
    // A 16 pt letter with its accents and descender takes about 1.2 em.
    let em = 16.0 * 96.0 / 72.0;
    assert!(row_height(&s, 0) >= em * 1.2, "row 1 is {} px for {em} px text", row_height(&s, 0));
    assert!(row_height(&s, 0) < em * 2.0, "one line, not two");
    assert!(row_height(&s, 3) < row_height(&s, 0), "a row of normal text keeps its height");
}

#[test]
fn a_height_set_by_hand_and_a_merge_over_several_rows_are_left_alone() {
    let by_hand = LineInfo { size: Some(22.0), custom: true, ..LineInfo::default() };
    assert_eq!(row_height(&titled(16.0, Some(by_hand), "A1:G1"), 0), 22.0);
    let tall = titled(16.0, None, "A1:G2");
    assert_eq!(row_height(&tall, 0), row_height(&tall, 3), "the title has two rows to sit in");
}

#[test]
fn the_fitted_height_is_not_saved_as_one_set_by_hand() {
    let mut s = titled(16.0, None, "A1:G1");
    assert!(!s.active().unwrap().is_dirty(), "opening is not a change");
    let fitted = row_height(&s, 0);
    let saved = s.execute("file.saveBytes", json!({"format": "xlsx"})).unwrap();
    let bytes = base64_decode(saved["base64"].as_str().unwrap()).unwrap();
    let (wb, _) = gridcraft_engine::io::open_bytes("again.xlsx", &bytes).unwrap();
    let info = wb.active().unwrap().rows.get(&0).copied().unwrap_or_default();
    assert!(!info.custom, "still an automatic height");
    assert_eq!(wb.active().unwrap().row_height(0), fitted);
}

#[test]
fn a_merged_active_cell_is_selected_whole_on_open_on_another_sheet_and_when_found() {
    let mut s = titled(16.0, None, "A1:G1");
    let selected = |s: &Session| s.active().unwrap().selection.current();
    let title = RangeRef::parse("A1:G1").unwrap();
    assert_eq!(selected(&s), title, "just opened");
    s.execute("sheet.activate", json!({"sheet": 1})).unwrap();
    assert_eq!(selected(&s), title, "a sheet shown for the first time");
    s.execute("selection.set", json!({"cell": "C9"})).unwrap();
    s.execute("edit.find", json!({"what": "THEO", "within": "sheet"})).unwrap();
    assert_eq!(selected(&s), title, "found");
}
