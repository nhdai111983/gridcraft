//! NexusOffice layout in the style of WPS Office (its "Universal UI"; Henry's approved mockup,
//! 2026-10-24), the same layout as Nexus Docs' so the suite's tabs feel like one product. Only the
//! layout is borrowed: every icon is drawn in code (`icons.rs`) and the colours are the app's own
//! (`theme.rs`).
//!
//! There is no title bar: the NexusOffice window's tab strip (or the system's title bar in the
//! stand-alone app) names the workbook. The app draws two rows:
//!
//! - [`bar`] (36 pt): File (opens Backstage), the Quick Access Toolbar, the ribbon tabs left
//!   aligned (» for the ones that don't fit); on the right the save state (with AutoSave in its
//!   menu), Search, Comments, Share and a "⋯" menu (theme, Options, About).
//! - [`strip`] (56 pt): the current tab's groups as one flat row with no group titles, two rows of
//!   small buttons high (a large button is a small icon over one label line). A group the window
//!   has no room for folds into one large button with its name, which opens its commands under it
//!   ([`plan_groups`]); only when the folded buttons don't fit either do the last ones move into a
//!   "…" panel at the end of the row.
//!
//! The groups themselves are upstream's ([`crate::ribbon::tab_groups`]); [`group`], called by the
//! ribbon's own group helper, decides which of them each pass draws.

use std::sync::Arc;

use egui::{Align2, Color32, Id, Rect, Response, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;

use crate::icons::{self, Icon};
#[cfg(test)]
use crate::nexus_tab_row::fit_tabs;
use crate::nexus_tab_row::{CLOSER, GAP, Plan, Row, SEARCH_BUTTON, Step, Tab};
use crate::theme::{self, Tokens};
use crate::{SheetApp, widgets};

/// Height of the top row (File, Quick Access, tabs, Share).
pub const BAR_H: f32 = 36.0;
/// Height of the command strip under it: two rows of small buttons, or a large button's 20 px
/// icon over its label ([`widgets::COMPACT_H`] plus 3 pt above and below).
pub const STRIP_H: f32 = widgets::COMPACT_H + 6.0;
/// Height of the top row's buttons and search box.
const CONTROL_H: f32 = 28.0;
/// Width kept at the end of the strip for the "…" button.
const OVERFLOW_W: f32 = 30.0;
/// Width of the » button that holds the tabs the top row has no room for.
const MORE_TABS_W: f32 = 26.0;
/// The save state's short form when it is a tick alone, and Comments and Share as buttons.
const ICON_W: f32 = 32.0;
const SHARE_ICON_W: f32 = 38.0;
/// Between check boxes side by side in the strip: one's label must not run into the next box.
pub(crate) const CHECKBOX_GAP: f32 = 10.0;

/// The File (Tệp) button.
pub fn file_button_id() -> Id {
    Id::unique("nexus_wps_file")
}
/// The strip's "…" button, shown when groups don't fit.
pub fn overflow_button_id() -> Id {
    Id::unique("nexus_wps_overflow")
}
/// The save state ("Saved" / "Not saved"), which opens AutoSave, Save and Save As.
pub fn save_state_id() -> Id {
    Id::unique("nexus_wps_save_state")
}
/// The top row's "⋯" menu.
pub fn more_button_id() -> Id {
    Id::unique("nexus_wps_more")
}
/// The search box.
pub fn search_id() -> Id {
    Id::unique("nexus_wps_search")
}
/// The » button with the tabs that don't fit.
pub fn more_tabs_id() -> Id {
    Id::unique("nexus_wps_more_tabs")
}

/// What the top row knows from the frame before.
#[derive(Clone, Default, PartialEq)]
struct LastRow {
    /// The width of the Quick Access buttons, which is known only once they are drawn.
    quick: f32,
    plan: Option<Plan>,
}

fn row_id() -> Id {
    Id::unique("nexus_wps_row")
}

/// Where the last frame drew the items of the top row.
#[cfg(test)]
type Items = Vec<(String, Rect)>;
#[cfg(test)]
fn items_id() -> Id {
    Id::unique("nexus_wps_row_items")
}

/// Notes for the tests where an item of the top row is.
fn drawn(ui: &Ui, name: &str, r: Rect) {
    #[cfg(test)]
    ui.data_mut(|d| d.get_temp_mut_or_default::<Items>(items_id()).push((name.to_owned(), r)));
    #[cfg(not(test))]
    let _ = (ui, name, r);
}

fn text_width(ui: &Ui, text: &str, font: egui::FontId) -> f32 {
    ui.painter().layout_no_wrap(text.to_owned(), font, Color32::PLACEHOLDER).size().x
}

/// Whether the document is saved as it is.
fn is_saved(app: &SheetApp) -> bool {
    app.session.active().is_some_and(|d| !d.is_dirty() && d.path.is_some())
}

/// The save state's width, whole or short: "Saved" is its tick alone then, "Not saved" loses its
/// arrow.
fn save_width(ui: &Ui, text: &str, saved: bool, short: bool) -> f32 {
    let tw = text_width(ui, text, regular(12.0));
    match (short, saved) {
        (true, true) => ICON_W,
        (true, false) => tw + 12.0,
        (false, _) => 8.0 + if saved { 20.0 } else { 0.0 } + tw + 4.0 + 10.0 + 8.0,
    }
}

/// The widths of the top row's items. The save state counts at its widest, so that saving doesn't
/// move the tabs.
fn row_widths(ui: &Ui, app: &SheetApp, tabs: &[&'static str], quick: f32) -> Row {
    let lang = app.ui.language;
    let states = [("Saved", true), ("Not saved", false)];
    let save = |short: bool| states.iter().map(|(text, saved)| save_width(ui, lang.tr(text), *saved, short)).fold(0.0, f32::max);
    let word = |text: &str, font: egui::FontId, around: f32| text_width(ui, lang.tr(text), font) + around;
    let contextual = crate::ribbon::contextual_tabs(app);
    Row {
        tabs: tabs
            .iter()
            .map(|tab| Tab { width: word(tab, strong(13.0), 20.0), contextual: contextual.contains(tab), active: *tab == app.ui.ribbon_tab })
            .collect(),
        fixed: CONTROL_H + GAP + 6.0 + 12.0,
        quick,
        save: [save(false), save(true)],
        comments: [word("Comments", regular(12.0), 38.0), ICON_W],
        share: [word("Share", strong(12.0), 44.0), SHARE_ICON_W],
        play: 0.0,
    }
}

/// Draw the layout's top panels: the top row, and the command strip unless the ribbon is
/// collapsed (double-click a tab).
pub fn show(app: &mut SheetApp, ui: &mut Ui) {
    let t = Tokens::get(ui.ctx());
    // A contextual tab that went away (the selection left the table or chart) leaves for Home.
    let tabs = crate::ribbon::shown_tabs(app);
    if !tabs.contains(&app.ui.ribbon_tab.as_str()) {
        app.ui.ribbon_tab = "Home".into();
    }
    bar(app, ui, &t, &tabs);
    if !app.ui.ribbon_collapsed {
        strip(app, ui, &t);
    }
}

/// The File button's fill: the accent, faint, over the row (a little stronger under the pointer).
pub(crate) fn file_fill(t: &Tokens, hovered: bool) -> Color32 {
    t.ribbon.lerp_to_gamma(t.accent, if hovered { 0.16 } else { 0.08 })
}

/// File's label on `fill`: the accent, darkened toward the body text as far as 4.5:1 needs.
pub(crate) fn file_ink(t: &Tokens, fill: Color32) -> Color32 {
    [0.0, 0.2, 0.4, 0.6, 0.8]
        .iter()
        .map(|k| t.accent.lerp_to_gamma(t.text, *k))
        .find(|ink| theme::contrast_ratio(*ink, fill) >= 4.5)
        .unwrap_or(t.text)
}

/// The colour "Saved" is written in: green that keeps 4.5:1 on the row in either theme.
fn saved_color(dark: bool) -> Color32 {
    if dark { Color32::from_rgb(0x6E, 0xE7, 0xB7) } else { Color32::from_rgb(0x04, 0x78, 0x57) }
}

fn regular(size: f32) -> egui::FontId {
    theme::ui_font(size)
}

fn strong(size: f32) -> egui::FontId {
    theme::ui_bold(size)
}

/// The top row.
fn bar(app: &mut SheetApp, ui: &mut Ui, t: &Tokens, tabs: &[&'static str]) {
    // Stand-alone on macOS the window draws into the title bar: the row sits beside the traffic
    // lights and moves the window. Embedded, the NexusOffice window's own tab strip does that.
    let mac = cfg!(target_os = "macos") && !app.embedded;
    let height = if mac { BAR_H.max(crate::ribbon::MAC_TITLE_BAR) } else { BAR_H };
    let left = if mac { crate::ribbon::MAC_CONTENT_LEFT.clamp(0.0, f32::from(i8::MAX)) as i8 } else { 12 };
    egui::Panel::top("wps_bar")
        .exact_size(height)
        .show_separator_line(false)
        .frame(egui::Frame::NONE.fill(t.ribbon).inner_margin(egui::Margin { left, right: 10, top: 0, bottom: 0 }))
        .show(ui, |ui| {
            let full = ui.max_rect();
            if mac {
                let drag = ui.interact(full, ui.scope_id().with("wps_drag"), Sense::click_and_drag());
                if drag.drag_started() {
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if drag.double_clicked() {
                    let max = ui.ctx().input(|i| i.viewport().maximized.unwrap_or(false));
                    ui.ctx().send_viewport_cmd(egui::ViewportCommand::Maximized(!max));
                }
            }
            let last: LastRow = ui.data(|d| d.get_temp(row_id())).unwrap_or_default();
            #[cfg(test)]
            ui.data_mut(|d| d.insert_temp(items_id(), Items::new()));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing = vec2(2.0, 0.0);
                file_button(ui, app, t);
                let room = ui.available_width();
                let mut row = row_widths(ui, app, tabs, last.quick);
                let mut plan = row.plan(room, MORE_TABS_W, last.plan.as_ref());
                if plan.at(Step::NoQuick) {
                    ui.add_space(8.0);
                } else {
                    let left = ui.cursor().min.x;
                    ui.add_space(8.0);
                    crate::ribbon::quick_access(app, ui, CONTROL_H, false);
                    ui.add_space(6.0);
                    let (d, _) = ui.allocate_exact_size(vec2(1.0, 20.0), Sense::hover());
                    ui.painter().rect_filled(d, 0.0, t.ribbon_border);
                    drawn(ui, "Quick Access", Rect::from_x_y_ranges(left + 8.0..=d.max.x, d.y_range()));
                    ui.add_space(8.0);
                    row.quick = room - ui.available_width();
                    plan = row.plan(room, MORE_TABS_W, last.plan.as_ref());
                }
                let now = LastRow { quick: row.quick, plan: Some(plan.clone()) };
                if now != last {
                    ui.data_mut(|d| d.insert_temp(row_id(), now));
                    ui.ctx().request_repaint();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 0.0);
                    more_menu(ui, app, t, &plan);
                    share_button(ui, app, t, plan.at(Step::ShareIcon));
                    if !plan.at(Step::NoComments) {
                        comments_button(ui, app, t, plan.at(Step::CommentsIcon));
                    }
                    if !plan.at(Step::NoSearch) {
                        search_box(ui, app, t, plan.search);
                    }
                    ui.add_space(6.0);
                    save_state(ui, app, t, plan.at(Step::SaveShort));
                    ui.add_space(12.0);
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing = vec2(0.0, 0.0);
                        tab_row(ui, app, t, tabs, full.height(), (&row, &plan));
                    });
                });
            });
            ui.painter().hline(full.x_range(), full.max.y - 0.5, Stroke::new(1.0, t.ribbon_border.gamma_multiply(0.6)));
        });
}

