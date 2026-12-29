//! NexusOffice: Consolidate: ranges picked on their sheets, added to a list, made into one.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::core::RangeRef;
use gridcraft_ui_egui::SheetApp;
use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

/// Two branches' quarters on two sheets, the third sheet shown at B2 with the dialog open.
fn harness() -> Harness {
    let mut session = crate::support::blank_session();
    let sheets = [
        ("Bắc", json!([["", "Q1", "Q2"], ["Táo", 10, 20], ["Lê", 5, 6]])),
        ("Nam", json!([["", "Q2", "Q3"], ["Lê", 1, 2], ["Mận", 7, 8]])),
        ("Tổng hợp", json!([])),
    ];
    for (i, (name, values)) in sheets.iter().enumerate() {
        if i > 0 {
            session.execute("home.insertSheet", json!({})).expect("a sheet");
        }
        session.execute("sheet.rename", json!({"name": name})).expect("renamed");
        if i < 2 {
            session.execute("range.setValues", json!({"range": "A1:C3", "values": values})).expect("values");
        }
    }
    session.execute("selection.set", json!({"cell": "B2"})).expect("selected");
    let mut app = crate::common::app(session);
    app.ui.language = Language::Vi;
    app.wps = true;
    app.embedded = true;
    let mut h = crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1400.0, 850.0)), app, 16);
    h.state_mut().open_dialog("consolidate", json!({}));
    h.run_steps(6);
    h
}

fn click(h: &mut Harness, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run_steps(5);
}

/// Picks `range` on `sheet` into the reference box and adds it.
fn add(h: &mut Harness, sheet: &str, range: &str) {
    h.get_by_role_and_label(Role::TextInput, "Tham chiếu:").focus();
    h.run_steps(3);
    h.state_mut().run("sheet.activate", json!({"sheet": sheet})).expect("shown");
    h.run_steps(3);
    h.state_mut().run("selection.set", json!({"range": range})).expect("selected");
    h.run_steps(3);
    click(h, Role::Button, "Thêm vào danh sách");
}

fn text(h: &Harness, range: &str) -> String {
    let doc = h.state().session.active().expect("a workbook");
    let sheet = doc.wb.sheet_index("Tổng hợp").expect("the sheet");
    gridcraft_engine::display::range_text(&doc.wb, sheet, RangeRef::parse(range).expect("a range")).replace('\t', "|").trim_end().replace('\n', "/")
}

#[test]
fn ranges_of_two_sheets_become_one_table_by_their_labels() {
    let mut h = harness();
    add(&mut h, "Bắc", "A1:C3");
    add(&mut h, "Nam", "A1:C3");
    click(&mut h, Role::CheckBox, "Hàng trên cùng");
    click(&mut h, Role::CheckBox, "Cột bên trái");
    click(&mut h, Role::Button, "   OK   ");
    assert!(h.state().dialog.is_none(), "{:?}", h.state().message);
    assert_eq!(text(&h, "B2:E5"), "|Q1|Q2|Q3/Táo|10|20|/Lê|5|7|2/Mận||7|8", "at the cell that was active");
    h.state_mut().run("edit.undo", json!({})).expect("undone");
    assert_eq!(text(&h, "B2:E5").replace(['|', '/'], ""), "", "one undo step");
}

#[test]
fn the_result_goes_where_its_box_says_and_what_it_replaces_is_told_first() {
    let mut h = harness();
    let set = json!({"range": "D5:E6", "values": [["cũ", 1], ["", 2]]});
    h.state_mut().run("range.setValues", set).expect("values");
    add(&mut h, "Bắc", "A1:C3");
    click(&mut h, Role::CheckBox, "Hàng trên cùng");
    click(&mut h, Role::CheckBox, "Cột bên trái");
    assert!(h.query_by_label_contains("Sẽ ghi đè").is_none(), "nothing at B2:D4");
    h.get_by_role_and_label(Role::TextInput, "Đặt kết quả tại:").focus();
    h.run_steps(3);
    h.state_mut().run("selection.set", json!({"range": "D5"})).expect("selected");
    h.run_steps(4);
    // The list is still there, and the corner, which nothing is written to, doesn't count.
    h.get_by_label("Sẽ ghi đè 2 ô đang có dữ liệu.");
    click(&mut h, Role::Button, "   OK   ");
    assert!(h.state().dialog.is_none(), "{:?}", h.state().message);
    assert_eq!(text(&h, "D5:F7"), "cũ|Q1|Q2/Táo|10|20/Lê|5|6");
    h.state_mut().run("edit.undo", json!({})).expect("undone");
    assert_eq!(text(&h, "D5:E6"), "cũ|1/|2");
}

/// OK also adds a range left in the box: when that makes the result reach filled cells, the
/// window says so before anything is written.
#[test]
fn a_range_added_by_ok_cannot_replace_cells_unannounced() {
    let mut h = harness();
    h.state_mut().run("range.setValues", json!({"range": "B4", "values": [["cũ"]]})).expect("values");
    add(&mut h, "Bắc", "B2:B3");
    h.state_mut().dialog.as_mut().expect("open").values.insert("reference".into(), json!("Nam!B1:B3"));
    h.run_steps(2);
    click(&mut h, Role::Button, "   OK   ");
    assert_eq!(text(&h, "B4"), "cũ");
    h.get_by_label("Sẽ ghi đè 1 ô đang có dữ liệu.");
    click(&mut h, Role::Button, "   OK   ");
    assert!(h.state().dialog.is_none(), "{:?}", h.state().message);
    assert_eq!(text(&h, "B4"), "7");
}

#[test]
fn what_cannot_be_consolidated_is_named() {
    let mut h = harness();
    click(&mut h, Role::Button, "   OK   ");
    h.get_by_label("Hãy thêm ít nhất một vùng.");
    add(&mut h, "Bắc", "A1:C3");
    add(&mut h, "Bắc", "C3:D9");
    h.get_by_label("'Bắc!$C$3:$D$9' đè lên 'Bắc!$A$1:$C$3' đã có trong danh sách.");
    h.state_mut().dialog.as_mut().expect("open").values.insert("reference".into(), json!("abc"));
    h.run_steps(2);
    click(&mut h, Role::Button, "   OK   ");
    h.get_by_label("'abc' không phải là một vùng ô.");
    // The result, from B2, over a range it reads.
    h.state_mut().dialog.as_mut().expect("open").values.insert("reference".into(), json!(""));
    add(&mut h, "Tổng hợp", "C3:C4");
    click(&mut h, Role::Button, "   OK   ");
    h.get_by_label_contains("Kết quả sẽ đè lên ''Tổng hợp'!$C$3:$C$4'");
    assert!(h.state().dialog.is_some());
    // Taken off the list, the rest runs.
    click(&mut h, Role::Button, "Xóa bỏ");
    click(&mut h, Role::Button, "   OK   ");
    assert!(h.state().dialog.is_none(), "{:?}", h.state().message);
}
