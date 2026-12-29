//! NexusOffice: File › Home and New, laid out as in the other Nexus apps.

use egui::accesskit::Role;
use egui::{Rect, vec2};
use egui_kittest::kittest::Queryable;
use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

use crate::common::Harness;

fn harness(language: Language, page: &str, w: f32, h: f32) -> Harness {
    let mut app = crate::common::app(crate::support::blank_session());
    app.ui.language = language;
    app.ui.recent = (1..=9).map(|i| format!("/home/me/So {i}.xlsx")).collect();
    let mut h = crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(vec2(w, h)), app, 3);
    h.state_mut().run("ui.backstage", json!({"page": page})).unwrap();
    h.run_steps(4);
    h
}

fn button(h: &Harness, label: &str) -> Option<Rect> {
    h.query_all_by_role_and_label(Role::Button, label).map(|n| n.rect()).next()
}

fn names() -> Vec<&'static str> {
    gridcraft_engine::nexus_templates_vi::CATALOG.iter().map(|t| t.name).collect()
}

/// One row of tiles, blank first, the rest ready-made ones; the recent workbooks follow in sight.
#[test]
fn home_shows_one_row_of_tiles_and_the_recent_workbooks_in_sight() {
    for (w, height) in [(900.0, 700.0), (1100.0, 700.0), (1366.0, 726.0), (1920.0, 1000.0)] {
        let h = harness(Language::Vi, "home", w, height);
        let blank = button(&h, "Sổ làm việc trống").unwrap();
        let tiles: Vec<Rect> = names().iter().filter_map(|n| button(&h, n)).collect();
        assert!(tiles.len() >= 2, "{w}: {tiles:?}");
        for t in &tiles {
            assert!((t.top() - blank.top()).abs() < 0.5 && t.left() > blank.left() && t.right() <= w - 32.0, "{w}: {t:?}, {blank:?}");
        }
        assert!(tiles.len() < names().len(), "{w}: the rest are on New");
        for i in 1..=3 {
            let recent = button(&h, &format!("So {i}.xlsx")).unwrap();
            assert!(recent.top() > blank.bottom() && recent.bottom() < height, "{w}: {recent:?} in sight");
        }
    }
}

#[test]
fn see_all_opens_new_with_every_template_under_its_group() {
    let mut h = harness(Language::Vi, "home", 1366.0, 1400.0);
    h.get_by_role_and_label(Role::Button, "Xem tất cả mẫu ›").click();
    h.run_steps(4);
    assert_eq!(h.state().backstage.as_ref().unwrap().page.id(), "new");
    for t in gridcraft_engine::nexus_templates_vi::CATALOG {
        let (tile, group) = (button(&h, t.name).unwrap(), h.get_by_role_and_label(Role::Label, t.group).rect());
        assert!(tile.top() > group.top(), "{} under {}", t.name, t.group);
    }
}

/// The side bar's order, and its foot; no row says something that isn't there.
#[test]
fn the_side_bar_has_the_nexus_order() {
    let h = harness(Language::Vi, "home", 1366.0, 726.0);
    let order = ["Quay lại", "Trang chủ", "Mới", "Mở", "Thông tin", "Lưu", "Lưu thành", "In", "Xuất", "Đóng", "Tùy chọn", "Giới thiệu"];
    let rows: Vec<Rect> = order.iter().map(|l| button(&h, l).unwrap_or_else(|| panic!("no {l}"))).collect();
    for (pair, names) in rows.windows(2).zip(order.windows(2)) {
        assert!(pair[0].bottom() <= pair[1].top() + 0.5, "{names:?}");
    }
    assert!(rows.iter().all(|r| r.width() <= 200.0 && (r.height() - rows[0].height()).abs() < 0.1));
    assert!(726.0 - rows[11].bottom() < 30.0, "Giới thiệu is at the foot");
    assert!(h.query_by_label("Tài khoản").is_none());
}

/// Tab reaches the tiles and Enter opens one.
#[test]
fn a_tile_opens_from_the_keyboard() {
    let mut h = harness(Language::Vi, "home", 1366.0, 726.0);
    for _ in 0..40 {
        h.key_press(egui::Key::Tab);
        h.run_steps(1);
        if h.get_by_role_and_label(Role::Button, "Bảng lương").is_focused() {
            break;
        }
    }
    assert!(h.get_by_role_and_label(Role::Button, "Bảng lương").is_focused());
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(h.state().backstage.is_none());
    assert_eq!(h.state().session.active().unwrap().wb.sheets[0].name, "Bảng lương");
}
