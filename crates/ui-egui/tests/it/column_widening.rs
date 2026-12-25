//! NexusOffice: a number format that makes a number longer than its column widens the column, so
//! the grid paints the number and not `####`.

use gridcraft_engine::Session;
use serde_json::json;

#[test]
fn formatted_numbers_are_painted_in_full() {
    let mut s: Session = crate::support::blank_session();
    for (cell, input) in [("E2", "46000"), ("D2", "35000"), ("C2", "123456789"), ("B2", "=1000000*3")] {
        s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
    }
    s.execute("selection.set", json!({"range": "H20"})).unwrap();
    let mut h = crate::support::harness(s, 4);
    for (command, params) in [
        ("home.numberFormat", json!({"range": "E2", "code": "dd/mm/yyyy"})),
        ("home.comma", json!({"range": "D2"})),
        ("home.accounting", json!({"range": "C2"})),
        ("home.numberFormat", json!({"range": "B2", "code": "#,##0.0000"})),
    ] {
        h.state_mut().run(command, params).unwrap();
    }
    h.run_steps(4);
    let painted =
        |start: &str| h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().trim().starts_with(start)));
    for text in ["09/12/2025", "35,000.00", "3,000,000.0000"] {
        assert!(painted(text), "{text} is painted");
    }
    assert!(!painted("##"), "nothing is cut to ####");
}

/// Typed into a default-width column, a date and a formula over formatted amounts are painted
/// in full, not as `####`; in a column that has a narrow width in the file they are cut, and the
/// column stays as the file has it.
#[test]
fn typed_dates_and_formula_results_are_painted_in_full() {
    use gridcraft_engine::core::{CellRef, Value};
    use gridcraft_engine::model::{LineInfo, NumFmt, StyleId, Workbook};
    let mut wb = Workbook::new();
    let amount = wb.styles.derive(StyleId::DEFAULT, |s| s.num_fmt = NumFmt::new("#,##0"));
    let sheet = wb.sheet_mut(0).unwrap();
    for row in 3..11 {
        sheet.set_value(CellRef::new(row, 5), Value::Number(17_380_000.0));
        sheet.set_style(CellRef::new(row, 5), amount);
    }
    sheet.cols.insert(5, LineInfo { size: Some(124.0), ..LineInfo::default() });
    sheet.cols.insert(6, LineInfo { size: Some(40.0), ..LineInfo::default() });
    let bytes = gridcraft_engine::io::save_bytes(&wb, "sales.xlsx").unwrap();
    let mut s = Session::new();
    s.execute("file.open", json!({"name": "sales.xlsx", "base64": gridcraft_engine::io::base64_encode(&bytes)})).unwrap();
    let mut h = crate::support::harness(s, 4);
    for (cell, input) in [("H13", "12/31/2026"), ("H14", "=SUM(F4:F11)*8%")] {
        h.state_mut().run("cell.set", json!({"cell": cell, "input": input, "typed": true})).unwrap();
    }
    h.run_steps(4);
    let painted =
        |start: &str| h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().trim().starts_with(start)));
    for text in ["12/31/2026", "11,123,200"] {
        assert!(painted(text), "{text} is painted");
    }
    assert!(!painted("##"), "nothing is cut to ####");
    h.state_mut().run("cell.set", json!({"cell": "G13", "input": "12/31/2026", "typed": true})).unwrap();
    h.run_steps(4);
    let cut = h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().trim().starts_with("##")));
    assert!(cut, "the file's narrow column shows ####");
    assert_eq!(h.state().session.active().unwrap().wb.active().unwrap().col_width(6), 40.0, "at the width the file gave it");
}
