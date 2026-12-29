//! NexusOffice: Page Setup is one window with four tabs. A header is written with named fields
//! from buttons, never with codes, and OK changes only what the person changed.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::model::{Orientation, PrintSettings};
use gridcraft_ui_egui::SheetApp;
use gridcraft_ui_egui::i18n::Language;
use serde_json::{Value as Json, json};

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn harness() -> Harness {
    let mut app = crate::common::app(crate::support::blank_session());
    app.run("cell.set", json!({"cell": "B3", "input": "1"})).expect("a cell to print");
    app.ui.language = Language::Vi;
    app.wps = true;
    app.embedded = true;
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1400.0, 850.0)), app, 16)
}

fn open(h: &mut Harness, name: &str, params: Json) {
    h.state_mut().open_dialog(name, params);
    h.run_steps(6);
}

fn click(h: &mut Harness, role: Role, label: &str) {
    h.get_by_role_and_label(role, label).click();
    h.run_steps(4);
}

fn ok(h: &mut Harness) {
    click(h, Role::Button, "   OK   ");
    assert!(h.state().dialog.is_none(), "{:?}", h.state().message);
}

fn print(h: &Harness) -> PrintSettings {
    h.state().session.active().and_then(|d| d.wb.active()).expect("a sheet").print.clone()
}

#[test]
fn header_fields_go_in_at_the_caret_and_show_in_the_preview() {
    let mut h = harness();
    open(&mut h, "headerFooter", json!({}));
    let field = |h: &mut Harness, name: &str| {
        h.get_by_role_and_label(Role::TextInput, name).focus();
        h.run_steps(2);
    };
    field(&mut h, "Đầu trang: Phải");
    h.get_by_role_and_label(Role::TextInput, "Đầu trang: Phải").type_text("Trang /");
    h.run_steps(3);
    h.key_press(egui::Key::ArrowLeft);
    h.run_steps(2);
    click(&mut h, Role::Button, "Số trang");
    h.key_press(egui::Key::End);
    h.run_steps(2);
    click(&mut h, Role::Button, "Tổng số trang");
    let shown = h.get_by_role_and_label(Role::TextInput, "Đầu trang: Phải").value();
    assert_eq!(shown.as_deref(), Some("Trang [Số trang]/[Tổng số trang]"));
    field(&mut h, "Chân trang: Trái");
    click(&mut h, Role::Button, "Tên trang tính");
    h.get_by_label("Xem trước: Trang 1/1 · Sheet1");
    ok(&mut h);
    let print = print(&h);
    assert_eq!((print.header.as_str(), print.footer.as_str()), ("&RTrang &P/&N", "&L&A"));
}

#[test]
fn the_four_tabs_are_confirmed_as_one_undo_step() {
    let mut h = harness();
    let before = print(&h);
    open(&mut h, "pageSetup", json!({}));
    click(&mut h, Role::CheckBox, "Theo chiều ngang");
    click(&mut h, Role::Button, "Trang");
    click(&mut h, Role::RadioButton, "Ngang");
    click(&mut h, Role::RadioButton, "Thu vừa:");
    click(&mut h, Role::Button, "Trang tính");
    click(&mut h, Role::CheckBox, "Đường lưới");
    ok(&mut h);
    let after = print(&h);
    assert_eq!((after.orientation, after.fit_to), (Orientation::Landscape, Some((1, 1))));
    assert!(after.center_h && after.gridlines && !after.center_v && !after.headings);
    h.state_mut().run("edit.undo", json!({})).expect("undone");
    assert_eq!(print(&h), before);
}

fn window(h: &Harness) -> egui::Rect {
    h.ctx.memory(|m| m.area_rect(egui::Id::unique("dialog").with("pageSetup"))).expect("the window")
}

fn drag_title(h: &mut Harness, by: egui::Vec2) {
    let from = window(h).center_top() + egui::vec2(0.0, 10.0);
    let press = |pos, pressed| egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE };
    let to = from + by;
    for event in [egui::Event::PointerMoved(from), press(from, true), egui::Event::PointerMoved(to), press(to, false)] {
        h.input_mut().events.push(event);
        h.run_steps(2);
    }
}

#[test]
fn the_window_and_its_tabs_stay_in_place_from_tab_to_tab() {
    for size in [egui::vec2(1366.0, 768.0), egui::vec2(1366.0, 500.0)] {
        let mut h = harness();
        h.set_size(size);
        open(&mut h, "pageSetup", json!({}));
        for moved in [false, true] {
            if moved {
                let before = window(&h);
                drag_title(&mut h, egui::vec2(150.0, 20.0));
                assert_ne!(window(&h).min, before.min, "dragged");
            }
            let place = window(&h);
            assert!(place.top() >= 0.0 && place.bottom() <= size.y, "{place:?} in {size:?}");
            for tab in ["Trang", "Lề", "Đầu/Chân trang", "Trang tính"] {
                let button = h.get_by_role_and_label(Role::Button, tab).rect();
                click(&mut h, Role::Button, tab);
                h.run_steps(6);
                let same = |a: egui::Rect, b: egui::Rect| (a.min - b.min).length() < 1.0 && (a.max - b.max).length() < 1.0;
                assert!(same(window(&h), place), "{:?}, was {place:?}: {tab}, {size:?}, moved: {moved}", window(&h));
                assert!(same(h.get_by_role_and_label(Role::Button, tab).rect(), button), "{tab}");
            }
        }
    }
}

#[test]
fn what_nobody_touched_stays_as_the_file_has_it() {
    let mut h = harness();
    let odd = json!({"header": "Giữa&L&\"Arial,Bold\"&14Trái", "footer": "&P+1"});
    h.state_mut().run("pageLayout.headerFooter", odd).expect("set");
    // A paper this window has no name for.
    h.state_mut().run("pageLayout.size", json!({"paper": "Khổ riêng"})).expect("set");
    let before = print(&h);
    open(&mut h, "pageSetup", json!({"tab": "Page"}));
    for tab in ["Lề", "Đầu/Chân trang", "Trang tính", "Trang"] {
        click(&mut h, Role::Button, tab);
    }
    ok(&mut h);
    assert_eq!(print(&h), before);
}
