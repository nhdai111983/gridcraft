//! NexusOffice: results a screen reader would not otherwise hear (#223).
//!
//! Sorting, grouping or naming a range changes cells away from the focused control, and the
//! accessibility tree around the button stays the same. The command's result is said in the
//! status bar, in a polite live region, for a few seconds after it runs.

use crate::SheetApp;
use crate::clock::now_ms;
use crate::theme::{self, Tokens};
use egui::accesskit::Live;

/// How long the result stays in the status bar, in milliseconds.
pub(crate) const SHOWN_MS: f64 = 8_000.0;

/// What a command that acts away from the focus says once it has run.
pub(crate) fn message(id: &str) -> Option<&'static str> {
    Some(match id {
        "data.sortAscending" => "Sorted A to Z",
        "data.sortDescending" => "Sorted Z to A",
        "data.reapply" => "Filter reapplied",
        "data.clearFilter" => "Filter cleared",
        "data.group" => "Grouped",
        "data.ungroup" => "Ungrouped",
        "data.showDetail" => "Detail shown",
        "data.hideDetail" => "Detail hidden",
        "formulas.createFromSelection" => "Names created from the selection",
        _ => return None,
    })
}

/// Notes `id`'s result after it ran successfully.
pub(crate) fn after_command(app: &mut SheetApp, id: &str) {
    if let Some(m) = message(id) {
        app.announcement = Some((m, now_ms()));
    }
}

/// Says `text` (an English catalog key) in the status bar's live region.
pub(crate) fn say(app: &mut SheetApp, text: &'static str) {
    app.announcement = Some((text, now_ms()));
}

/// The status bar's result, while it is recent.
pub(crate) fn show(app: &SheetApp, ui: &mut egui::Ui, t: &Tokens) {
    let Some((text, at)) = app.announcement else { return };
    let age = now_ms() - at;
    if !(0.0..SHOWN_MS).contains(&age) {
        return;
    }
    ui.add_space(12.0);
    let r = ui.add(egui::Label::new(egui::RichText::new(crate::nexus_i18n::t(ui, text)).font(theme::ui_font(12.5)).color(t.text)).selectable(false));
    ui.ctx().accesskit_node_builder(r.id, |node| node.set_live(Live::Polite));
    ui.ctx().request_repaint_after(std::time::Duration::from_millis((SHOWN_MS - age).max(0.0) as u64 + 50));
}