/// File (Tệp): the three bars and the word on a faint accent, opening Backstage as File does.
fn file_button(ui: &mut Ui, app: &mut SheetApp, t: &Tokens) -> Response {
    let label = app.ui.language.tr("File");
    let font = strong(13.0);
    let tw = ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.accent).size().x;
    let (r, _) = ui.allocate_exact_size(vec2(10.0 + 16.0 + 6.0 + tw + 12.0, CONTROL_H), Sense::hover());
    let resp = ui.interact(r, file_button_id(), Sense::click());
    drawn(ui, "File", r);
    let fill = file_fill(t, resp.hovered());
    let ink = file_ink(t, fill);
    ui.painter().rect_filled(r, 6.0, fill);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 18.0, r.center().y), vec2(16.0, 16.0)), Icon::Hamburger, ink);
    ui.painter().text(pos2(r.min.x + 32.0, r.center().y), Align2::LEFT_CENTER, label, font, ink);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if resp.clicked() {
        app.open_backstage(crate::backstage::Page::Home);
    }
    resp
}

/// The ribbon tabs, left aligned: the active one in the accent, bold, underlined; contextual
/// ones in the accent. Tabs that don't fit go into a » menu.
fn tab_row(ui: &mut Ui, app: &mut SheetApp, t: &Tokens, tabs: &[&'static str], height: f32, (row, plan): (&Row, &Plan)) {
    let lang = app.ui.language;
    let contextual = crate::ribbon::contextual_tabs(app);
    let labels: Vec<&str> = tabs.iter().map(|tab| lang.tr(tab)).collect();
    let fits = &plan.tabs;
    let side = if plan.at(Step::TabsClose) { 10.0 - CLOSER / 2.0 } else { 10.0 };
    for (((tab, shown), item), fit) in tabs.iter().zip(&labels).zip(&row.tabs).zip(fits) {
        if !fit {
            continue;
        }
        let (r, resp) = ui.allocate_exact_size(vec2(plan.tab_width(item), height), Sense::click());
        drawn(ui, tab, r);
        let active = app.ui.ribbon_tab == *tab;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, active, *shown));
        if resp.hovered() && !active {
            ui.painter().rect_filled(r.shrink2(vec2(2.0, 6.0)), 6.0, t.hover);
        }
        let color = if active || contextual.contains(tab) { t.accent } else { t.text };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, *shown, if active { strong(13.0) } else { regular(13.0) }, color);
        if active {
            ui.painter().rect_filled(Rect::from_min_max(pos2(r.min.x + side, r.max.y - 2.0), pos2(r.max.x - side, r.max.y)), 1.0, t.accent);
        }
        if resp.double_clicked() {
            app.ui.ribbon_collapsed = !app.ui.ribbon_collapsed;
        } else if resp.clicked() {
            app.ui.ribbon_tab = tab.to_string();
            app.ui.ribbon_collapsed = false;
        }
        if app.keytips.prefix() == Some("")
            && let Some(sequence) = crate::keytips::keytip_table::tab_sequence(tab)
        {
            crate::ribbon::keytip(app, ui, sequence, pos2(r.center().x, r.bottom() - 4.0));
        }
    }
    let left_out: Vec<(&str, &str)> = tabs.iter().zip(&labels).zip(fits).filter(|(_, fit)| !**fit).map(|((tab, shown), _)| (*tab, *shown)).collect();
    if !left_out.is_empty() {
        let (r, _) = ui.allocate_exact_size(vec2(MORE_TABS_W, height), Sense::hover());
        let resp = ui.interact(r, more_tabs_id(), Sense::click());
        drawn(ui, "More tabs", r);
        if resp.hovered() {
            ui.painter().rect_filled(r.shrink2(vec2(0.0, 6.0)), 6.0, t.hover);
        }
        // The tabs of what is selected are in there: said by the colour, and by the button's name.
        let ink = if plan.hides_contextual(row) { t.accent } else { t.text_dim };
        icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(14.0, 14.0)), Icon::ChevronDoubleRight, ink);
        let tip = format!("{}: {}", lang.tr("More tabs"), left_out.iter().map(|(_, shown)| *shown).collect::<Vec<_>>().join(", "));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &tip));
        let resp = resp.on_hover_text(&tip);
        egui::Popup::menu(&resp).show(|ui| {
            for (tab, shown) in left_out {
                if ui.selectable_label(false, shown).clicked() {
                    app.ui.ribbon_tab = tab.to_string();
                    app.ui.ribbon_collapsed = false;
                    ui.close();
                }
            }
        });
    }
}

/// The save state: "Saved" with a check, or "Not saved". A click opens AutoSave, Save and Save As.
fn save_state(ui: &mut Ui, app: &mut SheetApp, t: &Tokens, short: bool) {
    let lang = app.ui.language;
    let saved = is_saved(app);
    let (text, color) = if saved { (lang.tr("Saved"), saved_color(ui.visuals().dark_mode)) } else { (lang.tr("Not saved"), t.text_dim) };
    let font = regular(12.0);
    let tw = text_width(ui, text, font.clone());
    let (r, _) = ui.allocate_exact_size(vec2(save_width(ui, text, saved, short), CONTROL_H), Sense::hover());
    drawn(ui, "Save state", r);
    let resp = ui.interact(r, save_state_id(), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, t.hover);
    }
    if saved {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 16.0, r.center().y), vec2(15.0, 15.0)), Icon::Check, color);
    }
    let x = r.min.x + if short { 6.0 } else { 8.0 } + if saved { 20.0 } else { 0.0 };
    if !(short && saved) {
        ui.painter().text(pos2(x, r.center().y), Align2::LEFT_CENTER, text, font, color);
    }
    if !short {
        icons::paint(ui.painter(), Rect::from_center_size(pos2(x + tw + 9.0, r.center().y + 1.0), vec2(10.0, 10.0)), Icon::Chevron, t.text_dim);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, text));
    let resp = if short { resp.on_hover_text(text) } else { resp };
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(220.0);
        let mut on = app.ui.autosave;
        if ui.checkbox(&mut on, lang.tr("AutoSave")).on_hover_text(lang.tr("AutoSave: save after every change (workbooks saved to a file)")).changed()
        {
            app.toggle_autosave();
        }
        ui.separator();
        if ui.button(lang.tr("Save")).clicked() && app.commit_edit(0, 0, false, false) {
            app.run_or_alert("file.save", json!({}));
            ui.close();
        }
        if ui.button(lang.tr("Save As…")).clicked() && app.commit_edit(0, 0, false, false) {
            app.open_dialog("saveAs", json!({}));
            ui.close();
        }
    });
}

