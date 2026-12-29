//! NexusOffice: the shared pieces of dialogs, so every one lines up the same way — text fields
//! with their text centred, label and field columns, list rows, and the button row (OK, then
//! the main button at the far right).

use egui::{Align, Align2, IntoAtoms as _, Layout, Response, RichText, Ui, vec2};

use crate::theme::Tokens;

/// Space between a dialog's edge and its contents.
pub(crate) const MARGIN: i8 = 14;
/// Space between the rows (and between a label and its field).
const GAP: f32 = 8.0;
/// Height of a text field, a drop-down, a check box row and a button.
pub(crate) const ROW_H: f32 = 25.0;
/// The least width of a button in the button row.
const BUTTON_W: f32 = 72.0;
/// Text starts this far inside a field, a drop-down and a button alike.
const PAD_X: i8 = 8;

/// A dialog's contents, `add`, with the dialogs' margin and spacing. The window's own margin, which
/// its title bar has too, is part of [`MARGIN`]: the rest is added here, so the title keeps its height.
pub(crate) fn body<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    let own = ui.spacing().window_margin;
    let rest = |side: i8| MARGIN.saturating_sub(side).max(0);
    let margin = egui::Margin { left: rest(own.left), right: rest(own.right), top: rest(own.top), bottom: rest(own.bottom) };
    egui::Frame::new()
        .inner_margin(margin)
        .show(ui, |ui| {
            let s = ui.spacing_mut();
            s.item_spacing = vec2(GAP, GAP);
            s.button_padding = vec2(f32::from(PAD_X), 3.0);
            s.interact_size.y = ROW_H;
            add(ui)
        })
        .inner
}

/// A dialog's `title` with room before it as wide as the close button after it. egui centres a
/// title in what the button leaves, which stands it left of the middle.
pub(crate) fn title(ctx: &egui::Context, title: &str) -> egui::Atoms<'static> {
    let heading = egui::TextStyle::Heading.resolve(&ctx.global_style());
    let side = ctx.fonts_mut(|f| f.row_height(&heading));
    let balance = egui::Atom::custom(egui::IdSalt::new("nexus_title_balance"), egui::Vec2::splat(side));
    (balance, title.to_owned()).into_atoms()
}

/// A one-line text field: as wide as the room it has (narrower with `desired_width`), its text
/// centred in its height. egui puts the text of a one-line field at the top of it otherwise.
pub(crate) fn line(text: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(text)
        .align(Align2::LEFT_CENTER)
        .margin(egui::Margin::symmetric(PAD_X, 2))
        .min_size(vec2(0.0, ROW_H))
        .desired_width(f32::INFINITY)
}

/// The width of a column that holds each of `labels` on one line.
pub(crate) fn label_width(ui: &Ui, labels: &[&str]) -> f32 {
    let font = egui::TextStyle::Body.resolve(ui.style());
    labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_string(), font.clone(), egui::Color32::PLACEHOLDER).size().x.ceil()).fold(0.0, f32::max)
}

/// A form row: `label` in a column `width` wide (see [`label_width`]), then what `add` draws, all
/// on one centre line. `add` gets the label's response, to name its field with `labelled_by`.
pub(crate) fn row<R>(ui: &mut Ui, width: f32, label: &str, add: impl FnOnce(&mut Ui, &Response) -> R) -> R {
    ui.horizontal(|ui| {
        let label = ui
            .allocate_ui_with_layout(vec2(width, ROW_H), Layout::left_to_right(Align::Center), |ui| {
                ui.set_min_size(vec2(width, ROW_H));
                ui.label(label)
            })
            .inner;
        add(ui, &label)
    })
    .inner
}

/// A row of a list to choose from, across the list's width, the chosen one on the selection
/// colour. Put the rows in [`list`].
pub(crate) fn choice(ui: &mut Ui, selected: bool, text: &str) -> Response {
    // The empty right-hand text keeps the label at the left of the wide row.
    ui.add(egui::Button::selectable(selected, text).right_text(()).min_size(vec2(ui.available_width(), ROW_H)))
}

