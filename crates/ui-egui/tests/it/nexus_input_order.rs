//! NexusOffice: keys that arrive in one frame (a slow draw, a fast typist) act in the order they
//! were pressed, as they do one frame at a time.

use egui::{Event, ImeEvent, Key, Modifiers};
use gridcraft_engine::Session;
use gridcraft_engine::core::Locale;
use serde_json::json;

use crate::common::Harness;

fn harness() -> Harness {
    let mut s = Session::new();
    s.locale = Locale::ViVn;
    s.new_workbook();
    let mut app = crate::common::app(s);
    app.run("ui.region", json!({"value": "vi-VN"})).unwrap();
    app.run("selection.set", json!({"cell": "C5"})).unwrap();
    let builder = crate::common::builder().allow_missing_glyphs().with_max_steps(60).with_size(egui::vec2(1200.0, 800.0));
    crate::common::harness_with(builder, app, 4)
}

/// The key pressed and released while `modifiers` are held, as the windowing layer reports it.
fn press(key: Key, modifiers: Modifiers) -> Vec<Event> {
    let [down, up] = [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
    if modifiers.is_none() {
        return vec![down, up];
    }
    vec![Event::ModifiersChanged(modifiers), down, up, Event::ModifiersChanged(Modifiers::NONE)]
}

fn key(key: Key) -> Vec<Event> {
    press(key, Modifiers::NONE)
}

/// Each character as its own event, as a keyboard sends it.
fn typed(text: &str) -> Vec<Event> {
    text.chars().map(|c| Event::Text(c.to_string())).collect()
}

fn commit(text: &str) -> Vec<Event> {
    vec![Event::Ime(ImeEvent::Commit(text.into()))]
}

/// `events` in one `RawInput`. The frames after it bring no input of their own.
fn at_once(h: &mut Harness, events: &[Vec<Event>]) {
    h.input_mut().events.extend(events.concat());
    h.run_steps(events.len() * 3 + 4);
}

/// `events` a frame each: what the same keys do when the app keeps up.
fn one_by_one(h: &mut Harness, events: &[Vec<Event>]) {
    for e in events.iter().flatten() {
        h.input_mut().events.push(e.clone());
        h.run_steps(2);
    }
}

/// The filled cells, the active cell and the open draft.
fn state(h: &Harness) -> (Vec<(String, String)>, String, Option<String>) {
    let d = h.state().session.active().unwrap();
    let mut cells: Vec<_> = d.wb.active().unwrap().cells.iter().map(|(at, c)| (at.a1(), c.input_text())).collect();
    cells.sort();
    (cells, d.selection.active.a1(), h.state().editor.as_ref().map(|e| e.text.clone()))
}

fn cells(want: &[(&str, &str)]) -> Vec<(String, String)> {
    want.iter().map(|(a, b)| ((*a).into(), (*b).into())).collect()
}

/// The entries of the report: text, Enter, a number in the regional format, Enter.
#[test]
fn an_entry_typed_right_after_enter_lands_in_the_next_cell() {
    let mut h = harness();
    at_once(&mut h, &[typed("người"), key(Key::Enter), typed("1.234.567,5"), key(Key::Enter)]);
    assert_eq!(state(&h), (cells(&[("C5", "người"), ("C6", "1234567.5")]), "C7".into(), None));
}

#[test]
fn a_draft_open_from_an_earlier_frame_ends_before_the_next_entry_starts() {
    let mut h = harness();
    one_by_one(&mut h, &[typed("người")]);
    at_once(&mut h, &[key(Key::Enter), typed("12"), key(Key::Enter), typed("ab")]);
    assert_eq!(state(&h), (cells(&[("C5", "người"), ("C6", "12")]), "C7".into(), Some("ab".into())));
}

/// Every way to end an entry, several times over, does in one frame what it does over many.
#[test]
fn keys_in_one_frame_do_what_they_do_one_at_a_time() {
    let (shift, alt) = (Modifiers::SHIFT, Modifiers::ALT);
    let sequences: Vec<(&str, Vec<Vec<Event>>)> = vec![
        ("Tab", vec![typed("ab"), key(Key::Tab), typed("cd"), key(Key::Tab), typed("ef"), key(Key::Enter), typed("gh"), key(Key::Enter)]),
        ("Shift+Enter", vec![typed("ab"), press(Key::Enter, shift), typed("cd"), press(Key::Enter, shift), typed("ef")]),
        ("Shift+Tab", vec![typed("ab"), press(Key::Tab, shift), typed("cd"), press(Key::Tab, shift)]),
        (
            "arrows",
            vec![
                typed("ab"),
                key(Key::ArrowDown),
                typed("cd"),
                key(Key::ArrowRight),
                key(Key::ArrowRight),
                typed("ef"),
                key(Key::ArrowUp),
                typed("gh"),
                key(Key::ArrowLeft),
            ],
        ),
        ("Escape", vec![typed("ab"), key(Key::Escape), typed("cd"), key(Key::Enter), typed("ef"), key(Key::Escape), key(Key::ArrowUp)]),
        ("Backspace", vec![typed("abc"), key(Key::Backspace), key(Key::Enter), key(Key::ArrowUp), key(Key::F2), typed("x"), key(Key::Enter)]),
        ("a new line", vec![typed("ab"), press(Key::Enter, alt), typed("cd"), key(Key::Enter), typed("ef"), key(Key::Enter)]),
        ("pointing", vec![typed("1"), key(Key::Enter), typed("=2+"), key(Key::ArrowUp), typed("*3"), key(Key::Enter), typed("z")]),
        ("a completed function", vec![typed("=SUMPRODU"), key(Key::Tab), typed("1)"), key(Key::Enter)]),
        ("an input method", vec![commit("người"), key(Key::Enter), commit("việt"), commit(" nam"), key(Key::Tab), typed("1"), key(Key::Enter)]),
        ("a shortcut", vec![press(Key::B, Modifiers::COMMAND | Modifiers::CTRL), key(Key::A), typed("a"), key(Key::Enter)]),
    ];
    for (what, events) in sequences {
        let (mut fast, mut slow) = (harness(), harness());
        one_by_one(&mut slow, &events);
        at_once(&mut fast, &events);
        assert!(!state(&slow).0.is_empty(), "{what} fills cells");
        assert_eq!(state(&fast), state(&slow), "{what}");
    }
}

#[test]
fn an_entry_ended_in_the_formula_bar_is_followed_by_the_next_cell() {
    for end in [key(Key::Enter), key(Key::Tab)] {
        let events = [typed("ab"), end, typed("cd"), key(Key::Enter), commit("việt"), key(Key::Enter)];
        let open = || {
            let mut h = harness();
            h.state_mut().begin_edit(None, true);
            h.run_steps(2);
            h
        };
        let (mut fast, mut slow) = (open(), open());
        one_by_one(&mut slow, &events);
        at_once(&mut fast, &events);
        assert_eq!(state(&slow).0.len(), 3);
        assert_eq!(state(&fast), state(&slow));
    }
}

/// Keys that arrive while earlier ones still wait go behind them, and every waiting key asks for
/// a frame of its own: nothing waits for the next mouse move.
#[test]
fn later_keys_wait_behind_earlier_ones_and_none_is_left_waiting() {
    let mut h = harness();
    for part in [[typed("ab"), key(Key::Enter), typed("cd")], [key(Key::Enter), typed("ef"), key(Key::Enter)]] {
        h.input_mut().events.extend(part.concat());
        h.step();
    }
    h.run();
    assert_eq!(state(&h), (cells(&[("C5", "ab"), ("C6", "cd"), ("C7", "ef")]), "C8".into(), None));
}
