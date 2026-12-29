//! NexusOffice: every box that takes a range takes it from the sheet, Allow Edit Ranges is a
//! list, and Pictures asks with the system's file dialog.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use gridcraft_ui_egui::file_dialogs::{FileDialogAnswer, FileDialogRequest};
use gridcraft_ui_egui::i18n::Language;
use gridcraft_ui_egui::{Services, SheetApp};
use serde_json::{Value as Json, json};
use std::sync::{Arc, Mutex, mpsc};

type Harness = egui_kittest::Harness<'static, SheetApp>;
type Asked = Arc<Mutex<Vec<(FileDialogRequest, mpsc::Sender<FileDialogAnswer>)>>>;

fn harness() -> Harness {
    let mut session = crate::support::blank_session();
    let rows = json!([["Tên", "Số"], ["An", 1], ["Bình", 2], ["An", 3]]);
    session.execute("range.setValues", json!({"range": "A1:B4", "values": rows})).expect("values");
    session.execute("selection.set", json!({"range": "A1:B4"})).expect("selected");
    let mut app = crate::common::app(session);
    app.ui.language = Language::Vi;
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1400.0, 850.0)), app, 16)
}

fn open(h: &mut Harness, name: &str, params: Json) {
    h.state_mut().open_dialog(name, params);
    h.run_steps(6);
}

fn click(h: &mut Harness, label: &str) {
    h.get_by_role_and_label(Role::Button, label).click();
    h.run_steps(5);
}

fn set(h: &Harness, key: &str) -> Json {
    h.state().dialog.as_ref().expect("open").values.get(key).cloned().unwrap_or(Json::Null)
}

/// Writes in the box labelled `label` by selecting `range` on the sheet.
fn pick(h: &mut Harness, label: &str, range: &str) {
    h.get_by_role_and_label(Role::TextInput, label).focus();
    h.run_steps(3);
    h.state_mut().run("selection.set", json!({"range": range})).expect("selected");
    h.run_steps(3);
}

#[test]
fn a_selection_on_the_sheet_fills_each_range_box() {
    let vi = Language::Vi;
    let cases = [
        ("advancedFilter", json!({"action": "copy"}), "List range:", "range", "$D$2:$E$5"),
        ("advancedFilter", json!({"action": "copy"}), "Criteria range (optional):", "criteria", "$D$2:$E$5"),
        ("advancedFilter", json!({"action": "copy"}), "Copy to:", "copyTo", "$D$2:$E$5"),
        ("sparkline", json!({"type": "line"}), "Location Range:", "location", "$D$2:$E$5"),
        ("defineName", json!({}), "Refers to:", "refersTo", "=Sheet1!$D$2:$E$5"),
        ("dataValidation", json!({}), "Source:", "formula1", "=$D$2:$E$5"),
        ("editRange", json!({}), "Refers to cells:", "range", "$D$2:$E$5"),
    ];
    for (name, params, label, key, written) in cases {
        let mut h = harness();
        open(&mut h, name, params);
        pick(&mut h, vi.tr(label), "D2:E5");
        assert_eq!(set(&h, key), json!(written), "{name}: {label}");
    }
}

#[test]
fn a_form_opens_ready_to_type_in_its_first_field() {
    for (name, params, key) in [("defineName", json!({}), "name"), ("insertLink", json!({}), "text"), ("editRange", json!({}), "title")] {
        let mut h = harness();
        open(&mut h, name, params);
        h.input_mut().events.push(egui::Event::Text("Giá".into()));
        h.run_steps(3);
        assert_eq!(set(&h, key), json!("Giá"), "{name}");
    }
}

/// Picking moves the selection; the command still runs on the cells the dialog was opened for.
#[test]
fn a_picked_list_source_validates_the_cells_that_were_selected() {
    let mut h = harness();
    h.state_mut().run("selection.set", json!({"range": "F1:F3"})).expect("selected");
    open(&mut h, "dataValidation", json!({}));
    pick(&mut h, Language::Vi.tr("Source:"), "A2:A4");
    click(&mut h, "   OK   ");
    assert!(h.state().dialog.is_none(), "{:?}", h.state().message);
    let doc = h.state().session.active().expect("a workbook");
    let rules = &doc.wb.active().expect("a sheet").validations;
    assert_eq!(rules.len(), 1);
    assert_eq!(rules[0].ranges.iter().map(|r| r.a1()).collect::<Vec<_>>(), ["F1:F3"]);
    assert!(rules[0].f1.contains("$A$2:$A$4"), "{}", rules[0].f1);
}

