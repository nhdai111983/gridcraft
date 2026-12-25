//! NexusOffice: dialogs line up. Fields under one another share both edges, a label is on its
//! field's centre line, contents keep clear of the window's edge, and the button row is Cancel
//! then OK at the bottom right. In Vietnamese, whose labels are longer and carry accents.

use egui::Rect;
use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use gridcraft_ui_egui::SheetApp;
use gridcraft_ui_egui::i18n::Language;
use serde_json::{Value as Json, json};

type Harness = egui_kittest::Harness<'static, SheetApp>;

/// (The bundled faces lack some Vietnamese letters without the optional fonts; only places are
/// measured here.)
fn harness() -> Harness {
    let mut app = crate::common::app(crate::support::blank_session());
    app.ui.language = Language::Vi;
    app.wps = true;
    app.embedded = true;
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1400.0, 850.0)), app, 16)
}

fn dialog(name: &str, params: Json) -> Harness {
    let mut h = harness();
    h.state_mut().open_dialog(name, params);
    h.run_steps(6);
    h
}

fn window(h: &Harness, name: &str) -> Rect {
    h.ctx.memory(|m| m.area_rect(egui::Id::unique("dialog").with(name))).expect("the dialog's window")
}

/// The one-line text fields inside `within`, from the top.
fn fields(h: &Harness, within: Rect) -> Vec<Rect> {
    let mut v: Vec<Rect> = h.get_all_by_role(Role::TextInput).map(|n| n.rect()).filter(|r| within.contains_rect(*r)).collect();
    v.sort_by(|a, b| a.top().total_cmp(&b.top()));
    v
}

fn assert_one_column(fields: &[Rect], count: usize) {
    assert_eq!(fields.len(), count, "{fields:?}");
    for f in fields {
        assert!((f.left() - fields[0].left()).abs() < 0.5 && (f.right() - fields[0].right()).abs() < 0.5, "edges differ: {fields:?}");
        assert!((24.0..40.0).contains(&f.height()), "a one-line field: {f:?}");
    }
}

/// How far `group` is from the middle of `window`.
fn off_middle(window: Rect, group: Rect) -> f32 {
    (group.center().x - window.center().x).abs()
}

/// OK and Cancel: one group in the middle, OK first, clear of the bottom edge.
fn assert_buttons(h: &Harness, window: Rect) {
    let (ok, cancel) = (h.get_by_label("   OK   ").rect(), h.get_by_label(" Hủy ").rect());
    assert!(ok.right() < cancel.left() && (cancel.center().y - ok.center().y).abs() < 0.5, "OK, then Cancel: {ok:?} {cancel:?}");
    for b in [ok, cancel] {
        assert!(b.width() >= 72.0, "{b:?}");
    }
    assert!(off_middle(window, ok.union(cancel)) <= 1.5, "{ok:?} {cancel:?} in {window:?}");
    let gap = window.bottom() - ok.bottom();
    assert!((12.0..20.0).contains(&gap), "OK is {gap} from the edge of {window:?}");
}

#[test]
fn find_and_replace_has_one_column_of_fields() {
    let h = dialog("find", json!({"replace": true}));
    let w = window(&h, "find");
    let f = fields(&h, w);
    assert_one_column(&f, 2);
    assert!(w.right() - f[0].right() < 20.0, "the fields fill the dialog");
    for (label, field) in ["Tìm gì:", "Thay bằng:"].iter().zip(&f) {
        let y = capitals_centre(&h, label, w);
        assert!((y - field.center().y).abs() <= 1.0, "{label} is painted at {y}, its field at {}", field.center().y);
    }
    // The row ends with Close, so the row as a whole stands in the middle.
    let (next, last, close) = (h.get_by_label("Tìm tiếp").rect(), h.get_by_label("Thay tất cả").rect(), h.get_by_label("Đóng").rect());
    assert!(
        next.right() < last.left() && last.right() < close.left() && off_middle(w, next.union(close)) <= 1.5,
        "the buttons, the main one first and Close last: {next:?} {last:?} {close:?} in {w:?}"
    );
}

#[test]
fn the_find_field_stays_in_place_from_tab_to_tab() {
    let at = |replace: bool| {
        let h = dialog("find", json!({"replace": replace}));
        fields(&h, window(&h, "find"))[0].x_range()
    };
    assert_eq!(at(false), at(true));
}

#[test]
fn a_link_has_three_equal_one_line_fields() {
    let h = dialog("insertLink", json!({}));
    let w = window(&h, "insertLink");
    let f = fields(&h, w);
    assert_one_column(&f, 3);
    assert!((12.0..20.0).contains(&(w.right() - f[0].right())) && (12.0..20.0).contains(&(f[0].left() - w.left())), "{f:?} in {w:?}");
    assert_buttons(&h, w);
}