/// The search box: a click (or its shortcut) opens Search Commands.
/// At the width of a button it is the magnifier alone.
fn search_box(ui: &mut Ui, app: &mut SheetApp, t: &Tokens, width: f32) {
    let narrow = width <= SEARCH_BUTTON;
    let (r, _) = ui.allocate_exact_size(vec2(width, CONTROL_H), Sense::hover());
    drawn(ui, "Search", r);
    let resp = ui.interact(r, search_id(), Sense::click());
    ui.painter().rect(r, 8.0, if resp.hovered() { t.input_bg } else { t.window }, Stroke::new(1.0, t.ribbon_border), egui::StrokeKind::Inside);
    let icon_x = if narrow { r.center().x } else { r.min.x + 16.0 };
    icons::paint(ui.painter(), Rect::from_center_size(pos2(icon_x, r.center().y), vec2(14.0, 14.0)), Icon::Search, t.text_dim);
    let ph = app.ui.language.tr("Search commands and help");
    if !narrow {
        // One word where the sentence would be cut.
        let shown = if text_width(ui, ph, regular(12.0)) <= width - 38.0 { ph } else { app.ui.language.tr("Search") };
        ui.painter().with_clip_rect(r.shrink2(vec2(8.0, 0.0))).text(
            pos2(r.min.x + 30.0, r.center().y),
            Align2::LEFT_CENTER,
            shown,
            regular(12.0),
            t.text_dim,
        );
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ph));
    if resp.on_hover_text(app.ui.language.tr("Search commands (⌘⇧Space)")).clicked() {
        app.open_dialog("commandSearch", json!({}));
    }
}

/// Comments: the workbook's comments. `narrow`, the icon only.
fn comments_button(ui: &mut Ui, app: &mut SheetApp, t: &Tokens, narrow: bool) {
    let label = app.ui.language.tr("Comments");
    let font = regular(12.0);
    let tw = if narrow { 0.0 } else { ui.painter().layout_no_wrap(label.to_string(), font.clone(), t.text).size().x + 6.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(8.0 + 16.0 + tw + 8.0, CONTROL_H), Sense::click());
    drawn(ui, "Comments", r);
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, t.hover);
    }
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 16.0, r.center().y), vec2(16.0, 16.0)), Icon::Comment, t.text_dim);
    if !narrow {
        ui.painter().text(pos2(r.min.x + 30.0, r.center().y), Align2::LEFT_CENTER, label, font, t.text);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if resp.on_hover_text(label).clicked() {
        app.open_dialog("comments", json!({}));
    }
}

/// Share: the accent fill and its text colour; a menu of the copies to share (PDF, workbook, CSV,
/// web page), as upstream's title bar has.
fn share_button(ui: &mut Ui, app: &mut SheetApp, t: &Tokens, short: bool) {
    let lang = app.ui.language;
    let label = lang.tr("Share");
    let font = strong(12.0);
    let w = if short { SHARE_ICON_W } else { 12.0 + 14.0 + 6.0 + text_width(ui, label, font.clone()) + 12.0 };
    let (r, resp) = ui.allocate_exact_size(vec2(w, CONTROL_H), Sense::click());
    drawn(ui, "Share", r);
    let fill = if resp.hovered() { t.accent_dark } else { t.accent };
    ui.painter().rect_filled(r, 8.0, fill);
    icons::paint(ui.painter(), Rect::from_center_size(pos2(r.min.x + 19.0, r.center().y), vec2(14.0, 14.0)), Icon::Share, t.on_accent);
    if !short {
        ui.painter().text(pos2(r.min.x + 32.0, r.center().y), Align2::LEFT_CENTER, label, font, t.on_accent);
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let resp = resp.on_hover_text(lang.tr("Share: export or save a copy"));
    egui::Popup::menu(&resp).show(|ui| {
        if ui.button(lang.tr("Export as PDF…")).clicked() {
            app.run_or_alert("file.exportPdf", json!({}));
        }
        for (label, fmt) in [("Save a Copy as Excel Workbook (.xlsx)…", "xlsx"), ("Export as CSV…", "csv"), ("Export as Web Page (.html)…", "html")]
        {
            if ui.button(lang.tr(label)).clicked() {
                app.open_dialog("saveCopy", json!({"format": fmt}));
            }
        }
    });
}

/// What the row has no room for, in the "⋯" menu.
fn dropped_items(ui: &mut Ui, app: &mut SheetApp, plan: &Plan) {
    let lang = app.ui.language;
    if plan.at(Step::NoQuick) {
        for (label, id) in [("Save", "file.save"), ("Undo", "edit.undo"), ("Redo", "edit.redo")] {
            if ui.button(lang.tr(label)).clicked() && app.commit_edit(0, 0, false, false) {
                app.run_or_alert(id, json!({}));
                ui.close();
            }
        }
    }
    for (step, label, dialog) in [(Step::NoSearch, "Search", "commandSearch"), (Step::NoComments, "Comments", "comments")] {
        if plan.at(step) && ui.button(lang.tr(label)).clicked() {
            app.open_dialog(dialog, json!({}));
            ui.close();
        }
    }
    if plan.at(Step::NoComments) {
        ui.separator();
    }
}

/// "⋯": the light/dark theme, Options and About.
fn more_menu(ui: &mut Ui, app: &mut SheetApp, t: &Tokens, plan: &Plan) {
    let (r, _) = ui.allocate_exact_size(vec2(CONTROL_H, CONTROL_H), Sense::hover());
    drawn(ui, "More options", r);
    let resp = ui.interact(r, more_button_id(), Sense::click());
    if resp.hovered() {
        ui.painter().rect_filled(r, 6.0, t.hover);
    }
    icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(18.0, 18.0)), Icon::More, t.text_dim);
    let lang = app.ui.language;
    let tip = lang.tr("More options");
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
    let resp = resp.on_hover_text(tip);
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(220.0);
        dropped_items(ui, app, plan);
        crate::ribbon::theme_choices(app, ui);
        ui.separator();
        if ui.button(lang.tr("Options")).clicked() {
            app.open_backstage(crate::backstage::Page::Options);
            ui.close();
        }
        if ui.button(lang.tr("About GridCraft")).clicked() {
            app.open_dialog("about", json!({}));
            ui.close();
        }
    });
}

/// The command strip: the current tab's groups, then "…" with the ones that didn't fit.
fn strip(app: &mut SheetApp, ui: &mut Ui, t: &Tokens) {
    egui::Panel::top("ribbon")
        .exact_size(STRIP_H)
        .show_separator_line(false)
        .frame(
            egui::Frame::NONE
                .fill(t.ribbon)
                // One hairline under the band, the panel's own; no frame around the strip.
                .inner_margin(egui::Margin { left: 12, right: 8, top: 3, bottom: 3 }),
        )
        .show(ui, |ui| {
            let edge = ui.clip_rect();
            ui.painter().hline(edge.x_range(), edge.max.y - 0.5, Stroke::new(1.0, t.ribbon_border));
            let lang = crate::i18n::current(ui.ctx()).code();
            let key = Id::unique("nexus_wps_group_widths").with((app.ui.ribbon_tab.as_str(), lang));
            let known: Known = ui.data(|d| d.get_temp(key)).unwrap_or_default();
            let full = ui.available_rect_before_wrap();
            let folds: Arc<[Fold]> = plan_groups(&known.full, &known.button, full.width(), known.keep).into();
            let more = folds.contains(&Fold::Hidden);
            let room = if more { (full.width() - OVERFLOW_W).max(0.0) } else { full.width() };
            let content = Rect::from_min_size(full.min, vec2(room, full.height()));
            // Salted with the tab: every tab's controls keep their own state (a stack's rows).
            let builder = egui::UiBuilder::new().id_salt(("wps_strip", app.ui.ribbon_tab.as_str())).max_rect(content);
            let mut row = ui.new_child(builder.layout(egui::Layout::left_to_right(egui::Align::Min)));
            // The strip's outline takes a point of its height above and below, so the row is a little
            // taller than what is left: clip it at the strip's edge, not at its margin.
            row.set_clip_rect(content.expand2(vec2(0.0, 3.0)).intersect(ui.clip_rect()));
            row.spacing_mut().item_spacing = vec2(2.0, 2.0);
            let gate = with_gate(ui.ctx(), Mode::Strip { folds: folds.clone() }, || crate::ribbon::tab_groups(app, &mut row));
            let mut now = known.clone();
            now.full.resize(gate.next, 0.0);
            for (w, m) in now.full.iter_mut().zip(&gate.widths) {
                if let Some(m) = m {
                    *w = *m;
                }
            }
            now.button = gate.button_widths.clone();
            now.keep = gate.keep;
            if now != known {
                ui.data_mut(|d| d.insert_temp(key, now));
                ui.ctx().request_repaint();
            }
            let mut openers: Vec<(Panel, Response)> = gate.buttons.into_iter().map(|(n, r)| (Panel::Group(n), r)).collect();
            if more {
                let r = Rect::from_min_size(pos2(full.max.x - OVERFLOW_W + 4.0, full.min.y), vec2(OVERFLOW_W - 4.0, widgets::COMPACT_H));
                let resp = ui.interact(r, overflow_button_id(), Sense::click());
                if resp.hovered() || resp.has_focus() {
                    ui.painter().rect_filled(r, 6.0, t.hover);
                }
                icons::paint(ui.painter(), Rect::from_center_size(r.center(), vec2(20.0, 20.0)), Icon::More, t.text_dim);
                let tip = app.ui.language.tr("More commands");
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tip));
                openers.push((Panel::More, resp.on_hover_text(tip)));
            }
            folded_panel(app, ui, &openers, &folds);
        });
}

