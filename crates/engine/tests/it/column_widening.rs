//! NexusOffice: giving numbers a number format they no longer fit in widens their column instead
//! of leaving `####`, in the same undo step; and Increase / Decrease Decimal start from the range
//! they are given.

use gridcraft_engine::Session;
use serde_json::json;

fn session(cells: &[(&str, &str)]) -> Session {
    let mut s = Session::new();
    s.new_workbook();
    for (cell, input) in cells {
        s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
    }
    s
}

fn width(s: &Session, col: u32) -> f32 {
    s.active().unwrap().wb.active().unwrap().col_width(col)
}

fn code(s: &Session, cell: &str) -> String {
    let sheet = s.active().unwrap().wb.active().unwrap();
    let style = sheet.style_id(gridcraft_engine::core::CellRef::parse(cell).unwrap());
    s.active().unwrap().wb.styles.get(style).num_fmt.as_str().to_string()
}

#[test]
fn each_number_format_command_widens_a_column_its_numbers_outgrow() {
    for (command, params) in [
        ("home.numberFormat", json!({"range": "B2", "code": "dddd, dd mmmm yyyy"})),
        ("home.comma", json!({"range": "B2"})),
        ("home.accounting", json!({"range": "B2"})),
        ("home.percent", json!({"range": "B2"})),
        ("home.formatCells", json!({"range": "B2", "style": {"numFmt": "#,##0.0000"}, "widenColumns": true})),
        ("home.comma", json!({"range": "B:B"})),
    ] {
        // Typed, and calculated.
        for input in ["46000000", "=46000*1000"] {
            let mut s = session(&[("B2", input)]);
            // A stored number keeps its column until it is formatted.
            let before = width(&s, 1);
            s.execute(command, params.clone()).unwrap();
            assert!(width(&s, 1) > before, "{command} {params} on {input}: {} is not wider than {before}", width(&s, 1));
            s.execute("edit.undo", json!({})).unwrap();
            assert_eq!((width(&s, 1), code(&s, "B2")), (before, "General".to_string()), "{command}: one undo step");
        }
    }
}

#[test]
fn every_added_decimal_is_still_shown() {
    let mut s = session(&[("B2", "123456")]);
    s.execute("selection.set", json!({"cell": "B2"})).unwrap();
    let mut last = width(&s, 1);
    s.execute("home.comma", json!({"range": "B2"})).unwrap();
    for _ in 0..4 {
        s.execute("home.increaseDecimal", json!({"range": "B2"})).unwrap();
        assert!(width(&s, 1) > last, "{} after {last}", width(&s, 1));
        last = width(&s, 1);
    }
    // Fewer decimals never narrow it.
    s.execute("home.decreaseDecimal", json!({"range": "B2"})).unwrap();
    assert_eq!(width(&s, 1), last);
}

#[test]
fn widths_set_by_hand_hidden_columns_text_and_numbers_that_fit_are_left_alone() {
    let comma = |s: &mut Session| s.execute("home.comma", json!({"range": "B2"})).map(|_| ()).unwrap();
    let mut s = session(&[("B2", "46000000")]);
    s.execute("home.columnWidth", json!({"cols": "B:B", "width": 40})).unwrap();
    comma(&mut s);
    assert_eq!(width(&s, 1), 40.0, "set by hand");

    // Set by hand after the app widened it: the person's width wins from then on.
    let mut s = session(&[("B2", "46000000")]);
    comma(&mut s);
    s.execute("home.columnWidth", json!({"cols": "B:B", "width": 40})).unwrap();
    s.execute("home.increaseDecimal", json!({"range": "B2"})).unwrap();
    assert_eq!(width(&s, 1), 40.0, "set by hand later");

    let mut s = session(&[("B2", "46000000")]);
    s.execute("home.hideColumns", json!({"cols": "B:B"})).unwrap();
    comma(&mut s);
    assert!(s.active().unwrap().wb.active().unwrap().is_col_hidden(1), "still hidden");

    for input in ["a text far too long for its column, which runs over the next one", "7"] {
        let mut s = session(&[("B2", input)]);
        let before = width(&s, 1);
        comma(&mut s);
        assert_eq!(width(&s, 1), before, "{input}");
    }
}

#[test]
fn decimals_start_from_the_range_given_not_from_the_active_cell() {
    let mut s = session(&[("A1", "5"), ("H2", "1.25"), ("H11", "2")]);
    s.execute("home.numberFormat", json!({"range": "H2:H11", "code": "0.0"})).unwrap();
    s.execute("selection.set", json!({"cell": "A1"})).unwrap();
    s.execute("home.increaseDecimal", json!({"range": "H2:H11"})).unwrap();
    assert_eq!((code(&s, "H2"), code(&s, "H11")), ("0.00".to_string(), "0.00".to_string()));
    s.execute("home.decreaseDecimal", json!({"range": "H2:H11"})).unwrap();
    assert_eq!(code(&s, "H2"), "0.0");
    assert_eq!(code(&s, "A1"), "General");
    // Without a range: the selection, from its active cell.
    s.execute("home.increaseDecimal", json!({})).unwrap();
    assert_eq!(code(&s, "A1"), "0.0");
}

