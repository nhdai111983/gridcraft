//! NexusOffice: a merge that would drop values asks first, whichever way it is asked for.

use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

type Harness = crate::common::Harness;

fn window(values: &[(&str, &str)], select: &str) -> Harness {
    let mut s = crate::support::blank_session();
    for (cell, input) in values {
        s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
    }
    s.execute("selection.set", json!({"range": select})).unwrap();
    let mut app = crate::common::app(s);
    app.ui.language = Language::Vi;
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1500.0, 900.0)), app, 8)
}

fn merges(h: &Harness) -> usize {
    h.state().session.active().unwrap().wb.active().unwrap().merges.len()
}

fn text(h: &Harness, cell: &str) -> String {
    let d = h.state().session.active().unwrap();
    let at = gridcraft_engine::core::CellRef::parse(cell).unwrap();
    gridcraft_engine::display::cell_text(&d.wb, d.wb.active().unwrap(), at)
}

fn asks(h: &Harness) -> bool {
    h.query_by_label_contains("sẽ mất").is_some()
}

const VALUES: &[(&str, &str)] = &[("A1", "Tên"), ("B1", "Lương"), ("A2", "An"), ("B2", "=\"\"")];

/// The ribbon's button, the entries of its menu and the key tips all end in the same question.
#[test]
fn every_way_to_merge_asks() {
    type Way = (&'static str, fn(&mut Harness));
    let ways: &[Way] = &[
        ("button", |h| h.get_all_by_label("Gộp và căn giữa").next().unwrap().click()),
        ("menu", |h| {
            // The arrow beside the button opens the menu.
            let button = h.get_all_by_label("Gộp và căn giữa").next().unwrap().rect();
            let at = egui::pos2(button.right() + 6.0, button.center().y);
            h.hover_at(at);
            h.run_steps(2);
            h.drag_at(at);
            h.run_steps(2);
            h.drop_at(at);
            h.run_steps(4);
            h.get_by_label("Gộp ô").click();
        }),
        ("key tips", |h| {
            h.key_press_modifiers(Modifiers::NONE, Key::F10);
            h.run_steps(2);
            for k in [Key::H, Key::M, Key::M] {
                h.key_press(k);
                h.run_steps(2);
            }
        }),
    ];
    for wps in [false, true] {
        for (name, way) in ways {
            // The compact strip is a layout of its own, with the same commands.
            if wps && *name == "menu" {
                continue;
            }
            let mut h = window(VALUES, "A1:B2");
            h.state_mut().wps = wps;
            h.run_steps(30);
            way(&mut h);
            h.run_steps(4);
            assert!(asks(&h), "{name}, wps {wps}: the question is open");
            assert_eq!(merges(&h), 0, "{name}: nothing is merged before the answer");
        }
    }
}

#[test]
fn the_question_is_answered_with_the_keyboard() {
    // Esc: nothing changes, and there is no step to undo.
    let mut h = window(VALUES, "A1:B2");
    let steps = h.state().session.active().unwrap().revision;
    h.state_mut().run_or_alert("home.mergeCells", json!({}));
    h.run_steps(4);
    assert!(h.query_by_label_contains("3 giá trị khác sẽ mất").is_some(), "a formula that shows nothing counts");
    let main = h.get_by_role_and_label(Role::Button, "Gộp");
    assert!(main.accesskit_node().is_focused(), "the keyboard starts on the main button");
    assert!(main.accesskit_node().description().is_some_and(|d| d.contains("sẽ mất")), "a screen reader says why it asks");
    h.key_press(Key::Escape);
    h.run_steps(4);
    assert!(!asks(&h) && merges(&h) == 0 && text(&h, "B1") == "Lương");
    assert_eq!(h.state().session.active().unwrap().revision, steps);

    // Tab goes to Hủy, which does the same.
    h.state_mut().run_or_alert("home.mergeCells", json!({}));
    h.run_steps(4);
    h.key_press(Key::Tab);
    h.run_steps(2);
    assert!(h.get_by_role_and_label(Role::Button, "Hủy").accesskit_node().is_focused());
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(!asks(&h) && merges(&h) == 0);

    // Enter merges, the cells that were asked about, wherever the selection is by then; one undo
    // brings all of it back.
    h.state_mut().run_or_alert("home.mergeCenter", json!({}));
    h.run_steps(4);
    h.state_mut().run("selection.set", json!({"range": "F9"})).unwrap();
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(!asks(&h));
    assert_eq!((merges(&h), text(&h, "A1").as_str(), text(&h, "B1").as_str()), (1, "Tên", ""));
    h.state_mut().run("edit.undo", json!({})).unwrap();
    assert_eq!((merges(&h), text(&h, "B1").as_str()), (0, "Lương"));
}

#[test]
fn it_asks_only_when_values_would_be_lost() {
    let ask = |values: &[(&str, &str)], select: &str, id: &str| {
        let mut h = window(values, select);
        h.state_mut().run_or_alert(id, json!({}));
        h.run_steps(3);
        (asks(&h), merges(&h))
    };
    assert_eq!(ask(&[("A1", "x")], "A1:C3", "home.mergeCenter"), (false, 1), "only the kept cell holds a value");
    assert_eq!(ask(&[("A1", "x"), ("A2", "y")], "A1:C2", "home.mergeAcross"), (false, 2), "each row keeps its first");
    assert_eq!(ask(&[("A1", "x"), ("A2", "y")], "A1:C2", "home.mergeCells"), (true, 0));
    assert_eq!(ask(&[("A1", "x"), ("B2", "y")], "A1:C2", "home.mergeAcross"), (true, 0));

    // Taking a merge back, with either command, never asks. Nor is a program asked: its answer
    // has the number.
    for back in ["home.mergeCenter", "home.unmergeCells"] {
        let mut h = window(VALUES, "A1:B2");
        assert_eq!(h.state_mut().run("home.mergeCenter", json!({})).unwrap()["dropped"], json!(3));
        h.state_mut().run_or_alert(back, json!({}));
        h.run_steps(3);
        assert!(!asks(&h) && merges(&h) == 0, "{back}");
    }
}

#[test]
fn a_value_still_being_typed_counts_and_more_lost_values_ask_again() {
    let mut h = window(&[("A1", "x")], "B1");
    h.state_mut().begin_edit(Some("y".into()), false);
    h.state_mut().run_or_alert("home.mergeCells", json!({"range": "A1:B2"}));
    h.run_steps(3);
    assert!(h.query_by_label_contains("1 giá trị khác").is_some());
    h.state_mut().run("cell.set", json!({"cell": "B2", "input": "z"})).unwrap();
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(h.query_by_label_contains("2 giá trị khác").is_some() && merges(&h) == 0, "the answer was for one value");
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(merges(&h), 1);
}