/// What is known about a tab's groups from the frame before: the width of each drawn in full and
/// as a button (0 = not known yet), and the group to keep open longer ([`KEEP_OPEN`]).
#[derive(Clone, Debug, Default, PartialEq)]
struct Known {
    full: Vec<f32>,
    button: Vec<f32>,
    keep: Option<usize>,
}

/// How the strip shows a group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fold {
    /// With its controls.
    Open,
    /// As one button with its name, which opens the controls.
    Button,
    /// In the "…" panel.
    Hidden,
}

/// The group that folds later than its place says: Home's Editing group, the last one, holds
/// commands used more often than those of the groups before it.
const KEEP_OPEN: &str = "Editing";
/// The first groups of a tab that stay open longer than [`KEEP_OPEN`].
const FIRST_GROUPS: usize = 4;

/// Decides how each group of a tab is shown in a strip `width` points wide, given the widths of
/// the groups in full and as buttons (0 or junk: not measured yet, taken as no width, so the group
/// is drawn and measured). Groups fold from the last to the first, `keep` after the others but
/// the first [`FIRST_GROUPS`]; room left over opens again what fits. When even the buttons don't
/// fit, the last ones go to the "…" panel, whose button takes [`OVERFLOW_W`]. The order of the
/// groups never changes.
pub fn plan_groups(full: &[f32], button: &[f32], width: f32, keep: Option<usize>) -> Vec<Fold> {
    let sane = |w: f32| if w.is_finite() { w.max(0.0) } else { 0.0 };
    let open: Vec<f32> = full.iter().map(|w| sane(*w)).collect();
    // A group no wider than its button gains nothing from folding.
    let folded: Vec<f32> = open
        .iter()
        .enumerate()
        .map(|(i, w)| match button.get(i).map(|b| sane(*b)) {
            Some(b) if b > 0.0 => b.min(*w),
            _ => *w,
        })
        .collect();
    let gain = |i: usize| open.get(i).zip(folded.get(i)).map_or(0.0, |(o, f)| o - f);
    let mut order: Vec<usize> = (0..open.len()).rev().filter(|i| Some(*i) != keep).collect();
    if let Some(k) = keep.filter(|k| *k < open.len()) {
        let at = order.iter().position(|i| *i < FIRST_GROUPS).unwrap_or(order.len());
        order.insert(at, k);
    }
    let fits = |total: f32| total <= width + 0.5;
    let mut folds = vec![Fold::Open; open.len()];
    let mut total: f32 = open.iter().sum();
    for &i in &order {
        if fits(total) {
            break;
        }
        if gain(i) > 0.0 {
            if let Some(f) = folds.get_mut(i) {
                *f = Fold::Button;
            }
            total -= gain(i);
        }
    }
    if fits(total) {
        for &i in order.iter().rev() {
            if folds.get(i) == Some(&Fold::Button) && fits(total + gain(i)) {
                if let Some(f) = folds.get_mut(i) {
                    *f = Fold::Open;
                }
                total += gain(i);
            }
        }
        return folds;
    }
    let shown = fit_groups(&folded, (width - OVERFLOW_W).max(0.0));
    for f in folds.iter_mut().skip(shown) {
        *f = Fold::Hidden;
    }
    folds
}

/// The picture on a folded group's button: that of its best-known command.
fn group_icon(title: &str) -> Icon {
    match title {
        "Clipboard" => Icon::Paste,
        "Font" => Icon::FontColor,
        "Alignment" => Icon::AlignCenter,
        "Number" => Icon::Percent,
        "Styles" => Icon::CellStyles,
        "Cells" => Icon::Insert,
        "Editing" => Icon::Sum,
        "Tables" => Icon::PivotTable,
        "Illustrations" => Icon::Picture,
        "Charts" => Icon::Chart,
        "Filters" | "Slicers" => Icon::Filter,
        "Sparklines" => Icon::Sparkline,
        "Form Controls" => Icon::Button,
        "Controls" => Icon::Checkbox,
        "Links" => Icon::Link,
        "Text" => Icon::TextBox,
        "Symbols" => Icon::Symbol,
        "Pens" => Icon::Pen,
        "Convert" | "Tools" => Icon::Shapes,
        "Themes" => Icon::Theme,
        "Page Setup" => Icon::Margins,
        "Sheet Options" => Icon::Gridlines,
        "Function Library" => Icon::Function,
        "Defined Names" => Icon::Name,
        "Formula Auditing" => Icon::Trace,
        "Calculation" | "Forecast" => Icon::Calc,
        "Get & Transform Data" => Icon::Folder,
        "Sort & Filter" => Icon::SortFilter,
        "Data Tools" => Icon::TextColumns,
        "Outline" => Icon::Group,
        "Analysis" => Icon::ChartBar,
        "Solver" => Icon::Function,
        "Proofing" => Icon::Spell,
        "Language" => Icon::Find,
        "Comments" => Icon::Comment,
        "Changes" => Icon::Clock,
        "Protect" => Icon::Lock,
        "Workbook Views" => Icon::Normal,
        "Show" => Icon::Gridlines,
        "Zoom" => Icon::Zoom,
        "Window" => Icon::NewFile,
        "Interface" => Icon::Appearance,
        "Macros" => Icon::Macro,
        "Scripts" => Icon::Script,
        "Table Style Options" | "Table Styles" => Icon::FormatTable,
        "Chart Layouts" => Icon::Chart,
        "Properties" => Icon::Settings,
        _ => Icon::More,
    }
}

/// The key of a folded group's name. "Outline" alone is a border around cells elsewhere.
fn group_label(title: &str) -> &str {
    if title == "Outline" { "Data|Outline" } else { title }
}

/// Which folded commands a panel under the strip shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Panel {
    /// The groups behind "…".
    More,
    /// Group number `n`, from its button.
    Group(usize),
}

/// The panel that is open: its tab and what it shows, where it was drawn last frame, and whether
/// it was opened from the keyboard (the focus moves into it, then back to its button).
#[derive(Clone, Debug)]
struct OpenPanel {
    tab: String,
    panel: Panel,
    rect: Rect,
    keyboard: bool,
    focused: bool,
}

/// Where the open panel is kept.
fn panel_id() -> Id {
    Id::unique("nexus_wps_overflow_open")
}

/// The panel of folded groups under the button that opened it (one of `openers`). Not an egui
/// popup — only one of those can be open, and the groups' own menus (Borders, Sort & Filter…) are
/// popups that must open over it. It closes on its button, on Escape, on another tab, when its
/// group is shown on the strip again, when a command opens a dialog, or on a click outside it
/// (unless that click was in one of the groups' menus).
fn folded_panel(app: &mut SheetApp, ui: &mut Ui, openers: &[(Panel, Response)], folds: &[Fold]) {
    let ctx = ui.ctx().clone();
    let mut open: Option<OpenPanel> = ctx.data(|d| d.get_temp(panel_id()));
    if let Some((panel, _)) = openers.iter().find(|(_, r)| r.clicked()) {
        open = if open.is_some_and(|o| o.panel == *panel) {
            None
        } else {
            let keyboard = !ctx.input(|i| i.pointer.any_click());
            Some(OpenPanel { tab: app.ui.ribbon_tab.clone(), panel: *panel, rect: Rect::NOTHING, keyboard, focused: false })
        };
    } else if let Some(o) = &open {
        let on_opener = |p: egui::Pos2| openers.iter().any(|(_, r)| r.rect.contains(p));
        let outside = ctx.input(|i| i.pointer.primary_pressed() && i.pointer.interact_pos().is_some_and(|p| !o.rect.contains(p) && !on_opener(p)));
        let escape = ctx.input(|i| i.key_pressed(egui::Key::Escape));
        if escape
            && o.keyboard
            && let Some((_, button)) = openers.iter().find(|(p, _)| *p == o.panel)
        {
            button.request_focus();
        }
        if o.tab != app.ui.ribbon_tab || escape || app.dialog.is_some() || (outside && !egui::Popup::is_any_open(&ctx)) {
            open = None;
        }
    }
    let opener = open.as_ref().and_then(|o| openers.iter().find(|(p, _)| *p == o.panel));
    let (Some(mut open), Some((_, button))) = (open, opener) else {
        ctx.data_mut(|d| d.remove::<OpenPanel>(panel_id()));
        return;
    };
    let shown: Arc<[bool]> = match open.panel {
        Panel::More => folds.iter().map(|f| *f == Fold::Hidden).collect(),
        Panel::Group(n) => (0..folds.len()).map(|i| i == n).collect(),
    };
    // "…" stands at the right edge, a group's button anywhere: each panel hangs from its side.
    let (pivot, corner) = match open.panel {
        Panel::More => (Align2::RIGHT_TOP, button.rect.right_bottom()),
        Panel::Group(_) => (Align2::LEFT_TOP, button.rect.left_bottom()),
    };
    let area = egui::Area::new(panel_id().with(("area", format!("{:?}", open.panel))))
        .order(egui::Order::Foreground)
        .pivot(pivot)
        .fixed_pos(corner + vec2(0.0, 6.0))
        .constrain(true)
        .show(&ctx, |ui| {
            egui::Frame::popup(ui.style()).show(ui, |ui| {
                let builder =
                    egui::UiBuilder::new().id_salt(("wps_overflow", open.tab.as_str())).layout(egui::Layout::left_to_right(egui::Align::Min));
                ui.scope_builder(builder, |ui| {
                    ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
                    with_gate(&ctx, Mode::Menu { shown }, || crate::ribbon::tab_groups(app, ui));
                });
            });
        });
    if open.keyboard && !open.focused {
        // The first control that takes the focus, once the panel has been laid out.
        let first =
            ctx.viewport(|v| v.this_pass.widgets.get_layer(area.response.layer_id).find(|w| w.sense.is_focusable() && w.enabled).map(|w| w.id));
        if let (Some(id), true) = (first, open.rect.is_positive()) {
            ctx.memory_mut(|m| m.request_focus(id));
            open.focused = true;
        }
        ctx.request_repaint();
    }
    open.rect = area.response.rect;
    ctx.data_mut(|d| d.insert_temp(panel_id(), open));
}

