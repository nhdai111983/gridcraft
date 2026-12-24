//! NexusOffice: Insert ▸ PivotTable asks where the data is and where the report goes, instead of
//! building a report from whatever is selected; and a refused command says why.

use egui_kittest::kittest::Queryable;
use gridcraft_engine::Session;
use gridcraft_engine::core::RangeRef;
use gridcraft_ui_egui::control::{Outcome, handle};
use gridcraft_ui_egui::i18n::Language;
use serde_json::{Value as Json, json};

/// The sales workbook of the report: a title merged over A1:G1, an empty row, column labels in
/// row 3, eight rows of sales, a total in row 12 and a column chart beside the table. A1 is
/// selected.
fn sales_book() -> Session {
    let mut s = crate::support::blank_session();
    let mut rows = vec![
        json!(["BẢNG THEO DÕI BÁN HÀNG QUÝ IV/2026"]),
        json!([]),
        json!(["STT", "Tên hàng", "Ngày bán", "Số lượng", "Đơn giá", "Thành tiền", "Tỷ lệ"]),
    ];
    for (i, name) in ["Gạo", "Đường", "Sữa", "Muối", "Dầu ăn", "Mì", "Trà", "Cà phê"].into_iter().enumerate() {
        let n = i as u32 + 1;
        rows.push(json!([n, name, format!("2026-10-{:02}", n + 4), 10 * n, 25_000, 250_000 * n, 0.1]));
    }
    rows.push(json!(["Tổng cộng", "", "", 360, "", 9_000_000, 1]));
    s.execute("range.setValues", json!({"range": "A1", "values": rows})).unwrap();
    s.execute("home.mergeCells", json!({"range": "A1:G1"})).unwrap();
    s.execute("insert.chart", json!({"range": "B3:B11,F3:F11", "type": "column", "at": "I3"})).unwrap();
    s.execute("selection.set", json!({"cell": "A1"})).unwrap();
    s
}

/// The window on `session`, in Vietnamese. The test faces lack some Vietnamese letters without
/// the optional fonts; the tests read the controls, not pixels.
fn vietnamese(session: Session) -> crate::common::Harness {
    let mut app = crate::common::app(session);
    app.ui.language = Language::Vi;
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1200.0, 800.0)), app, 4)
}

/// What the ribbon's button, its key tip and the menu do: the command, with nothing asked of it.
fn press_pivot_table(h: &mut crate::common::Harness) {
    h.state_mut().run_or_alert("insert.pivotTable", json!({}));
    h.run_steps(3);
}

/// A method of the control channel, as a script sends it.
fn control(h: &mut crate::common::Harness, method: &str, params: Json) -> Json {
    let ctx = h.ctx.clone();
    match handle(h.state_mut(), &ctx, method, &params) {
        Outcome::Done(v) => v,
        Outcome::Screenshot { .. } => json!(null),
    }
}

fn pivots(h: &crate::common::Harness) -> usize {
    h.state().session.active().unwrap().wb.sheets.iter().map(|sh| sh.pivots.len()).sum()
}

fn field(h: &crate::common::Harness, key: &str) -> String {
    let dialog = h.state().dialog.as_ref().expect("the dialog is open");
    dialog.values.get(key).and_then(|v| v.as_str()).unwrap_or_default().to_string()
}

#[test]
fn on_a_title_the_button_opens_the_dialog_with_no_source_instead_of_an_error() {
    let mut h = vietnamese(sales_book());
    press_pivot_table(&mut h);
    assert!(h.state().message.is_none(), "no message box: {:?}", h.state().message);
    assert!(h.state().dialog.is_some(), "the dialog that asks for the source is open");
    assert_eq!(field(&h, "source"), "", "the title is no list: the source is left for the person to give");
    assert_eq!(pivots(&h), 0, "nothing is built before OK");
    // The window is in Vietnamese: its title and labels are not the English ones.
    let title = h.state().dialog.as_ref().unwrap().title.clone();
    assert_ne!(Language::Vi.tr(&title), title);
    assert!(h.query_all_by_label_contains(Language::Vi.tr(&title)).next().is_some(), "the title is shown");
    // Each control of the window has a role and a name.
    h.check_accessibility();
}

#[test]
fn inside_the_list_the_dialog_proposes_the_list_and_ok_builds_the_report() {
    let mut s = sales_book();
    s.execute("selection.set", json!({"cell": "C6"})).unwrap();
    let mut h = vietnamese(s);
    let sheets = h.state().session.active().unwrap().wb.sheets.len();
    press_pivot_table(&mut h);
    assert_eq!(pivots(&h), 0, "nothing is built before OK");
    // The list around the selection, labels first: not the title two rows above it.
    let source = field(&h, "source");
    let range = RangeRef::parse(&source.rsplit_once('!').map_or(source.as_str(), |(_, r)| r).replace('$', "")).expect("a range");
    assert_eq!((range.start.row, range.start.col, range.end.col), (2, 0, 6), "{source}");
    assert!(range.end.row >= 10, "{source}");
    // The row of totals under the sales is not data: summed with them it would double the sums.
    assert_eq!(range.end.row, 10, "the last sale, not \"Tổng cộng\" under it: {source}");
    let done = control(&mut h, "ui.dialog.confirm", json!({}));
    assert_eq!(done["ok"], json!(true), "{done}");
    h.run_steps(3);
    assert!(h.state().dialog.is_none() && h.state().message.is_none(), "{:?}", h.state().message);
    assert_eq!(pivots(&h), 1);
    assert!(h.state().session.active().unwrap().wb.sheets.len() > sheets, "with no place given, the report goes on a new sheet");
}

