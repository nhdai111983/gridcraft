//! NexusOffice: Move or Copy, Remove Duplicates and New Name offer the workbook's own sheets and
//! columns to pick from; nobody types a position, a column letter or a sheet's name.

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use gridcraft_ui_egui::SheetApp;
use gridcraft_ui_egui::i18n::Language;
use serde_json::{Value as Json, json};

type Harness = egui_kittest::Harness<'static, SheetApp>;

const OK: &str = "   OK   ";

/// A workbook with the sheets Một, Hai, Ba, the first one shown with a small table on it.
fn dialog(name: &str, params: Json) -> Harness {
    let mut session = crate::support::blank_session();
    for _ in 0..2 {
        session.execute("home.insertSheet", json!({})).expect("a sheet");
    }
    for (sheet, name) in ["Một", "Hai", "Ba"].iter().enumerate() {
        session.execute("sheet.rename", json!({"sheet": sheet, "name": name})).expect("renamed");
    }
    session.execute("sheet.activate", json!({"sheet": 0})).expect("shown");
    let rows = json!([["Mã", "Tên", ""], ["1", "An", "x"], ["2", "An", "y"], ["1", "Bình", "z"], ["1", "An", "x"]]);
    session.execute("range.setValues", json!({"range": "A1:C5", "values": rows})).expect("values");
    session.execute("selection.set", json!({"range": "A1:C5"})).expect("selected");
    let mut app = crate::common::app(session);
    app.ui.language = Language::Vi;
    let mut h = crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1400.0, 850.0)), app, 16);
    h.state_mut().open_dialog(name, params);
    h.run_steps(6);
    h
}

fn click(h: &mut Harness, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn sheets(h: &Harness) -> Vec<String> {
    h.state().session.active().expect("a workbook").wb.sheets.iter().map(|s| s.name.clone()).collect()
}

fn order_after(params: Json, act: impl FnOnce(&mut Harness)) -> Vec<String> {
    let mut h = dialog("moveSheet", params);
    act(&mut h);
    h.run_steps(4);
    assert!(h.state().dialog.is_none(), "confirmed");
    sheets(&h)
}

/// The rows of the dialog's list, past the sheet tabs, which have the same names.
fn pick(h: &mut Harness, row: &str) {
    let window = h.ctx.memory(|m| m.area_rect(egui::Id::unique("dialog").with("moveSheet"))).expect("the dialog");
    h.get_all_by_label(row).find(|n| window.contains_rect(n.rect())).expect("a row").click();
    h.run_steps(4);
}

#[test]
fn a_sheet_moves_before_the_one_picked_or_to_the_end() {
    let before_the_last = |h: &mut Harness| {
        pick(h, "Ba");
        click(h, OK);
    };
    assert_eq!(order_after(json!({}), before_the_last), ["Hai", "Một", "Ba"]);
    assert_eq!(order_after(json!({"sheet": 2}), |h| click(h, OK)), ["Ba", "Một", "Hai"], "the first row is chosen at the start");
    let to_the_end = |h: &mut Harness| {
        pick(h, "(chuyển xuống cuối)");
        click(h, OK);
    };
    assert_eq!(order_after(json!({"sheet": 1}), to_the_end), ["Một", "Ba", "Hai"]);
    let a_copy = |h: &mut Harness| {
        pick(h, "Ba");
        click(h, "Tạo bản sao");
        click(h, OK);
    };
    assert_eq!(order_after(json!({}), a_copy), ["Một", "Hai", "Một (2)", "Ba"], "ticking Copy keeps the sheet picked");
}

#[test]
fn the_sheet_list_works_with_the_keyboard_alone() {
    let keys = |h: &mut Harness| {
        for key in [Key::ArrowDown, Key::ArrowDown, Key::ArrowDown, Key::ArrowUp, Key::Enter] {
            h.key_press(key);
            h.run_steps(2);
        }
    };
    assert_eq!(order_after(json!({}), keys), ["Hai", "Một", "Ba"]);
}

fn values(h: &Harness, range: &str) -> String {
    let doc = h.state().session.active().expect("a workbook");
    let range = gridcraft_engine::core::RangeRef::parse(range).expect("a range");
    gridcraft_engine::display::range_text(&doc.wb, 0, range).replace(['\t', '\n'], " ").trim().to_owned()
}

#[test]
fn duplicates_are_found_in_the_ticked_columns_and_counted() {
    let mut h = dialog("removeDuplicates", json!({}));
    click(&mut h, OK);
    assert_eq!(values(&h, "A2:C5"), "1 An x 2 An y 1 Bình z", "every column at first");
    h.get_by_label("Đã xóa 1 hàng trùng lặp, còn lại 3 hàng.");

    let mut h = dialog("removeDuplicates", json!({}));
    click(&mut h, "Bỏ chọn tất cả");
    h.get_by_label("Chọn ít nhất một cột.");
    click(&mut h, OK);
    assert!(h.state().dialog.is_some(), "no column to compare: OK waits");
    click(&mut h, "Tên");
    click(&mut h, OK);
    assert_eq!(values(&h, "A2:C5"), "1 An x 1 Bình z");
    h.get_by_label("Đã xóa 2 hàng trùng lặp, còn lại 2 hàng.");
}

#[test]
fn columns_are_named_by_their_headers_or_by_letter() {
    let mut h = dialog("removeDuplicates", json!({}));
    for label in ["Mã", "Tên", "Cột C"] {
        h.get_by_role_and_label(Role::CheckBox, label);
    }
    click(&mut h, "Dữ liệu có hàng tiêu đề");
    assert!(h.query_by_role_and_label(Role::CheckBox, "Mã").is_none());
    for label in ["Cột A", "Cột B", "Cột C"] {
        h.get_by_label(label);
    }
    click(&mut h, "Cột B");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.values["columnsText"].clone()), Some(json!("A,C")));
    h.state_mut().dialog.as_mut().expect("open").values.insert("range".into(), json!("A1:B5"));
    h.run_steps(3);
    assert!(h.query_by_label("Cột C").is_none(), "the list follows the range");
}

#[test]
fn a_names_scope_is_the_workbook_or_a_sheet_from_the_list() {
    let mut h = dialog("defineName", json!({"name": "Giá"}));
    h.get_by_role_and_label(Role::ComboBox, "Phạm vi:").click();
    h.run_steps(4);
    // The tab of that sheet has its name too; the list is drawn over it.
    h.get_all_by_label("Hai").last().expect("in the list").click();
    h.run_steps(4);
    click(&mut h, OK);
    let scope = |h: &Harness| h.state().session.active().expect("a workbook").wb.names.iter().find(|n| n.name == "Giá").map(|n| n.scope);
    assert_eq!(scope(&h), Some(Some(1)));

    let mut h = dialog("defineName", json!({"name": "Giá"}));
    click(&mut h, OK);
    assert_eq!(scope(&h), Some(None), "the workbook unless a sheet is picked");
}
