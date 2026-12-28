//! NexusOffice: keys that arrive in one frame act in the order they were pressed.
//!
//! The cell editor reads a frame's confirming keys (Enter, Tab, Escape, the arrows) before its text
//! field reads the frame's typing, and a cell that has just started being edited has no field yet
//! for the rest of the typing. With one key a frame neither shows; when a frame is slow to draw
//! (the web build) several keys share one, and `người`, Enter, `1` made `người1`.
//!
//! So a frame gets the keys up to the first one after which another part of the window may read the
//! next key. The rest wait for the following frame, ahead of what arrives meanwhile. This sits in
//! egui's input hook, so every host of the sheet has it: desktop, web and the NexusOffice window.

use egui::{Event, ImeEvent, Key, Modifiers, RawInput, ViewportId};

use crate::SheetApp;

/// What reads the keyboard at the start of a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Keyboard {
    /// The cells; `object` when a shape, chart or picture is selected (Enter may edit its text).
    Grid { object: bool },
    /// A cell's draft, in the cell or the formula bar; `arrows` when they end the entry, point at
    /// a cell or move in a list, rather than move the caret; `bar` in the formula bar.
    Draft { arrows: bool, bar: bool },
    /// A dialog, a message, the Name Box or another field.
    Elsewhere,
}

/// The keys that wait, for each window.
#[derive(Default)]
pub(crate) struct InputOrder {
    /// What read the keyboard when the window's last frame ended. Taken by the next frame, so a
    /// window that shows something else (another app of the suite) has its input left alone.
    keyboard: egui::ViewportIdMap<Keyboard>,
    waiting: egui::ViewportIdMap<Waiting>,
}

/// Input kept for the next frame.
#[derive(Default)]
struct Waiting {
    events: Vec<Event>,
    /// `RawInput::latin_layout_chars` of the frames the events came in.
    latin_layout_chars: Vec<(Key, char)>,
}

impl egui::Plugin for InputOrder {
    fn debug_name(&self) -> &'static str {
        "nexus_input_order"
    }

    fn input_hook(&mut self, _: &egui::Context, input: &mut RawInput) {
        let window = input.viewport_id;
        let keyboard = self.keyboard.remove(&window);
        if let Some(mut waited) = self.waiting.remove(&window) {
            waited.events.append(&mut input.events);
            input.events = waited.events;
            waited.latin_layout_chars.append(&mut input.latin_layout_chars);
            input.latin_layout_chars = waited.latin_layout_chars;
        }
        if let Some(at) = keyboard.and_then(|k| cut(&input.events, k)) {
            let events = input.events.split_off(at);
            self.waiting.insert(window, Waiting { events, latin_layout_chars: input.latin_layout_chars.clone() });
        }
    }

    fn on_end_pass(&mut self, ui: &mut egui::Ui) {
        if self.waiting.contains_key(&ui.ctx().viewport_id()) {
            ui.ctx().request_repaint();
        }
    }
}

/// Where the events of a frame that starts with `keyboard` end, when some have to wait.
fn cut(events: &[Event], keyboard: Keyboard) -> Option<usize> {
    let mut seen = Seen::default();
    for (i, event) in events.iter().enumerate() {
        let (before, after) = match keyboard {
            Keyboard::Grid { object } => grid(event, object, &mut seen),
            Keyboard::Draft { arrows, bar } => draft(event, arrows, bar, &mut seen),
            Keyboard::Elsewhere => (false, pressed(event).is_some_and(|(key, _)| confirms(key))),
        };
        if before {
            return Some(i);
        }
        if after {
            let rest = events.get(i + 1..).unwrap_or_default();
            // Shift let go in the same frame waits too: Shift+Enter looks at Shift when it is read.
            let held = pressed(event).is_some_and(|(_, m)| m.any());
            return rest.iter().any(|e| acts(e) || (held && matches!(e, Event::ModifiersChanged(_)))).then_some(i + 1);
        }
    }
    None
}

/// What the events before one did, as far as it matters to that one.
#[derive(Default)]
struct Seen {
    /// The draft or its caret changed.
    typing: bool,
    /// A shortcut was pressed; the grid takes the frame's text for the shortcut's own.
    shortcut: bool,
    /// A key was pressed that a draft reads too: one opened later in the frame would read it again.
    draft_key: bool,
}