/// A framed, scrolling list `height` high, its rows against one another.
pub(crate) fn list<R>(ui: &mut Ui, salt: &str, height: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let t = Tokens::get(ui.ctx());
    egui::Frame::new()
        .fill(t.input_bg)
        .stroke(egui::Stroke::new(1.0, t.input_border))
        .corner_radius(3.0)
        .inner_margin(egui::Margin::same(3))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt(salt)
                .max_height(height)
                .min_scrolled_height(height)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    add(ui)
                })
                .inner
        })
        .inner
}

/// What the person did in a [`pick_list`].
pub(crate) struct Picked {
    /// The row chosen just now.
    pub(crate) picked: Option<usize>,
    /// A row was double-clicked: chosen and confirmed.
    pub(crate) confirmed: bool,
    /// The chosen row, to give it the keyboard when the dialog opens.
    pub(crate) current: Option<Response>,
}

/// A [`list`] of `rows` with one chosen: by the pointer, or with the up and down arrows.
pub(crate) fn pick_list(ui: &mut Ui, salt: &str, height: f32, rows: &[String], selected: usize) -> Picked {
    list(ui, salt, height, |ui| {
        let drawn: Vec<Response> = rows.iter().enumerate().map(|(i, text)| choice(ui, i == selected, text)).collect();
        let mut picked = drawn.iter().position(Response::clicked);
        if let Some((focused, id)) = drawn.iter().enumerate().find(|(_, r)| r.has_focus()).map(|(i, r)| (i, r.id)) {
            let arrows = egui::EventFilter { vertical_arrows: true, ..Default::default() };
            ui.memory_mut(|m| m.set_focus_lock_filter(id, arrows));
            let (up, down) = ui.input(|i| (i.key_pressed(egui::Key::ArrowUp), i.key_pressed(egui::Key::ArrowDown)));
            let next = if up { focused.checked_sub(1) } else { down.then_some(focused + 1) };
            if let Some((next, row)) = next.and_then(|next| Some((next, drawn.get(next)?))) {
                row.request_focus();
                row.scroll_to_me(None);
                picked = Some(next);
            }
        }
        Picked { picked, confirmed: drawn.iter().any(Response::double_clicked), current: drawn.into_iter().nth(selected) }
    })
}

/// The dialog's button row, in the middle under its contents: `add` adds the main button first,
/// Cancel last ([`crate::nexus_button_row`]).
pub(crate) fn buttons<R>(ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(6.0);
    crate::nexus_button_row::show(ui, false, add)
}

/// The main button of [`buttons`] (OK, Solve, Save…).
pub(crate) fn primary(ui: &Ui, text: impl Into<String>) -> egui::Button<'static> {
    let t = Tokens::get(ui.ctx());
    let text: String = text.into();
    // A literal label is said in the interface language here; one translated already stays.
    let said = crate::nexus_i18n::message(crate::i18n::current(ui.ctx()), text.trim());
    let shown = if said == text.trim() { text } else { said.to_string() };
    button(RichText::new(shown).color(t.on_accent)).fill(t.accent)
}

/// Another button of [`buttons`].
pub(crate) fn button(text: impl Into<RichText>) -> egui::Button<'static> {
    egui::Button::new(text.into()).min_size(vec2(BUTTON_W, ROW_H))
}

/// A slider whose rail shows on the window: egui paints the rail in the colour of an empty check
/// box, which is the input background here.
pub(crate) fn slider(ui: &mut Ui, slider: egui::Slider<'_>) -> Response {
    let t = Tokens::get(ui.ctx());
    ui.scope(|ui| {
        ui.visuals_mut().widgets.inactive.bg_fill = t.header_line;
        ui.add(slider)
    })
    .inner
}

/// The frame of a prompt over the window (a message, a question): a dialog's margin.
pub(crate) fn prompt_frame(ctx: &egui::Context) -> egui::Frame {
    egui::Frame::popup(&ctx.global_style()).inner_margin(egui::Margin::same(MARGIN))
}