/// Whether the "…" panel is open.
pub fn overflow_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<OpenPanel>(panel_id())).is_some_and(|o| o.panel == Panel::More)
}

/// How many groups, from the first, fit in `room` points given their widths last drawn: all of
/// them (`usize::MAX`) when they fit. A group not measured yet counts as fitting, so it is drawn
/// (clipped at worst) and measured once.
pub fn fit_groups(widths: &[f32], room: f32) -> usize {
    let mut x = 0.0;
    for (i, w) in widths.iter().enumerate() {
        x += if w.is_finite() { w.max(0.0) } else { 0.0 };
        if x > room + 0.5 {
            return i;
        }
    }
    usize::MAX
}

/// Which groups a pass over the tab draws.
#[derive(Clone, Debug, PartialEq)]
enum Mode {
    /// The strip: each group as planned (one not planned yet is drawn in full, and measured).
    Strip { folds: Arc<[Fold]> },
    /// A panel of folded groups: the ones marked.
    Menu { shown: Arc<[bool]> },
}

/// A pass over the tab's groups: the mode, how many groups were met, and what the strip drew.
#[derive(Clone, Debug)]
struct Gate {
    mode: Mode,
    next: usize,
    /// The width of each group drawn in full.
    widths: Vec<Option<f32>>,
    /// The width each group takes as a button.
    button_widths: Vec<f32>,
    /// The folded groups' buttons.
    buttons: Vec<(usize, Response)>,
    /// The number of the [`KEEP_OPEN`] group.
    keep: Option<usize>,
    /// A stack in the group being drawn is still finding its layout, so the group's width this
    /// frame isn't its width: it is recorded as unknown (and the group drawn again).
    unsettled: bool,
}

impl Gate {
    fn new(mode: Mode) -> Gate {
        Gate { mode, next: 0, widths: Vec::new(), button_widths: Vec::new(), buttons: Vec::new(), keep: None, unsettled: false }
    }
}

fn gate_id() -> Id {
    Id::unique("nexus_wps_gate")
}

/// Run `draw` with groups gated by `mode`; returns what the pass met.
fn with_gate(ctx: &egui::Context, mode: Mode, draw: impl FnOnce()) -> Gate {
    ctx.data_mut(|d| {
        d.insert_temp(gate_id(), Gate::new(mode.clone()));
        d.insert_temp(compact_id(), true);
    });
    draw();
    let gate = ctx.data_mut(|d| {
        d.remove::<bool>(compact_id());
        let gate = d.get_temp::<Gate>(gate_id());
        d.remove::<Gate>(gate_id());
        gate
    });
    gate.unwrap_or_else(|| Gate::new(mode))
}

fn compact_id() -> Id {
    Id::unique("nexus_wps_compact")
}

/// Whether the ribbon being drawn is the WPS strip (shorter: see [`widgets::COMPACT_H`]).
pub(crate) fn compact(ui: &Ui) -> bool {
    ui.data(|d| d.get_temp::<bool>(compact_id())).unwrap_or(false)
}

#[cfg(test)]
thread_local! {
    /// Groups drawn taller than the strip's two rows (test builds only): "title: height".
    pub(crate) static TALL_GROUPS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// What follows a group on the strip: a gap, the divider, a gap.
const DIVIDER_W: f32 = 11.0;

/// The line between two groups of the strip, drawn once the second one starts on the same row, so
/// the last group ends in blank space instead of a line with nothing after it.
fn pending_divider(ui: &Ui) -> egui::Id {
    egui::Id::unique("nexus_wps_divider").with(ui.layer_id())
}

/// Leaves a divider at `x` for the next group to draw ([`draw_divider`]).
fn leave_divider(ui: &Ui, x: f32, y: egui::Rangef) {
    let id = pending_divider(ui);
    // Read before `data_mut`, which holds the context's lock.
    let frame = ui.ctx().cumulative_frame_nr();
    ui.data_mut(|d| d.insert_temp(id, (frame, x, y.min, y.max)));
}

/// Draws the divider the group before left, as the next group starts at `at`.
fn draw_divider(ui: &Ui, at: egui::Pos2, color: Color32) {
    let id = pending_divider(ui);
    let Some((frame, x, top, bottom)) = ui.data_mut(|d| d.remove_temp::<(u64, f32, f32, f32)>(id)) else { return };
    let y = egui::Rangef::new(top, bottom);
    if frame == ui.ctx().cumulative_frame_nr() && (x - at.x).abs() < 24.0 && y.contains(at.y + 8.0) {
        ui.painter().vline(x, y, Stroke::new(1.0, color));
    }
}

/// A ribbon group in the WPS strip or a panel of folded groups: drawn when this pass draws it, or
/// as its button, then a divider; the strip records the widths so the groups that don't fit can
/// fold.
pub(crate) fn group(ui: &mut Ui, app: &mut SheetApp, title: &str, add: impl FnOnce(&mut Ui, &mut SheetApp)) {
    let Some(slot) = group_begin(ui, title) else { return };
    let t = Tokens::get(ui.ctx());
    let h = widgets::COMPACT_H;
    let start = ui.cursor().min;
    draw_divider(ui, start, t.ribbon_border);
    let divider = |ui: &mut Ui| {
        ui.add_space(5.0);
        leave_divider(ui, ui.cursor().min.x, egui::Rangef::new(start.y + 8.0, start.y + h - 8.0));
        ui.add_space(DIVIDER_W - 5.0);
    };
    if let Slot::Button(n) = slot {
        let label = group_label(title);
        let button = widgets::big_button(ui, group_icon(title), label, label, true);
        if button.has_focus() {
            ui.painter().rect_stroke(button.rect, 5.0, Stroke::new(1.0, t.accent), egui::StrokeKind::Inside);
        }
        divider(ui);
        ui.ctx().data_mut(|d| {
            if let Some(mut gate) = d.get_temp::<Gate>(gate_id()) {
                gate.buttons.push((n, button));
                d.insert_temp(gate_id(), gate);
            }
        });
        return;
    }
    let content = ui.allocate_ui_with_layout(vec2(ui.available_width(), h), egui::Layout::left_to_right(egui::Align::Min), |ui| {
        ui.spacing_mut().item_spacing = vec2(2.0, 2.0);
        add(ui, app);
    });
    #[cfg(test)]
    if content.response.rect.height() > h + 0.5 {
        TALL_GROUPS.with(|g| g.borrow_mut().push(format!("{title}: {:.1}", content.response.rect.height())));
    }
    #[cfg(not(test))]
    let _ = content;
    divider(ui);
    group_end(ui, slot, ui.cursor().min.x - start.x);
}

/// A stack of controls (upstream draws them one under another) in the WPS strip. Two rows fit
/// as they are (the Font group's two rows). Three or more flow left to right in two rows (Cut and
/// Copy, then Format Painter), as narrow as two rows allow. What fits is found over a few frames
/// — one column, then one row, then from half that width up until the controls take two rows —
/// and kept per interface language.
pub(crate) fn compact_stack(ui: &mut Ui, add: impl FnOnce(&mut Ui)) {
    let key = ui.scope_id().with(("wps_stack", ui.next_auto_id(), crate::i18n::current(ui.ctx()).code()));
    let state: Option<StackFit> = ui.data(|d| d.get_temp(key));
    // Two rows run a point or two past the strip's content height at most; three can't fit.
    let two_rows = widgets::COMPACT_H + 8.0;
    let (layout, max) = match state {
        None | Some(StackFit::Column) => (egui::Layout::top_down(egui::Align::Min), None),
        Some(StackFit::MeasureRow) => (egui::Layout::left_to_right(egui::Align::Min), None),
        Some(StackFit::Rows { width, .. }) => (
            egui::Layout::left_to_right(egui::Align::Min).with_main_wrap(true),
            Some(Rect::from_min_size(ui.cursor().min, vec2(width.max(1.0), widgets::COMPACT_H))),
        ),
    };
    let mut builder = egui::UiBuilder::new().layout(layout);
    if let Some(max) = max {
        builder = builder.max_rect(max);
    }
    let r = ui.scope_builder(builder, |ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        add(ui);
    });
    let size = r.response.rect.size();
    if !size.x.is_finite() || !size.y.is_finite() {
        return;
    }
    let next = match state {
        None if size.y <= two_rows => Some(StackFit::Column),
        None => Some(StackFit::MeasureRow),
        Some(StackFit::MeasureRow) => Some(StackFit::Rows { total: size.x, width: (size.x / 2.0).ceil() }),
        // (A point past one row's width, so rounding never wraps its last control.)
        Some(StackFit::Rows { total, width }) if size.y > two_rows && width < total + 1.0 => {
            Some(StackFit::Rows { total, width: (width + (total * 0.15).max(12.0)).min(total + 1.0) })
        }
        _ => None,
    };
    if let Some(next) = next {
        ui.data_mut(|d| {
            d.insert_temp(key, next);
            if let Some(mut gate) = d.get_temp::<Gate>(gate_id()) {
                gate.unsettled = true;
                d.insert_temp(gate_id(), gate);
            }
        });
        ui.ctx().request_repaint();
    }
}