#[test]
fn number_formats_are_a_list_with_the_current_one_chosen() {
    let mut h = dialog("formatCells", json!({"tab": "Number"}));
    assert_eq!(fields(&h, window(&h, "formatCells")).len(), 1, "the code being typed is the only field");
    let row = h.get_by_label("#.##0,00");
    assert!(row.rect().height() >= 24.0, "{:?}", row.rect());
    let on = |n: &egui_kittest::Node<'_>| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True);
    assert!(!on(&row));
    row.click();
    h.run_steps(3);
    let chosen = h.get_all_by_label("#.##0,00").any(|n| on(&n));
    assert!(chosen, "the code picked is marked in the list");
    let w = window(&h, "formatCells");
    assert_buttons(&h, w);
}

#[test]
fn name_manager_closes_from_its_bottom_and_its_titles_stand_apart() {
    let h = dialog("nameManager", json!({}));
    let w = window(&h, "nameManager");
    let close = h.get_by_label(" Đóng ").rect();
    assert!(off_middle(w, close) <= 1.5 && (12.0..20.0).contains(&(w.bottom() - close.bottom())), "{close:?} in {w:?}");
    let titles: Vec<Rect> = ["Tên", "Giá trị", "Tham chiếu tới", "Phạm vi"].iter().map(|t| h.get_by_label(t).rect()).collect();
    for pair in titles.windows(2) {
        assert!(pair[1].left() - pair[0].right() >= 12.0, "{pair:?}");
    }
}

#[test]
fn sort_keeps_its_contents_off_the_edges() {
    let h = dialog("sort", json!({}));
    let w = window(&h, "sort");
    let headers = h.get_by_label("Danh sách có hàng tiêu đề").rect();
    let by = h.get_by_label("Sắp xếp theo").rect();
    assert!(w.right() - headers.right() >= 12.0 && by.left() - w.left() >= 12.0, "{headers:?} and {by:?} in {w:?}");
    assert_buttons(&h, w);
}

/// The middle of `text`'s capitals, where the frame painted it inside `within`.
fn capitals_centre(h: &Harness, text: &str, within: Rect) -> f32 {
    let shape = h
        .output()
        .shapes
        .iter()
        .find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text && within.contains(t.pos) => Some(t.clone()),
            _ => None,
        })
        .unwrap_or_else(|| panic!("`{text}` is not painted in {within:?}"));
    let row = &shape.galley.rows[0];
    let first = row.glyphs[0];
    let top = shape.pos.y + row.pos.y + first.pos.y + first.uv_rect.offset.y;
    top + first.uv_rect.size.y / 2.0
}

#[test]
fn ribbon_boxes_and_labels_are_centred_in_their_row() {
    let h = harness();
    // The font name of a new workbook, and General.
    let font = h.state().session.active().unwrap().wb.styles.get(Default::default()).font.name.clone();
    let mut centres = Vec::new();
    for text in [font.as_str(), "Chung", "Gộp và căn giữa"] {
        let r = h.get_by_label(text).rect();
        let c = capitals_centre(&h, text, r);
        assert!((c - r.center().y).abs() <= 1.0, "`{text}` is centred at {c} in {r:?}");
        centres.push(r.center().y);
    }
    assert!((centres[0] - centres[1]).abs() < 0.5, "the two boxes share a centre line");
    let bold = h.get_all_by_role(Role::Button).map(|n| n.rect()).filter(|r| (r.center().y - centres[2]).abs() < 4.0);
    for r in bold {
        assert!((r.center().y - centres[2]).abs() <= 0.5, "{r:?} is off the second row's centre {}", centres[2]);
    }
}

#[test]
fn sheet_options_titles_stand_over_their_own_boxes() {
    let mut h = harness();
    h.state_mut().ui.ribbon_tab = "Page Layout".into();
    h.run_steps(16);
    let boxes =
        |label: &str| -> Vec<Rect> { h.get_all_by_label(label).filter(|n| n.accesskit_node().role() == Role::CheckBox).map(|n| n.rect()).collect() };
    let (view, print) = (boxes("Xem"), boxes("In"));
    assert_eq!((view.len(), print.len()), (2, 2));
    for (i, title) in ["Đường lưới", "Tiêu đề hàng/cột"].iter().enumerate() {
        let r = h.get_by_label(title).rect();
        assert!((r.left() - view[i].left()).abs() <= 1.0 && r.bottom() <= view[i].top() + 1.0, "{title} at {r:?}, its box at {:?}", view[i]);
        assert!((view[i].center().y - print[i].center().y).abs() < 0.5, "one row of boxes");
    }
    assert!(view[1].left() - print[0].right() >= 12.0, "the pairs stand apart: {print:?} {view:?}");
}