#[test]
fn a_source_without_column_labels_is_refused_with_the_reason() {
    let mut h = vietnamese(sales_book());
    press_pivot_table(&mut h);
    // The merged title as the source: its row has one label for seven columns.
    control(&mut h, "ui.dialog.set", json!({"field": "source", "value": "A1:G1"}));
    h.run_steps(2);
    h.get_by_label(&format!("   {}   ", Language::Vi.tr("OK"))).click();
    h.run_steps(3);
    let (_, raw) = h.state().message.clone().expect("the refusal is shown");
    let shown = gridcraft_ui_egui::nexus_errors::tr_error(Language::Vi, &raw);
    let catch_all = Language::Vi.tr(gridcraft_ui_egui::nexus_errors::UNKNOWN_ERROR);
    assert_ne!(shown, catch_all, "the box says why, not only that it failed");
    assert_ne!(shown, raw, "and says it in Vietnamese");
    assert!(h.query_all_by_label_contains(&shown).next().is_some(), "the reason is what the box shows");
    assert!(h.query_all_by_label_contains(catch_all).next().is_none());
    assert_eq!(pivots(&h), 0);
}

#[test]
fn a_last_row_that_is_data_stays_in_the_proposed_source() {
    let mut s = sales_book();
    // Row 12 is one more sale here, not the totals.
    s.execute("range.setValues", json!({"range": "A12", "values": [[9, "Bánh", "2026-10-13", 5, 25_000, 125_000, 0.1]]})).unwrap();
    s.execute("selection.set", json!({"cell": "C6"})).unwrap();
    let mut h = vietnamese(s);
    press_pivot_table(&mut h);
    let source = field(&h, "source");
    let range = RangeRef::parse(&source.rsplit_once('!').map_or(source.as_str(), |(_, r)| r).replace('$', "")).expect("a range");
    assert_eq!((range.start.row, range.end.row), (2, 11), "{source}");
}

/// A list at A1 (name, quantity, amount) with `last` as its last row, selected inside; the
/// 0-based last row of the source the window proposes for it.
fn proposed_last_row(sales: &[(&str, u32, u32)], last: [&str; 3]) -> u32 {
    let mut s = crate::support::blank_session();
    let mut rows = vec![json!(["Tên hàng", "Số lượng", "Thành tiền"])];
    rows.extend(sales.iter().map(|(name, quantity, amount)| json!([name, quantity, amount])));
    s.execute("range.setValues", json!({"range": "A1", "values": rows})).unwrap();
    let row = sales.len() + 2;
    for (column, input) in ["A", "B", "C"].iter().zip(last) {
        s.execute("cell.set", json!({"cell": format!("{column}{row}"), "input": input})).unwrap();
    }
    s.execute("selection.set", json!({"cell": "B2"})).unwrap();
    let mut h = vietnamese(s);
    press_pivot_table(&mut h);
    let source = field(&h, "source");
    let range = RangeRef::parse(&source.rsplit_once('!').map_or(source.as_str(), |(_, r)| r).replace('$', "")).expect("a range");
    assert_eq!((range.start.row, range.start.col, range.end.col), (0, 0, 2), "{source}");
    range.end.row
}

/// A last row is left out only when it is named as a total and is one: a row of data whose name
/// happens to open with such a word must stay, or the report would silently miss its figures.
#[test]
fn only_a_last_row_that_adds_up_the_rows_above_is_left_out() {
    const SALES: &[(&str, u32, u32)] = &[("Gạo", 10, 250_000), ("Đường", 20, 500_000), ("Sữa", 30, 750_000)];
    // Rows 0..=3 are the labels and the three sales; row 4 is the last row under test.
    for (last, kept, why) in [
        (["Tổng cộng", "60", "1500000"], false, "named a total, and its figures are the sums"),
        (["Tổng cộng", "=SUM(B2:B4)", "=SUM(C2:C4)"], false, "named a total, and it sums the rows above"),
        (["TONG", "=SUBTOTAL(9,B2:B4)", "abc"], false, "one column that adds up is enough"),
        (["Tổng cộng", "60", "999"], false, "a column that doesn't add up is no proof against it"),
        (["Tổng đài IP", "5", "4000000"], true, "a product whose name opens with Tổng"),
        (["Sum Vina", "60", "1"], false, "named like a total and adding up: taken for one"),
        (["Tổng công ty Điện lực", "7", "70"], true, "a customer whose name opens with Tổng"),
        (["Bánh", "60", "1500000"], true, "figures that add up under another name"),
    ] {
        let end = proposed_last_row(SALES, last);
        assert_eq!(end, if kept { 4 } else { 3 }, "{last:?}: {why}");
    }
    // Under one row of data, a row named a total proves nothing: equal figures are no sum.
    assert_eq!(proposed_last_row(&SALES[..1], ["Tổng cộng", "10", "250000"]), 2);
    assert_eq!(proposed_last_row(&SALES[..1], ["Tổng đài IP", "10", "250000"]), 2);
}