/// Height of a [`setting`]: two of them, with their frames, fit in the strip's content.
const SETTING_H: f32 = 23.0;

/// The font of a [`setting`]'s label.
fn setting_font() -> egui::FontId {
    theme::ui_font(11.5)
}

/// The width of a column that holds each of `labels` (see [`setting`]).
pub(crate) fn setting_width(ui: &Ui, labels: &[&str]) -> f32 {
    labels.iter().map(|l| ui.painter().layout_no_wrap((*l).to_string(), setting_font(), Color32::PLACEHOLDER).size().x.ceil()).fold(0.0, f32::max)
}

/// A setting on the ribbon: its label in a column `width` wide, then the control `add` draws, on
/// one centre line. Settings under one another with the same `width` stand in two columns. `add`
/// gets the label's response, to name its control with `labelled_by`.
pub(crate) fn setting(ui: &mut Ui, width: f32, label: &str, add: impl FnOnce(&mut Ui, &Response)) {
    let t = Tokens::get(ui.ctx());
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(vec2(ui.available_width(), SETTING_H), row, |ui| {
        let s = ui.spacing_mut();
        s.item_spacing.x = 8.0;
        s.interact_size.y = SETTING_H;
        let label = ui
            .allocate_ui_with_layout(vec2(width, SETTING_H), row, |ui| {
                ui.set_min_size(vec2(width, SETTING_H));
                ui.label(egui::RichText::new(label).font(setting_font()).color(t.text_dim))
            })
            .inner;
        add(ui, &label);
    });
}

/// How a [`compact_stack`] lays its controls out.
#[derive(Clone, Copy, Debug, PartialEq)]
enum StackFit {
    /// One under another (they fit in two rows).
    Column,
    /// Being measured in one row.
    MeasureRow,
    /// Flowing in rows `width` wide; `total` is their width in one row.
    Rows { total: f32, width: f32 },
}

/// Where a group is being drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Slot {
    /// The WPS strip, in full, as its group number `n`.
    Strip(usize),
    /// The WPS strip, as the button of its group number `n`.
    Button(usize),
    /// A panel of folded groups.
    Menu,
}

/// Called as ribbon group `title` starts: where it is drawn, or `None` when this pass leaves it out.
fn group_begin(ui: &Ui, title: &str) -> Option<Slot> {
    let button_w = widgets::big_button_width(ui, group_label(title), true) + ui.spacing().item_spacing.x + DIVIDER_W;
    ui.ctx().data_mut(|d| {
        let mut gate = d.get_temp::<Gate>(gate_id())?;
        let n = gate.next;
        gate.next = n.saturating_add(1);
        gate.unsettled = false;
        gate.button_widths.push(button_w);
        if title == KEEP_OPEN {
            gate.keep = Some(n);
        }
        let slot = match &gate.mode {
            Mode::Strip { folds } => match folds.get(n) {
                Some(Fold::Hidden) => None,
                Some(Fold::Button) => Some(Slot::Button(n)),
                Some(Fold::Open) | None => Some(Slot::Strip(n)),
            },
            Mode::Menu { shown } => shown.get(n).copied().unwrap_or(false).then_some(Slot::Menu),
        };
        d.insert_temp(gate_id(), gate);
        slot
    })
}

/// Called as a ribbon group ends, with the width it took (its divider included).
fn group_end(ui: &Ui, slot: Slot, width: f32) {
    let Slot::Strip(n) = slot else { return };
    ui.ctx().data_mut(|d| {
        let Some(mut gate) = d.get_temp::<Gate>(gate_id()) else { return };
        if gate.widths.len() <= n {
            gate.widths.resize(n.saturating_add(1), None);
        }
        let unsettled = std::mem::take(&mut gate.unsettled);
        if let Some(w) = gate.widths.get_mut(n) {
            // 0 = not known: the strip draws it (clipped at worst) and measures it again.
            *w = Some(if unsettled { 0.0 } else { width });
        }
        d.insert_temp(gate_id(), gate);
    });
}

