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

/// At 1600 points Home keeps its Editing group on the strip, commands and all.
#[test]
fn home_shows_its_editing_commands_at_1600() {
    let h = compact(crate::support::blank_session(), (1600.0, 900.0));
    for name in ["Sort & Filter", "Find & Select"] {
        assert!(has_button(&h, &Language::Vi.tr(name).replace('\n', " ")), "{name} is on the strip");
    }
}

/// A group that doesn't fit is one button with its name; the button opens the group's own
/// commands, from the keyboard too, and Escape closes them and gives the button the focus back.
#[test]
fn a_group_that_does_not_fit_opens_from_a_button_with_its_name() {
    let mut s = crate::support::blank_session();
    for (cell, value) in [("A1", "cam"), ("A2", "anh"), ("A3", "bưởi")] {
        s.execute("cell.set", json!({"cell": cell, "input": value})).unwrap();
    }
    s.execute("selection.set", json!({"range": "A1:A3"})).unwrap();
    let mut h = compact(s, (1100.0, 800.0));
    let (cells, insert) = (Language::Vi.tr("Cells"), Language::Vi.tr("Format"));
    assert!(has_button(&h, cells), "the Cells group is a button of its own");
    assert!(!has_button(&h, insert), "its commands are folded away");
    // With the mouse.
    h.get_by_role_and_label(Role::Button, cells).click();
    h.run_steps(8);
    assert!(has_button(&h, insert), "the button opens the group's commands");
    h.get_by_role_and_label(Role::Button, cells).click();
    h.run_steps(8);
    assert!(!has_button(&h, insert), "and closes them");
    // From the keyboard.
    h.get_by_role_and_label(Role::Button, cells).focus();
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(8);
    assert!(has_button(&h, insert), "Enter opens them");
    let focused = h.ctx.memory(|m| m.focused()).expect("something has the focus");
    let focused = h.ctx.read_response(focused).expect("the focused control is drawn").rect;
    assert!(focused.top() >= button(&h, cells).bottom(), "the focus is among the commands");
    h.key_press(egui::Key::Escape);
    h.run_steps(8);
    assert!(!has_button(&h, insert), "Escape closes them");
    assert!(h.get_by_role_and_label(Role::Button, cells).accesskit_node().is_focused(), "and the button has the focus again");
}

/// The shapes that make up the picture of the button at `rect` (what is painted above its label),
/// placed relative to the button.
fn picture(h: &Harness, rect: egui::Rect) -> Vec<String> {
    let area = egui::Rect::from_min_max(rect.min, egui::pos2(rect.right(), rect.top() + rect.height() * 0.54));
    let at = |p: egui::Pos2| format!("{:.1},{:.1}", p.x - rect.center().x, p.y - rect.top());
    let mut out = Vec::new();
    for shape in &h.output().shapes {
        if !area.contains_rect(shape.shape.visual_bounding_rect()) {
            continue;
        }
        match &shape.shape {
            egui::Shape::Path(p) => {
                out.push(format!("path {:?} {:?} {:?}", p.points.iter().map(|q| at(*q)).collect::<Vec<_>>(), p.fill, p.stroke.color))
            }
            egui::Shape::Circle(c) => out.push(format!("circle {} {:.1} {:?} {:?}", at(c.center), c.radius, c.fill, c.stroke.color)),
            egui::Shape::Rect(r) => out.push(format!("rect {} {} {:?} {:?}", at(r.rect.min), at(r.rect.max), r.fill, r.stroke.color)),
            egui::Shape::Text(t) => out.push(format!("text {} {}", at(t.pos), t.galley.text())),
            _ => {}
        }
    }
    assert!(!out.is_empty(), "the button at {rect:?} has a picture");
    out
}

#[test]
fn no_two_commands_of_a_tab_share_a_picture() {
    let mut h = compact(crate::support::blank_session(), (1900.0, 900.0));
    for (tab, names) in [
        ("Draw", &["Pen\nBlack", "Pen\nRed", "Pen\nBlue", "Highlighter"][..]),
        ("View", &["Zoom", "100%", "Zoom to\nSelection"][..]),
        (
            "Automate",
            &["Macros", "Run\nMacro", "Command\nPalette", "Agent\nControl", "Action\nJournal", "Check for\nUpdates…", "About\nGridCraft"][..],
        ),
    ] {
        open_tab(&mut h, tab);
        let pictures: Vec<_> = names
            .iter()
            .map(|name| {
                let label = Language::Vi.tr(name).split('\n').map(str::trim).collect::<Vec<_>>().join(" ");
                let mut rect = button(&h, &label);
                // A split button's name is on its upper half: take the whole button's height.
                rect.max.y = rect.min.y + gridcraft_ui_egui::widgets::COMPACT_H;
                (label, picture(&h, rect))
            })
            .collect();
        for (i, (a, first)) in pictures.iter().enumerate() {
            for (b, second) in pictures.iter().skip(i + 1) {
                assert_ne!(first, second, "{tab}: {a} and {b} have the same picture");
            }
        }
    }
}