/// A workbook as another program writes it, opened: column G has a width of its own in the file,
/// just wide enough for "30,2%"; F4:F11 holds amounts with thousands separators; H and the columns
/// after it have the default width.
fn opened_with_a_narrow_column() -> Session {
    use gridcraft_engine::core::{CellRef, Value};
    use gridcraft_engine::model::{LineInfo, NumFmt, StyleId, Workbook};
    let mut wb = Workbook::new();
    let amount = wb.styles.derive(StyleId::DEFAULT, |s| s.num_fmt = NumFmt::new("#,##0"));
    let percent = wb.styles.derive(StyleId::DEFAULT, |s| s.num_fmt = NumFmt::new("0.0%"));
    let sheet = wb.sheet_mut(0).unwrap();
    for row in 3..11 {
        sheet.set_value(CellRef::new(row, 5), Value::Number(17_380_000.0));
        sheet.set_style(CellRef::new(row, 5), amount);
        sheet.set_value(CellRef::new(row, 6), Value::Number(0.302));
        sheet.set_style(CellRef::new(row, 6), percent);
    }
    sheet.cols.insert(5, LineInfo { size: Some(124.0), ..LineInfo::default() });
    sheet.cols.insert(6, LineInfo { size: Some(40.0), ..LineInfo::default() });
    let bytes = gridcraft_engine::io::save_bytes(&wb, "sales.xlsx").unwrap();
    let mut s = Session::new();
    s.execute("file.open", json!({"name": "sales.xlsx", "base64": gridcraft_engine::io::base64_encode(&bytes)})).unwrap();
    s
}

/// What the grid's own editor sends when Enter commits a cell, in a Vietnamese interface.
fn type_into(s: &mut Session, cell: &str, input: &str) {
    s.execute("cell.set", json!({"cell": cell, "input": input, "locale": "vi-VN", "typed": true})).unwrap();
}

const TYPED: [&str; 3] = ["31/12/2026", "1.234.567,5", "=SUM(F4:F11)*8%"];

/// Typing a date, a formatted number, or a formula whose result takes its inputs' number format,
/// into a default-width column widens the column to show it; one undo takes back the value and
/// the width; text and what already fits leave the column alone.
#[test]
fn typing_a_number_or_date_widens_a_default_column() {
    for input in TYPED {
        let mut s = opened_with_a_narrow_column();
        let before = width(&s, 7);
        type_into(&mut s, "H13", input);
        let widened = width(&s, 7);
        assert!(widened > before, "{input}: {widened} is not wider than {before}");
        // Wide enough now: the same entry below changes nothing.
        type_into(&mut s, "H14", input);
        assert_eq!(width(&s, 7), widened, "{input}: typed again");
        s.execute("edit.undo", json!({})).unwrap();
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(width(&s, 7), before, "{input}: undo gives the width back with the value");
        let sheet = s.active().unwrap().wb.active().unwrap();
        assert!(sheet.value(gridcraft_engine::core::CellRef::parse("H13").unwrap()).is_empty(), "{input}: and the cell is empty again");
    }
    let mut s = opened_with_a_narrow_column();
    let before = width(&s, 7);
    for input in ["một dòng chữ dài hơn bề rộng của cột", "12,5%", "=\"chữ \"&F4", "7"] {
        type_into(&mut s, "H13", input);
        assert_eq!(width(&s, 7), before, "{input}");
    }
}

/// A column that has a width in the file keeps it, whatever is typed: the file's author laid the
/// sheet out, for print or as a form, and a typed date must not move it.
#[test]
fn typing_keeps_a_width_read_from_the_file() {
    for input in TYPED {
        let mut s = opened_with_a_narrow_column();
        let before = width(&s, 6);
        type_into(&mut s, "G13", input);
        assert_eq!(width(&s, 6), before, "{input}");
    }
}

/// A width the person set stays, whatever is typed, also when it was the app that widened the
/// column first; and a formula entered elsewhere than the grid changes no width.
#[test]
fn typing_keeps_a_width_set_by_hand() {
    for input in TYPED {
        let mut s = opened_with_a_narrow_column();
        s.execute("home.columnWidth", json!({"cols": "H:H", "width": 5})).unwrap();
        let set = width(&s, 7);
        type_into(&mut s, "H13", input);
        assert_eq!(width(&s, 7), set, "{input}: set by hand");

        let mut s = opened_with_a_narrow_column();
        type_into(&mut s, "H13", input);
        s.execute("home.columnWidth", json!({"cols": "H:H", "width": 5})).unwrap();
        type_into(&mut s, "H14", input);
        assert_eq!(width(&s, 7), set, "{input}: set by hand after the app widened it");

        let mut s = opened_with_a_narrow_column();
        let before = width(&s, 7);
        s.execute("cell.set", json!({"cell": "H13", "input": input, "locale": "vi-VN"})).unwrap();
        assert_eq!(width(&s, 7), before, "{input}: not typed in the grid");
    }
}