fn ranges(h: &Harness) -> Vec<(String, String)> {
    let sheet = h.state().session.active().and_then(|d| d.wb.active()).expect("a sheet");
    let cells = |r: &[gridcraft_engine::core::RangeRef]| r.iter().map(|r| r.a1()).collect::<Vec<_>>().join(",");
    sheet.edit_ranges.iter().map(|r| (r.title.clone(), cells(&r.ranges))).collect()
}

#[test]
fn edit_ranges_are_added_changed_and_deleted_from_the_list() {
    let mut h = harness();
    open(&mut h, "allowEditRanges", json!({}));
    assert!(h.query_by_label("Tiêu đề:").is_none(), "no fields beside the list");
    click(&mut h, "Mới…");
    click(&mut h, "   OK   ");
    assert_eq!(ranges(&h), [("Vùng1".to_owned(), "A1:B4".to_owned())]);
    // Back on the list, with the new range in it.
    click(&mut h, "Vùng1: A1:B4");
    click(&mut h, "Sửa…");
    assert!(h.query_by_label("Bỏ mật khẩu").is_none(), "there is no password to remove");
    pick(&mut h, "Tham chiếu tới ô:", "D2:E5");
    click(&mut h, "   OK   ");
    assert_eq!(ranges(&h), [("Vùng1".to_owned(), "D2:E5".to_owned())]);
    // The ribbon under the dialog has a Delete too.
    h.get_all_by_role_and_label(Role::Button, "Xóa").last().expect("the list's button").click();
    h.run_steps(5);
    assert!(ranges(&h).is_empty());
    h.get_by_label("Chưa có vùng nào.");
    assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("allowEditRanges"));
}

fn picture(name: &str) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("nexus-{name}-{}.png", std::process::id()));
    let pixel = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    std::fs::write(&path, gridcraft_engine::io::base64_decode(pixel).expect("a picture")).expect("written");
    path
}

#[test]
fn the_pictures_menu_opens_the_systems_file_dialog() {
    let path = picture("menu");
    let chosen = path.to_string_lossy().into_owned();
    let mut h = harness();
    h.state_mut().wps = true;
    h.state_mut().services = Services { pick_picture: Some(Box::new(move || Some(chosen.clone()))), ..Default::default() };
    h.state_mut().ui.ribbon_tab = "Insert".into();
    h.run_steps(6);
    click(&mut h, "Ảnh");
    click(&mut h, Language::Vi.tr("Place over Cells"));
    assert!(h.state().dialog.is_none(), "no path box");
    let images = &h.state().session.active().and_then(|d| d.wb.active()).expect("a sheet").images;
    assert_eq!(images.len(), 1, "{:?}", h.state().message);
    std::fs::remove_file(path).expect("removed");
}

#[test]
fn a_picture_goes_where_it_was_asked_for_once_the_file_dialog_answers() {
    let path = picture("later");
    let answers = Asked::default();
    let asked = answers.clone();
    let mut h = harness();
    h.state_mut().services = Services {
        file_dialog: Some(Box::new(move |request| {
            let (tx, rx) = mpsc::channel();
            asked.lock().expect("one thread").push((request, tx));
            rx
        })),
        ..Default::default()
    };
    h.state_mut().run("selection.set", json!({"cell": "D3"})).expect("selected");
    // The command as a menu or key tip runs it, with nothing given.
    h.state_mut().run("insert.picture", json!({"placement": "cell"})).expect("asked");
    h.run_steps(3);
    assert!(h.state().dialog.is_none(), "no path box");
    h.state_mut().run("selection.set", json!({"cell": "A1"})).expect("moved meanwhile");
    let (request, answer) = answers.lock().expect("one thread").pop().expect("the file dialog");
    assert_eq!(request, FileDialogRequest::Open { purpose: "picture".into() });
    answer.send(Ok(Some(path.to_string_lossy().into_owned()))).expect("listening");
    h.run_steps(3);
    let sheet = h.state().session.active().and_then(|d| d.wb.active()).expect("a sheet");
    assert_eq!(sheet.cell_pictures.keys().map(|c| c.a1()).collect::<Vec<_>>(), ["D3"], "{:?}", h.state().message);
    std::fs::remove_file(path).expect("removed");
}
