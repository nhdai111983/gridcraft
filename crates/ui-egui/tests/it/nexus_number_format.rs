//! NexusOffice: Format Cells sets a number by its decimals, separator, sign and negative
//! numbers; format codes are only under Custom.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::core::CellRef;
use gridcraft_ui_egui::SheetApp;
use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn open(input: &str, code: &str) -> Harness {
    let mut session = crate::support::blank_session();
    session.execute("cell.set", json!({"cell": "A1", "input": input})).expect("a value");
    session.execute("home.numberFormat", json!({"range": "A1", "code": code})).expect("a format");
    let mut app = crate::common::app(session);
    app.ui.language = Language::Vi;
    app.wps = true;
    app.embedded = true;
    let mut h = crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1400.0, 850.0)), app, 16);
    h.state_mut().open_dialog("formatCells", json!({"tab": "Number"}));
    h.run_steps(6);
    h
}

fn click(h: &mut Harness, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run_steps(4);
}

/// The cell's format code and text once OK is pressed.
fn confirmed(h: &mut Harness) -> (String, String) {
    click(h, Role::Button, "   OK   ");
    let doc = h.state().session.active().expect("a workbook");
    let sheet = doc.wb.active().expect("a sheet");
    let at = CellRef::new(0, 0);
    let code = doc.wb.styles.get(sheet.style_id(at)).num_fmt.as_str().to_owned();
    (code, gridcraft_engine::display::cell_text(&doc.wb, sheet, at).trim().to_owned())
}

#[test]
fn a_number_is_set_without_a_code() {
    let mut h = open("-1234.5", "General");
    assert!(h.query_by_label("Kiểu (mã định dạng tùy chỉnh):").is_none());
    // The tab and its category have one name; the category is the lower one.
    let named = h.get_all_by_role_and_label(Role::Button, "Số");
    named.max_by(|a, b| a.rect().top().total_cmp(&b.rect().top())).expect("the category").click();
    h.run_steps(4);
    click(&mut h, Role::CheckBox, "Dùng dấu phân cách hàng nghìn");
    // The cell's own number, below zero in each way.
    h.get_by_label_contains("(1.234,50) Đỏ");
    h.get_by_label("(1.234,50)").click();
    h.run_steps(4);
    assert_eq!(confirmed(&mut h), ("#,##0.00_);(#,##0.00)".into(), "(1.234,50)".into()));
}

#[test]
fn money_in_vietnam_is_dong_until_another_sign_is_picked() {
    let mut h = open("1234.5", "General");
    click(&mut h, Role::Button, "Tiền tệ");
    h.get_by_role_and_label(Role::ComboBox, "Ký hiệu tiền:").click();
    h.run_steps(4);
    click(&mut h, Role::Button, "€");
    assert_eq!(confirmed(&mut h).1, "1.235 €");
    let mut h = open("1234.5", "General");
    click(&mut h, Role::Button, "Kế toán");
    assert!(confirmed(&mut h).1.ends_with('₫'));
}

#[test]
fn opening_the_tab_changes_no_format() {
    for code in ["$#,##0", "\"$\"#,##0.00", "0.0##", "#,##0;[Red]-#,##0", "0.000%", "[>5]0;0", "dd/mm/yy"] {
        let mut h = open("7", code);
        assert_eq!(confirmed(&mut h).0, code);
    }
}