#[cfg(test)]
#[path = "nexus_wps_row_tests.rs"]
mod row_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use gridcraft_engine::Session;

    type H = egui_kittest::Harness<'static, SheetApp>;

    fn session(sample: Option<&str>) -> Session {
        let mut s = Session::new();
        match sample {
            Some(name) => {
                s.execute("file.new", serde_json::json!({"sample": name})).unwrap();
            }
            None => {
                s.new_workbook();
            }
        }
        s
    }

    /// A workbook in the WPS layout, embedded as a tab of the NexusOffice window.
    fn harness(size: (f32, f32), lang: crate::i18n::Language, s: Session, setup: impl FnOnce(&mut SheetApp)) -> H {
        let mut a = SheetApp::new(s, crate::Services::default());
        a.wps = true;
        a.embedded = true;
        a.ui.language = lang;
        setup(&mut a);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(size.0, size.1)).with_max_steps(64).build_ui_state(
            |ui, app: &mut SheetApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            a,
        );
        // Stacks and the "…" fold settle over a few frames.
        h.run_steps(16);
        h
    }

    fn click_id(h: &mut H, id: Id) {
        let r = h.ctx.read_response(id).map(|r| r.rect);
        let r = r.unwrap_or_else(|| panic!("{id:?} is not drawn"));
        h.input_mut().events.push(egui::Event::PointerMoved(r.center()));
        h.run_steps(1);
        for pressed in [true, false] {
            h.input_mut().events.push(egui::Event::PointerButton {
                pos: r.center(),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
            h.run_steps(1);
        }
        h.run_steps(6);
    }

    fn cell(app: &SheetApp, a1: &str) -> String {
        let at = gridcraft_engine::core::CellRef::parse(a1).unwrap();
        app.session.active().and_then(|d| d.wb.active()).map(|sh| sh.value(at).display()).unwrap_or_default()
    }

    /// With the WPS layout there is no title bar (upstream's holds the AutoSave switch); File (Tệp)
    /// opens Backstage.
    #[test]
    fn no_title_bar_and_file_opens_backstage() {
        use crate::i18n::Language;
        let up = harness((1440.0, 900.0), Language::En, session(None), |a| a.wps = false);
        assert!(up.query_by_label("AutoSave").is_some(), "the title bar's AutoSave switch is found when it is there");

        let mut h = harness((1440.0, 900.0), Language::Vi, session(None), |_| {});
        assert!(h.query_by_label("AutoSave").is_none() && h.query_by_label("Tự động lưu").is_none(), "no title bar");
        h.get_by_label("Tệp").click();
        h.run_steps(4);
        assert!(h.state().backstage.is_some(), "File opens Backstage");
    }

    /// NexusOffices#223: Filter is a toggle to a screen reader, off and then on once the sheet
    /// has an AutoFilter; the look alone (a frame) told only sighted users.
    #[test]
    fn filter_says_whether_it_is_on() {
        use egui_kittest::kittest::NodeT;
        let mut h = harness((1600.0, 900.0), crate::i18n::Language::En, session(None), |a| {
            a.run("range.setValues", serde_json::json!({"range": "A1", "values": [["Region", "Qty"], ["East", 2], ["West", 5]]})).unwrap();
            a.ui.ribbon_tab = "Data".into();
        });
        let filter = |h: &H| h.query_all_by_label("Filter").next().map(|n| n.accesskit_node().toggled());
        assert_eq!(filter(&h), Some(Some(egui::accesskit::Toggled::False)));
        h.state_mut().run("data.filter", serde_json::json!({})).unwrap();
        h.run_steps(4);
        assert_eq!(filter(&h), Some(Some(egui::accesskit::Toggled::True)));
    }

    /// NexusOffices#223: sorting changes cells away from the focused button, so the result is
    /// said in the status bar through a polite live region, in the interface language.
    #[test]
    fn sorting_says_its_result_in_a_live_region() {
        use egui_kittest::kittest::NodeT;
        let mut h = harness((1600.0, 900.0), crate::i18n::Language::Vi, session(None), |a| {
            a.run("range.setValues", serde_json::json!({"range": "A1", "values": [["Region", "Qty"], ["West", 5], ["East", 2]]})).unwrap();
            a.ui.ribbon_tab = "Data".into();
        });
        assert!(h.query_by_label("Đã sắp xếp A đến Z").is_none(), "nothing is said before");
        h.state_mut().run("data.sortAscending", serde_json::json!({})).unwrap();
        h.run_steps(4);
        let said = h.get_by_label("Đã sắp xếp A đến Z").accesskit_node().live();
        assert_eq!(said, egui::accesskit::Live::Polite);
    }

    /// Review › Show Changes opens the Changes pane, which lists a cell edit with its content
    /// before and after; clicking it goes to the cell.
    #[test]
    fn show_changes_lists_an_edit_and_goes_to_its_cell() {
        let mut h = harness((1600.0, 900.0), crate::i18n::Language::En, session(None), |a| {
            a.run("cell.set", serde_json::json!({"cell": "C4", "input": "Doanh thu"})).unwrap();
            a.run("cell.set", serde_json::json!({"cell": "C4", "input": "Doanh số"})).unwrap();
            a.run("edit.goTo", serde_json::json!({"reference": "A1"})).unwrap();
            a.ui.ribbon_tab = "Review".into();
        });
        h.get_by_label("Show Changes").click();
        h.run_steps(4);
        assert!(h.query_all_by_label_contains("Doanh thu → Doanh số").next().is_some(), "the edit is listed with its content before and after");
        h.query_all_by_label_contains("Doanh thu → Doanh số").next().unwrap().click();
        h.run_steps(4);
        assert_eq!(h.state().session.active().unwrap().selection.active.a1(), "C4");
    }

    /// The Quick Access Toolbar keeps working in the top row: Undo and Redo, and Save writes the
    /// workbook; the save state then says so, and its menu holds AutoSave.
    #[test]
    fn quick_access_save_undo_and_redo_work() {
        let path = std::env::temp_dir().join(format!("nexus-sheet-wps-qat-{}.xlsx", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut h = harness((1440.0, 900.0), crate::i18n::Language::En, session(None), |a| {
            a.run("cell.set", serde_json::json!({"cell": "A1", "input": "Xin chào"})).unwrap();
        });
        assert_eq!(cell(h.state(), "A1"), "Xin chào");
        h.get_by_label("Undo").click();
        h.run_steps(4);
        assert_eq!(cell(h.state(), "A1"), "", "Undo undid the typing");
        h.get_by_label("Redo").click();
        h.run_steps(4);
        assert_eq!(cell(h.state(), "A1"), "Xin chào", "Redo redid it");
        assert!(h.query_by_label("Not saved").is_some());
        let p = path.to_string_lossy().into_owned();
        h.state_mut().session.active_mut().unwrap().path = Some(p);
        h.run_steps(2);
        h.get_by_label("Save").click();
        h.run_steps(6);
        assert!(path.exists(), "Save wrote the file");
        assert!(!h.state().session.active().unwrap().is_dirty());
        assert!(h.query_by_label("Saved").is_some(), "the save state follows");
        click_id(&mut h, save_state_id());
        assert!(h.query_by_label("AutoSave").is_some(), "AutoSave is in the save state's menu");
        let _ = std::fs::remove_file(&path);
    }

    /// Every tab, the contextual Table Design and Chart Design included, draws its strip at both
    /// window sizes without panicking, and no group is taller than the strip's two rows.
    #[test]
    fn every_tab_fits_the_strip_at_both_sizes() {
        for size in [(1440.0, 900.0), (1024.0, 700.0)] {
            let mut h = harness(size, crate::i18n::Language::Vi, session(Some("sales")), |a| {
                // Inside the sample's table, with its first chart selected.
                a.run("selection.set", serde_json::json!({"range": "B5"})).unwrap();
                let first = a.session.active().and_then(|d| d.wb.active()).and_then(|sh| sh.charts.first()).map(|c| c.id);
                a.select_object_id(first);
            });
            let tabs = crate::ribbon::shown_tabs(h.state());
            assert!(tabs.contains(&"Table Design") && tabs.contains(&"Chart Design"), "{tabs:?}");
            for tab in tabs {
                h.state_mut().ui.ribbon_tab = tab.to_string();
                // The first look at a tab settles its stacks' rows over a few frames.
                h.run_steps(30);
                TALL_GROUPS.with(|g| g.borrow_mut().clear());
                h.run_steps(1);
                let tall: Vec<String> = TALL_GROUPS.with(|g| g.take());
                assert!(tall.is_empty(), "{tab} at {size:?}: {tall:?}");
                assert_eq!(h.state().ui.ribbon_tab, tab);
            }
        }
    }

    /// In a narrow window Home's groups fold into buttons, and the last of those into "…": its
    /// panel shows them and their commands run.
    #[test]
    fn narrow_windows_fold_groups_into_the_overflow_panel() {
        let fill = |a: &mut SheetApp| {
            for (c, v) in [("A1", "cam"), ("A2", "anh"), ("A3", "bưởi")] {
                a.run("cell.set", serde_json::json!({"cell": c, "input": v})).unwrap();
            }
            a.run("selection.set", serde_json::json!({"range": "A1:A3"})).unwrap();
        };
        let wide = harness((1920.0, 900.0), crate::i18n::Language::En, session(None), fill);
        assert!(wide.ctx.read_response(overflow_button_id()).is_none(), "everything fits a wide window");

        let mut h = harness((420.0, 700.0), crate::i18n::Language::En, session(None), fill);
        h.run_steps(30);
        assert!(h.query_by_label("Sort & Filter").is_none(), "Editing folded away");
        click_id(&mut h, overflow_button_id());
        assert!(overflow_open(&h.ctx));
        h.get_by_label("Sort & Filter").click();
        h.run_steps(4);
        h.get_by_label("Sort A to Z").click();
        h.run_steps(4);
        assert_eq!(cell(h.state(), "A1"), "anh", "the folded group's command ran");
        h.key_press(egui::Key::Escape);
        h.run_steps(4);
        assert!(!overflow_open(&h.ctx), "Escape closes the panel");
    }

    /// At every width no group disappears: each is open, a button, or behind "…". Groups fold in
    /// one direction as the window narrows, and what is left before "…" is too little for the
    /// next button.
    #[test]
    fn every_group_is_on_the_strip_or_behind_its_end_at_any_width() {
        let full = [150.0, 280.0, 300.0, 170.0, 340.0, 170.0, 260.0, 60.0];
        let button = [70.0, 75.0, 80.0, 60.0, 62.0, 58.0, 85.0, 90.0];
        for keep in [None, Some(6)] {
            let mut open_before = 0;
            for width in 100..2000u16 {
                let width = f32::from(width);
                let folds = plan_groups(&full, &button, width, keep);
                assert_eq!(folds.len(), full.len());
                let taken: f32 = folds
                    .iter()
                    .zip(full.iter().zip(&button))
                    .map(|(f, (o, b))| match f {
                        Fold::Open => *o,
                        Fold::Button => f32::min(*b, *o),
                        Fold::Hidden => 0.0,
                    })
                    .sum();
                let hidden = folds.iter().position(|f| *f == Fold::Hidden);
                if let Some(first) = hidden {
                    assert!(folds[first..].iter().all(|f| *f == Fold::Hidden), "{width}: only the last ones hide: {folds:?}");
                    let left = width - OVERFLOW_W - taken;
                    assert!(left < f32::min(button[first], full[first]), "{width}: {left} left before \"…\" is room for the next button");
                    assert!(folds[..first].iter().enumerate().all(|(i, f)| *f == Fold::Button || full[i] <= button[i]), "{width}: {folds:?}");
                } else {
                    assert!(taken <= width + 0.5, "{width}: {folds:?} take {taken}");
                    for (i, f) in folds.iter().enumerate().filter(|(_, f)| **f == Fold::Button) {
                        assert!(taken + full[i] - button[i] > width + 0.5, "{width}: group {i} ({f:?}) would fit open");
                    }
                }
                let open = folds.iter().filter(|f| **f == Fold::Open).count();
                open_before = open_before.max(open);
            }
            assert_eq!(open_before, full.len(), "all open in a wide window");
        }
        // The kept group outlasts the one before it, but not the first four.
        let folded = |width: f32| plan_groups(&[100.0; 6], &[40.0; 6], width, Some(5)).iter().map(|f| *f == Fold::Button).collect::<Vec<_>>();
        assert_eq!(folded(550.0), [false, false, false, false, true, false]);
        assert_eq!(folded(490.0), [false, false, false, false, true, true]);
        assert_eq!(plan_groups(&[], &[], 100.0, None), []);
        assert_eq!(plan_groups(&[f32::NAN, 0.0], &[50.0], 10.0, Some(9)), [Fold::Open, Fold::Open], "not measured: drawn, then measured");
    }

    /// The same on the real tabs: the plan the strip drew from adds up to all of the tab's
    /// groups, and the widths it was made with are the ones drawn.
    #[test]
    fn the_strips_groups_are_all_reachable_from_1000_to_1900() {
        for width in [1000.0, 1100.0, 1250.0, 1400.0, 1600.0, 1750.0, 1900.0] {
            let mut h = harness((width, 900.0), crate::i18n::Language::Vi, session(Some("sales")), |_| {});
            for tab in crate::ribbon::shown_tabs(h.state()) {
                h.state_mut().ui.ribbon_tab = tab.to_string();
                h.run_steps(30);
                let key = Id::unique("nexus_wps_group_widths").with((tab, "vi"));
                let known: Known = h.ctx.data(|d| d.get_temp(key)).expect("the tab was measured");
                assert!(!known.full.is_empty() && known.full.iter().all(|w| *w > 0.0), "{tab} at {width}: {known:?}");
                // The strip's own margins.
                let folds = plan_groups(&known.full, &known.button, width - 20.0, known.keep);
                for (i, fold) in folds.iter().enumerate() {
                    if *fold == Fold::Button {
                        assert!(known.button[i] < known.full[i], "{tab} at {width}: group {i} folds to save room");
                    }
                }
                let more = h.ctx.read_response(overflow_button_id()).is_some();
                assert_eq!(more, folds.contains(&Fold::Hidden), "{tab} at {width}: {folds:?}");
            }
        }
    }

    /// Show Formulas draws the formula in a column too narrow for it, not the #### of its result.
    #[test]
    fn show_formulas_draws_formulas_in_narrow_columns() {
        let h = harness((1440.0, 900.0), crate::i18n::Language::Vi, session(None), |a| {
            a.run("cell.set", serde_json::json!({"cell": "A1", "input": "=SUM(1,2,3,4,5,6,7,8,9)*1000"})).unwrap();
            a.run("home.columnWidth", serde_json::json!({"range": "A1", "width": 40})).unwrap();
            a.run("formulas.showFormulas", serde_json::json!({"on": true})).unwrap();
        });
        let drawn: Vec<String> = h
            .output()
            .shapes
            .iter()
            .filter_map(|s| if let egui::Shape::Text(t) = &s.shape { Some(t.galley.text().to_string()) } else { None })
            .collect();
        assert!(drawn.iter().any(|t| t.starts_with("=SUM(")), "{drawn:?}");
        assert!(!drawn.iter().any(|t| t.starts_with("##")), "{drawn:?}");
    }

    /// What-If Analysis opens a window for each of its entries: a scenario is added in the
    /// interface's own number format, shown again after the cells change, and listed.
    #[test]
    fn scenarios_are_kept_and_shown_from_their_window() {
        let mut h = harness((1440.0, 900.0), crate::i18n::Language::Vi, session(None), |a| {
            a.run("cell.set", serde_json::json!({"cell": "A1", "input": "10"})).unwrap();
        });
        h.state_mut().run_or_alert("data.scenarioManager", serde_json::json!({}));
        h.run_steps(3);
        h.get_by_label("Thêm…").click();
        h.run_steps(3);
        let d = h.state_mut().dialog.as_mut().unwrap();
        for (key, value) in [("name", "Lạc quan"), ("changing", "$A$1"), ("valuesText", "2,5")] {
            d.set_value(key, serde_json::json!(value));
        }
        h.run_steps(1);
        h.get_by_label("   OK   ").click();
        h.run_steps(3);
        assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some("scenarioManager"), "OK returns to the list: {:?}", h.state().message);
        assert_eq!(cell(h.state(), "A1"), "10", "adding one changes no cell");
        h.get_by_label(" Hiện ").click();
        h.run_steps(3);
        assert_eq!(cell(h.state(), "A1"), "2.5");
        for (id, opens) in [("data.dataTable", "dataTable"), ("formulas.nameManager", "nameManager"), ("formulas.logical", "insertFunction")] {
            h.state_mut().dialog = None;
            h.state_mut().run_or_alert(id, serde_json::json!({}));
            assert_eq!(h.state().dialog.as_ref().map(|d| d.name()), Some(opens), "{id}");
        }
    }

    /// Search finds a command by the name it shows, typed without its marks too, and Enter runs it.
    #[test]
    fn search_finds_commands_by_their_vietnamese_names() {
        for typed in ["in đậm", "in dam"] {
            let mut h = harness((1440.0, 900.0), crate::i18n::Language::Vi, session(None), |_| {});
            click_id(&mut h, search_id());
            h.run_steps(2);
            h.event(egui::Event::Text(typed.into()));
            h.run_steps(3);
            h.key_press(egui::Key::Enter);
            h.run_steps(3);
            let style = h.state_mut().run("cell.get", serde_json::json!({"cell": "A1"})).unwrap()["style"].clone();
            assert_eq!(style["font"]["bold"], serde_json::json!(true), "{typed}: {style}");
        }
    }

    /// Search, Comments and Share stay in the top row; tabs switch, and the » holds the rest.
    #[test]
    fn search_comments_share_and_tabs_are_reachable() {
        let mut h = harness((1440.0, 900.0), crate::i18n::Language::Vi, session(None), |_| {});
        click_id(&mut h, search_id());
        assert!(h.state().dialog.as_ref().is_some_and(|d| d.name == "commandSearch"), "the box opens Search");
        h.state_mut().dialog = None;
        h.run_steps(2);
        h.get_by_label("Dữ liệu").click();
        h.run_steps(4);
        assert_eq!(h.state().ui.ribbon_tab, "Data");
        h.get_by_label("Chia sẻ").click();
        h.run_steps(4);
        assert!(h.query_by_label("Xuất PDF…").is_some(), "Share offers the copies to share");
        h.key_press(egui::Key::Escape);
        h.run_steps(2);
        // A narrow window keeps every tab reachable through ».
        let mut n = harness((1024.0, 700.0), crate::i18n::Language::Vi, session(None), |_| {});
        assert!(n.query_by_label("Tự động hóa").is_none(), "Automate doesn't fit");
        click_id(&mut n, more_tabs_id());
        n.get_by_label("Tự động hóa").click();
        n.run_steps(4);
        assert_eq!(n.state().ui.ribbon_tab, "Automate");
    }

    /// Embedded, the app leaves the host window's title alone; stand-alone it sets it.
    #[test]
    fn embedded_leaves_the_window_title_alone() {
        let alone = harness((1024.0, 700.0), crate::i18n::Language::En, session(None), |a| a.embedded = false);
        assert!(alone.state().grid.last_title.is_some(), "the stand-alone app names the window");
        let hosted = harness((1024.0, 700.0), crate::i18n::Language::En, session(None), |_| {});
        assert!(hosted.state().grid.last_title.is_none(), "a hosted app never sets the window title");
    }

    #[test]
    fn groups_and_tabs_fit_from_the_first_and_junk_widths_are_harmless() {
        assert_eq!(fit_groups(&[], 100.0), usize::MAX);
        assert_eq!(fit_groups(&[40.0, 40.0], 100.0), usize::MAX);
        assert_eq!(fit_groups(&[40.0, 40.0, 40.0], 100.0), 2);
        assert_eq!(fit_groups(&[120.0, 10.0], 100.0), 0);
        assert_eq!(fit_groups(&[40.0, 0.0, 40.0], 100.0), usize::MAX, "0 = not measured yet");
        assert_eq!(fit_groups(&[f32::NAN, f32::INFINITY, 40.0], 100.0), usize::MAX, "junk widths count as 0");
        assert_eq!(fit_tabs(&[(40.0, false), (40.0, false)], 100.0, 20.0), [true, true]);
        assert_eq!(fit_tabs(&[(40.0, false), (40.0, false), (40.0, false)], 100.0, 20.0), [true, true, false]);
        // The current tab stays even when it comes last.
        assert_eq!(fit_tabs(&[(40.0, false), (40.0, false), (40.0, true)], 100.0, 20.0), [true, false, true]);
        assert_eq!(fit_tabs(&[(f32::NAN, false), (f32::INFINITY, true)], 10.0, 20.0), [true, true]);
    }

    /// File's label keeps 4.5:1 on its faint accent fill, in both themes and with a chosen accent;
    /// so does Share's text on the accent and "Saved" on the row.
    #[test]
    fn file_label_is_readable_on_its_fill() {
        let accents = [
            None,
            Some(Color32::from_rgb(0x4F, 0x46, 0xE5)),
            Some(Color32::from_rgb(0xE1, 0x1D, 0x48)),
            Some(Color32::from_rgb(0xFA, 0xCC, 0x15)),
            Some(Color32::from_rgb(0xB4, 0x53, 0x09)),
        ];
        for base in [Tokens::light(), Tokens::dark()] {
            for accent in accents {
                let t = accent.map_or(base, |c| theme::with_accent(base, c));
                for hovered in [false, true] {
                    let fill = file_fill(&t, hovered);
                    assert_ne!(fill, t.ribbon, "File keeps its tint");
                    let ratio = theme::contrast_ratio(file_ink(&t, fill), fill);
                    assert!(ratio >= 4.5, "{accent:?} hovered {hovered}: {ratio}");
                }
                assert!(theme::contrast_ratio(t.on_accent, t.accent) >= 4.5, "Share's text on the accent");
            }
        }
        for dark in [false, true] {
            let row = if dark { Tokens::dark().ribbon } else { Tokens::light().ribbon };
            assert!(theme::contrast_ratio(saved_color(dark), row) >= 4.5, "Saved, dark {dark}");
        }
    }
}