/// Each pen shows the ink it draws with.
#[test]
fn a_pen_shows_the_colour_of_its_ink() {
    let mut h = compact(crate::support::blank_session(), (1600.0, 900.0));
    open_tab(&mut h, "Draw");
    for name in ["Bút đen", "Bút đỏ", "Bút xanh", "Bút tô sáng"] {
        let drawn = picture(&h, button(&h, name)).join("\n");
        h.get_by_role_and_label(Role::Button, name).click();
        h.run_steps(3);
        let ink = gridcraft_ui_egui::theme::parse_hex(&h.state().session.draw_color).expect("a colour");
        assert!(drawn.contains(&format!("{ink:?}")), "{name} draws in {ink:?}, its picture has:\n{drawn}");
    }
}

/// Check boxes on one row of the strip keep a gap: the label of one never runs into the next box.
#[test]
fn check_boxes_side_by_side_stand_apart() {
    let mut h = compact(crate::support::blank_session(), (1900.0, 900.0));
    let mut pairs = 0;
    for tab in ["Page Layout", "View"] {
        open_tab(&mut h, tab);
        let mut boxes: Vec<egui::Rect> = h.query_all_by_role(Role::CheckBox).map(|n| n.rect()).collect();
        boxes.sort_by(|a, b| a.top().total_cmp(&b.top()).then(a.left().total_cmp(&b.left())));
        for pair in boxes.windows(2) {
            if (pair[0].top() - pair[1].top()).abs() < 2.0 {
                pairs += 1;
                assert!(pair[1].left() - pair[0].right() >= 8.0, "{tab}: {:.1} between two check boxes", pair[1].left() - pair[0].right());
            }
        }
    }
    assert!(pairs >= 3, "check boxes side by side were found: {pairs}");
}

/// Every drop-down on the ribbon with a label beside it shares the label's centre line, and the
/// two settings of View's last group stand in the same two columns, equally high.
#[test]
fn drop_downs_are_level_with_their_labels() {
    for wps in [false, true] {
        // Wide enough for every group to stand open.
        let mut h = compact(crate::support::blank_session(), (2600.0, 900.0));
        h.state_mut().wps = wps;
        let mut settings = Vec::new();
        for tab in ["Home", "Insert", "Draw", "Page Layout", "Formulas", "Data", "Review", "View", "Automate"] {
            open_tab(&mut h, tab);
            let boxes: Vec<_> = h.query_all_by_role(Role::ComboBox).map(|n| (n.accesskit_node().label().unwrap_or_default(), n.rect())).collect();
            for (name, drop_down) in boxes {
                let Some(label) = h.query_all_by_role(Role::Label).find(|n| n.accesskit_node().value().as_deref() == Some(name.as_str())) else {
                    continue;
                };
                let label = label.rect();
                assert!(
                    (label.center().y - drop_down.center().y).abs() <= 1.0 && label.right() <= drop_down.left(),
                    "{tab}, compact {wps}: {name:?} at {label:?}, its box at {drop_down:?}"
                );
                settings.push((name, label, drop_down));
            }
        }
        let find = |key: &str| {
            settings.iter().find(|(name, ..)| name == Language::Vi.tr(key)).unwrap_or_else(|| panic!("{key}, compact {wps}: {settings:?}"))
        };
        find("Display theme");
        let ((_, size_label, size), (_, language_label, language)) = (find("Interface size"), find("Interface language"));
        assert!((size_label.left() - language_label.left()).abs() < 0.5 && (size.left() - language.left()).abs() < 0.5, "compact {wps}: two columns");
        assert!((size.height() - language.height()).abs() < 0.5 && (size.width() - language.width()).abs() < 0.5, "compact {wps}: boxes alike");
        assert!(size.bottom() <= language.top(), "compact {wps}: one under the other");
        // Their frames are drawn whole: inside what the row of large buttons takes, with a point to spare.
        open_tab(&mut h, "View");
        let row = button(&h, "100%");
        assert!(size.top() >= row.top() && language.bottom() + 1.0 <= row.bottom(), "compact {wps}: {size:?} and {language:?} in {row:?}");
        // What is painted there isn't cut: a frame's clip holds all of it.
        for drop_down in [size, language] {
            let frame = h.output().shapes.iter().find(|s| matches!(&s.shape, egui::Shape::Rect(r) if (r.rect.min - drop_down.min).length() < 1.5 && (r.rect.max - drop_down.max).length() < 1.5));
            let frame = frame.unwrap_or_else(|| panic!("compact {wps}: the frame of {drop_down:?} is painted"));
            assert!(frame.clip_rect.contains_rect(*drop_down), "compact {wps}: {drop_down:?} is cut by {:?}", frame.clip_rect);
        }
    }
}