/// Whether the frame ends before or after `event` when the cells have the keyboard. They read
/// keys in order, up to one that starts an entry.
fn grid(event: &Event, object: bool, seen: &mut Seen) -> (bool, bool) {
    if let Some((key, m)) = pressed(event) {
        let shortcut = m.ctrl || m.command || m.alt;
        if seen.shortcut && !shortcut {
            return (true, false);
        }
        seen.shortcut |= shortcut;
        let starts = matches!(key, Key::F2 | Key::Backspace) || (key == Key::Enter && (shortcut || object));
        let before = starts && seen.draft_key;
        seen.draft_key |= confirms(key) || arrow(key) || matches!(key, Key::Backspace | Key::Delete | Key::F3 | Key::F4);
        return (before, starts);
    }
    let starts = match event {
        Event::Text(text) => !text.is_empty() && !text.chars().any(char::is_control),
        Event::Ime(ImeEvent::Commit(text)) => !text.is_empty(),
        _ => false,
    };
    let own_text = seen.shortcut && matches!(event, Event::Text(_));
    (starts && (seen.draft_key || seen.shortcut) && !own_text, starts)
}

/// Whether the frame ends before or after `event` while a cell is edited. The draft's own keys are
/// read before the typing of their frame, so one that depends on that typing starts a new frame;
/// a plain Enter or Shift+Enter commits after it. Not in the formula bar: it is drawn before the
/// cells, which would read the typing of that frame again as the next entry.
fn draft(event: &Event, arrows: bool, bar: bool, seen: &mut Seen) -> (bool, bool) {
    let Some((key, m)) = pressed(event) else {
        seen.typing |= matches!(event, Event::Text(_) | Event::Ime(_) | Event::Paste(_) | Event::Cut);
        return (false, false);
    };
    if confirms(key) || matches!(key, Key::F3 | Key::F4) || (arrow(key) && arrows) {
        let commits_after_typing = !bar && key == Key::Enter && !m.ctrl && !m.command && !m.alt;
        return (seen.typing && !commits_after_typing, true);
    }
    seen.typing = true;
    (false, false)
}

fn confirms(key: Key) -> bool {
    matches!(key, Key::Enter | Key::Tab | Key::Escape)
}

fn arrow(key: Key) -> bool {
    matches!(key, Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight)
}

fn pressed(event: &Event) -> Option<(Key, Modifiers)> {
    match event {
        Event::Key { key, pressed: true, modifiers, .. } => Some((*key, *modifiers)),
        _ => None,
    }
}

/// Whether `event` does something of its own; a key let go or a pointer passing over needs no
/// frame of its own.
fn acts(event: &Event) -> bool {
    !matches!(
        event,
        Event::Key { pressed: false, .. }
            | Event::ModifiersChanged(_)
            | Event::PointerMoved(_)
            | Event::MouseMoved(_)
            | Event::PointerGone
            | Event::WindowFocused(_)
    )
}

impl SheetApp {
    /// At the end of a frame: what reads the next frame's first key.
    pub(crate) fn note_keyboard(&self, ctx: &egui::Context) {
        let window: ViewportId = ctx.viewport_id();
        let order = ctx.plugin_or_default::<InputOrder>();
        // The Python editor reads its keys and typing in order itself, and drops what follows the
        // key that commits the code.
        if self.editor.as_ref().is_some_and(|e| e.python) {
            order.lock().keyboard.remove(&window);
            return;
        }
        let keyboard = self.keyboard_owner(ctx);
        order.lock().keyboard.insert(window, keyboard);
    }

    fn keyboard_owner(&self, ctx: &egui::Context) -> Keyboard {
        if self.dialog.is_some() || self.message.is_some() || self.backstage.is_some() || self.text_box_editor.is_some() {
            return Keyboard::Elsewhere;
        }
        if let Some(draft) = &self.editor {
            let list = draft.list_open() || !draft.autocomplete.is_empty();
            let bar = draft.from_formula_bar;
            return Keyboard::Draft { arrows: list || (draft.enter_mode && !bar), bar };
        }
        let editors = [egui::Id::unique("gridcraft.cell_editor"), egui::Id::unique("gridcraft.formula_bar"), crate::text_box::editor_id()];
        match ctx.memory(|m| m.focused()) {
            // Focus left on an editor that has closed goes back to the cells.
            Some(id) if Some(id) != self.grid.focus_id && !editors.contains(&id) => Keyboard::Elsewhere,
            _ => Keyboard::Grid { object: self.selected_object.is_some() },
        }
    }
}
