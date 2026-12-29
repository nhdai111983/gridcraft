//! NexusOffice: Review › Allow Edit Ranges: the sheet's ranges in a list, and a small window with
//! only the fields of the range being added, changed or unlocked.

use serde_json::{Value as Json, json};

use super::{Dialog, Field, SheetApp};
use crate::nexus_form as form;
use crate::nexus_i18n::t;

const COMMAND: &str = "review.allowEditRanges";

/// The list with New…, Edit…, Delete and Unlock…. A window opened from it comes back to it.
pub(super) fn list(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    let list = app.session.run(COMMAND, json!({})).unwrap_or(Json::Null);
    let ranges = list.as_array().cloned().unwrap_or_default();
    let text = |range: &Json, key: &str| range.get(key).and_then(Json::as_str).unwrap_or_default().to_owned();
    let is = |range: &Json, key: &str| range.get(key).and_then(Json::as_bool) == Some(true);
    ui.label(t(ui, "Ranges that stay editable when the sheet is protected:"));
    let rows: Vec<String> = ranges
        .iter()
        .map(|range| {
            let lock = match (is(range, "password"), is(range, "unlocked")) {
                (true, true) => t(ui, " (password, unlocked)"),
                (true, false) => t(ui, " (password)"),
                (false, _) => "",
            };
            format!("{}: {}{lock}", text(range, "title"), text(range, "range"))
        })
        .collect();
    d.list_index = d.list_index.min(rows.len().saturating_sub(1));
    let list = if rows.is_empty() {
        form::list(ui, "ranges", 130.0, |ui| ui.label(t(ui, "No ranges yet.")));
        None
    } else {
        Some(form::pick_list(ui, "ranges", 130.0, &rows, d.list_index))
    };
    if let Some(row) = list.as_ref().and_then(|list| list.picked) {
        d.list_index = row;
    }
    let selected = ranges.get(d.list_index);
    // The engine refuses changes to a protected sheet's ranges; its reason is said beforehand.
    let free = !app.active_sheet_protected();
    let mut edit = free && list.is_some_and(|list| list.confirmed);
    ui.horizontal(|ui| {
        if ui.add_enabled(free, form::button(t(ui, "New…"))).clicked() {
            app.open_dialog("editRange", json!({}));
        }
        edit |= ui.add_enabled(free && selected.is_some(), form::button(t(ui, "Edit…"))).clicked();
        let delete = ui.add_enabled(free && selected.is_some(), form::button(t(ui, "Delete")));
        let Some(range) = selected else { return };
        if delete.clicked() {
            app.run_or_alert(COMMAND, json!({"action": "delete", "title": text(range, "title")}));
        }
        if is(range, "password") && !is(range, "unlocked") && ui.add(form::button(t(ui, "Unlock…"))).clicked() {
            app.open_dialog("unlockRange", json!({"title": text(range, "title")}));
        }
    });
    if edit && let Some(range) = selected {
        app.open_dialog("editRange", range.clone());
    }
    if !free {
        ui.label(egui::RichText::new(t(ui, "Unprotect the sheet to change its edit ranges.")).small());
    }
    form::buttons(ui, |ui| {
        if ui.add(form::primary(ui, "Close")).clicked() {
            *open = false;
        }
    });
}

/// New Range, or Edit Range when `params` has the `title` of one.
pub(super) fn edit(app: &SheetApp, params: &Json, selection: &str) -> Dialog {
    let Some(title) = params.get("title").and_then(Json::as_str) else {
        let taken = |title: &str| {
            let sheet = app.session.active().and_then(|d| d.wb.active());
            sheet.is_some_and(|sheet| sheet.edit_ranges.iter().any(|range| range.title.eq_ignore_ascii_case(title)))
        };
        let numbered = (1..=10_000).map(|n: u32| app.ui.language.tr_fill("Range{n}", &[("n", &n.to_string())])).find(|title| !taken(title));
        return Dialog::form(
            "editRange",
            "New Range",
            COMMAND,
            vec![
                Field::Text { key: "title", label: "Title:" },
                Field::Text { key: "range", label: "Refers to cells:" },
                Field::Password { key: "password", label: "Range password (optional):" },
            ],
            json!({"action": "add", "title": numbered.unwrap_or_default(), "range": selection}),
        );
    };
    let locked = params.get("password").and_then(Json::as_bool) == Some(true);
    let mut fields = vec![
        Field::Text { key: "newTitle", label: "Title:" },
        Field::Text { key: "range", label: "Refers to cells:" },
        Field::Password { key: "password", label: if locked { "New password (blank keeps the one it has):" } else { "Range password (optional):" } },
    ];
    if locked {
        fields.push(Field::Check { key: "removePassword", label: "Remove the password" });
    }
    let values = json!({"action": "modify", "title": title, "newTitle": title, "range": params.get("range")});
    Dialog::form("editRange", "Edit Range", COMMAND, fields, values)
}

/// Asks the password of the range titled in `params`.
pub(super) fn unlock(params: &Json) -> Dialog {
    let title = params.get("title").and_then(Json::as_str).unwrap_or_default();
    let fields = vec![Field::Note(title.to_owned()), Field::Password { key: "password", label: "Range password:" }];
    Dialog::form("unlockRange", "Unlock Range", COMMAND, fields, json!({"action": "unlock", "title": title}))
}
