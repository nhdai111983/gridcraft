//! NexusOffice: the question before a merge that would drop values. A merged area shows one cell's
//! value and the others are cleared, so every way to merge in the window comes through here
//! ([`SheetApp::run_or_alert`]). A program (control channel, command line, MCP) isn't asked: its
//! answer says how many values were dropped.

use gridcraft_engine::cmd::nexus_merge_loss::would_drop;

use super::{Dialog, Json, SheetApp, json};
use crate::nexus_form as form;

pub(super) const NAME: &str = "mergeValues";

/// Opens the question when command `id` would drop values; whether it did (the merge then waits
/// for the answer).
pub(crate) fn ask(app: &mut SheetApp, id: &str, params: &Json) -> bool {
    if !matches!(id, "home.mergeCenter" | "home.mergeAcross" | "home.mergeCells") {
        return false;
    }
    // A value still being typed counts too. One that can't be entered has its own message.
    if app.settle_drafts().is_err() {
        return true;
    }
    let count = would_drop(&app.session, id, params);
    let Some(d) = app.session.active().filter(|_| count > 0) else { return false };
    // The cells are named, so a click elsewhere while the question is open changes nothing.
    let mut params = params.as_object().cloned().unwrap_or_default();
    params.entry("sheet").or_insert_with(|| json!(d.wb.active().map(|sh| sh.name.clone())));
    params.entry("range").or_insert_with(|| json!(d.selection.ranges.iter().map(|r| r.a1()).collect::<Vec<_>>().join(",")));
    let values = json!({"command": id, "params": params, "count": count, "doc": d.uid});
    app.dialog = Some(Dialog::custom(NAME, "Merge Cells", values));
    true
}

/// What the question says about `count` values.
fn question(lang: crate::i18n::Language, across: bool, count: u64) -> String {
    let text = match (across, count) {
        (false, 1) => "Merging cells only keeps the upper-left value. {count} other value will be lost.",
        (false, _) => "Merging cells only keeps the upper-left value. {count} other values will be lost.",
        (true, 1) => "Merging across only keeps the first value of each row. {count} other value will be lost.",
        (true, _) => "Merging across only keeps the first value of each row. {count} other values will be lost.",
    };
    lang.tr(text).replace("{count}", &count.to_string())
}

pub(super) fn show(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    let text = |d: &Dialog, key: &str| d.values.get(key).and_then(Json::as_str).unwrap_or_default().to_owned();
    let id = text(d, "command");
    let count = d.values.get("count").and_then(Json::as_u64).unwrap_or(0);
    let said = question(app.ui.language, id == "home.mergeAcross", count);
    ui.label(&said);
    let mut merge = false;
    form::buttons(ui, |ui| {
        let main = ui.add(form::primary(ui, "Merge"));
        // The keyboard starts on the main button, and what the question says is read with it.
        if !std::mem::replace(&mut d.focus_initialized, true) {
            main.request_focus();
        }
        ui.ctx().accesskit_node_builder(main.id, |node| node.set_description(said.as_str()));
        merge = main.clicked();
        if ui.add(form::button(crate::nexus_i18n::t(ui, "Cancel"))).clicked() {
            *open = false;
        }
    });
    if !merge {
        return;
    }
    let params = d.values.get("params").cloned().unwrap_or_default();
    // The answer is for the values that were asked about: a program may have changed the sheet,
    // or another workbook come to the front, while the question was open.
    let same = app.session.active().map(|doc| doc.uid) == d.values.get("doc").and_then(Json::as_u64);
    if !same {
        *open = false;
        app.message = Some((d.title.clone(), "The workbook changed while the question was open, so nothing was merged.".into()));
        return;
    }
    let now = would_drop(&app.session, &id, &params) as u64;
    if now > count {
        d.values.insert("count".into(), json!(now));
        return;
    }
    *open = false;
    if let Err(e) = app.run(&id, params) {
        app.message = Some((d.title.clone(), crate::clean_error(&e)));
    }
}
