//! NexusOffice: the sheet and its command strip at a glance: 100% is the real size, groups that
//! don't fit fold into a button of their own, no two commands of a tab share a picture, and check
//! boxes side by side stand apart.

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use gridcraft_engine::core::CellRef;
use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

type Harness = crate::common::Harness;

/// A Vietnamese window with the compact strip, `size` large, on `session`. The test faces lack some
/// Vietnamese letters without the optional fonts; the tests read names and places.
fn compact(session: gridcraft_engine::Session, size: (f32, f32)) -> Harness {
    let mut app = crate::common::app(session);
    app.ui.language = Language::Vi;
    app.wps = true;
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(size.0, size.1)), app, 30)
}

fn open_tab(h: &mut Harness, tab: &str) {
    h.state_mut().ui.ribbon_tab = tab.into();
    // The first look at a tab settles its stacks' rows over a few frames.
    h.run_steps(30);
}

fn button(h: &Harness, name: &str) -> egui::Rect {
    h.get_by_role_and_label(Role::Button, name).rect()
}

fn has_button(h: &Harness, name: &str) -> bool {
    h.query_all_by_role_and_label(Role::Button, name).next().is_some()
}

/// At 100% one unit of the sheet (a pixel at 96 dpi) is one point on the screen: a cell is as
/// tall and its text as large as the file says. The headings keep their size and fit their bar.
#[test]
fn a_sheet_at_100_percent_is_drawn_at_its_real_size() {
    let mut s = crate::support::blank_session();
    s.execute("cell.set", json!({"cell": "B2", "input": "Nexus"})).unwrap();
    let h = crate::common::harness_with(crate::common::builder().with_size(egui::vec2(1200.0, 800.0)), crate::common::app(s), 4);
    let doc = h.state().session.active().unwrap();
    let sheet = doc.wb.active().unwrap();
    let cells = h.state().grid.cells_rect.unwrap();
    let geo = gridcraft_ui_egui::grid::Geo::new(sheet, h.state().grid.rect.unwrap(), egui::Vec2::ZERO);
    let b2 = CellRef::parse("B2").unwrap();
    assert!((geo.cell_rect(sheet, b2).height() - sheet.row_height(1)).abs() < 0.01, "a row is as tall as its height says");
    assert!((geo.cell_rect(sheet, b2).width() - sheet.col_width(1)).abs() < 0.01, "a column is as wide as its width says");
    let size_of = |text: &str, inside: bool| {
        h.output().shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text && cells.contains(t.pos) == inside => {
                t.galley.job.sections.first().map(|section| (section.format.font_id.size, t.galley.size().y))
            }
            _ => None,
        })
    };
    let points = doc.wb.styles.get(sheet.style_id(b2)).font.size;
    let (cell, _) = size_of("Nexus", true).expect("the cell's text is painted");
    assert!((cell - points * 96.0 / 72.0).abs() < 0.01, "{points} pt text is painted at {cell} px");
    let (heading, height) = size_of("B", false).expect("the column's heading is painted");
    assert!(heading <= cell && height <= gridcraft_ui_egui::grid::COL_HEADER_H, "the heading ({heading} px) fits its bar");
}
