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
