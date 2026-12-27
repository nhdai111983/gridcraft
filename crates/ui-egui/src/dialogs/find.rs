use egui::Modifiers;

use super::show::ok_cancel;
use super::{Dialog, Json, Key, SheetApp, json};
use crate::nexus_form as form;
use crate::nexus_i18n::t;

/// Draws the Find/Replace form with case, whole-cell and workbook options, requests field focus once, and runs find/replace with the current parameters.
pub(super) fn find(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    // The dialog stays open over the sheet, so Undo and Redo reach the workbook (a Replace All
    // is undone without closing it first); inside a text box they edit the typed text instead.
    // A modal message blocks workbook shortcuts; otherwise use the grid's own shortcut table.
    if app.message.is_none() && !ui.ctx().text_edit_focused() {
        let pressed = ui.input_mut(|i| {
            [(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z), (Modifiers::COMMAND, Key::Z), (Modifiers::COMMAND, Key::Y)]
                .into_iter()
                .find(|&(m, key)| i.consume_key(m, key))
        });
        if let Some((m, key)) = pressed {
            crate::ribbon::shortcut(app, key, m);
        }
    }
    ui.horizontal(|ui| {
        for tab in ["Find", "Replace"] {
            if ui.selectable_label(d.tab == tab, t(ui, tab)).clicked() {
                d.tab = tab.into();
            }
        }
    });
    let mut what = d.values.get("what").and_then(Json::as_str).unwrap_or("").to_string();
    let mut with = d.values.get("with").and_then(Json::as_str).unwrap_or("").to_string();
    // One column for both labels on both tabs, so the fields share their edges and stay in place.
    let (what_label, with_label) = (t(ui, "Find what:"), t(ui, "Replace with:"));
    let labels = form::label_width(ui, &[what_label, with_label]);
    form::row(ui, labels, what_label, |ui, label| {
        let r = ui.add(form::line(&mut what)).labelled_by(label.id);
        // Like Excel, the cursor starts in "Find what" - asked for once, so clicking another field still works.
        if !d.values.contains_key("focused") {
            r.request_focus();
            d.values.insert("focused".into(), json!(true));
        }
    });
    if d.tab == "Replace" {
        form::row(ui, labels, with_label, |ui, label| {
            ui.add(form::line(&mut with)).labelled_by(label.id);
        });
    }
    let mut case = d.values.get("matchCase").and_then(Json::as_bool).unwrap_or(false);
    let mut whole = d.values.get("wholeCell").and_then(Json::as_bool).unwrap_or(false);
    let mut wb = d.values.get("within").and_then(Json::as_str) == Some("workbook");
    // NexusOffice: off in Find, so "cong van" finds "Công văn"; on in Replace, where taking more
    // than what was typed would change the wrong words.
    let marks_key = if d.tab == "Replace" { "replaceMarks" } else { "findMarks" };
    let mut marks = d.values.get(marks_key).and_then(Json::as_bool).unwrap_or(d.tab == "Replace");
    egui::Grid::new("find-options").num_columns(2).spacing([24.0, 4.0]).show(ui, |ui| {
        ui.checkbox(&mut case, t(ui, "Match case"));
        ui.checkbox(&mut whole, t(ui, "Match entire cell contents"));
        ui.end_row();
        ui.checkbox(&mut marks, t(ui, "Match diacritics"));
        ui.checkbox(&mut wb, t(ui, "Within workbook"));
        ui.end_row();
    });
    d.values.insert("what".into(), json!(what));
    d.values.insert("with".into(), json!(with));
    d.values.insert("matchCase".into(), json!(case));
    d.values.insert("wholeCell".into(), json!(whole));
    d.values.insert(marks_key.into(), json!(marks));
    d.values.insert("within".into(), json!(if wb { "workbook" } else { "sheet" }));
    // As in Excel, a selected range (more than one cell) limits the search on the sheet to it.
    // One selected cell, merged or not, searches the sheet, as in Excel.
    let range_selected = app.session.active().is_some_and(|doc| {
        let sel = &doc.selection;
        let one_merged = sel.ranges.len() == 1 && doc.wb.active().and_then(|sh| sh.merge_at(sel.current().start)).is_some_and(|m| m == sel.current());
        !sel.is_single_cell() && !one_merged
    });
    let within = if wb {
        "workbook"
    } else if range_selected {
        "selection"
    } else {
        "sheet"
    };
    let base = json!({"what": what, "matchCase": case, "wholeCell": whole, "matchDiacritics": marks, "within": within});
    // Find Next (which Enter presses), Find All, Replace, Replace All.
    form::buttons(ui, |ui| {
        if ui.add(form::primary(ui, t(ui, "Find Next"))).clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
            if let Err(e) = app.run("edit.find", base.clone()) {
                app.message = Some(("Find and Replace".into(), crate::clean_error(&e)));
            }
            app.grid.ensure_visible = true;
        }
        if ui.add(form::button(t(ui, "Find All"))).clicked() {
            let mut p = base.clone();
            p["all"] = json!(true);
            // NexusOffice: no match is said, as Find Next says it, rather than showing nothing.
            match app.run("edit.find", p) {
                Ok(r) => d.result = Some(r),
                Err(e) => {
                    d.result = None;
                    app.message = Some(("Find and Replace".into(), crate::clean_error(&e)));
                }
            }
        }
        if d.tab == "Replace" {
            if ui.add(form::button(t(ui, "Replace"))).clicked() {
                let mut p = base.clone();
                p["with"] = json!(with);
                p["all"] = json!(false);
                // NexusOffice: a refused replacement (a protected sheet) or no further match is said,
                // not dropped.
                let replaced = app.run("edit.replace", p).and_then(|_| app.run("edit.find", base.clone()));
                if let Err(e) = replaced {
                    app.message = Some(("Find and Replace".into(), crate::clean_error(&e)));
                }
            }
            if ui.add(form::button(t(ui, "Replace All"))).clicked() {
                let mut p = base.clone();
                p["with"] = json!(with);
                p["all"] = json!(true);
                match app.run("edit.replace", p) {
                    Ok(r) => app.toast = Some((format!("All done. We made {} replacements.", r["replaced"]), crate::now_ms())),
                    Err(e) => app.message = Some(("Find and Replace".into(), crate::clean_error(&e))),
                }
            }
        }
        // NexusOffice: a way out in the row, last, as in every dialog.
        if ui.add(form::button(t(ui, "Close"))).clicked() {
            *open = false;
        }
    });
    if let Some(r) = &d.result
        && let Some(list) = r["results"].as_array()
    {
        ui.separator();
        ui.label(crate::i18n::current(ui.ctx()).tr_fill("{count} cell(s) found", &[("count", &list.len().to_string())]));
        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for item in list {
                let label = format!(
                    "{}  {}  {}",
                    item["sheet"].as_str().unwrap_or(""),
                    item["cell"].as_str().unwrap_or(""),
                    item["value"].as_str().unwrap_or("")
                );
                if ui.selectable_label(false, label).clicked() {
                    if let Some(s) = item["sheet"].as_str() {
                        let _ = app.run("sheet.activate", json!({"sheet": s}));
                    }
                    let _ = app.run("selection.set", json!({"cell": item["cell"]}));
                    app.grid.ensure_visible = true;
                }
            }
        });
    }
}

/// What the Go To dialog lists: the named ranges of every sheet, then the references gone to
/// before, newest first.
pub(super) fn go_to_entries(app: &SheetApp) -> Vec<String> {
    app.session
        .active()
        .map(|doc| {
            let mut v = gridcraft_engine::cmd::edit::go_to_names(&doc.wb, doc.wb.active_sheet());
            v.extend(doc.go_to_recent.iter().cloned());
            v
        })
        .unwrap_or_default()
}

/// Draws a virtualized name/reference list and editable reference field, links to Go To Special, and confirms with `edit.goTo`.
pub(super) fn go_to(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool) {
    let lang = app.ui.language;
    let entries: Vec<String> =
        d.result.as_ref().and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(str::to_owned).collect()).unwrap_or_default();
    let current = d.values.get("reference").and_then(Json::as_str).unwrap_or("").to_string();
    // A workbook can hold thousands of names: only the rows in view are laid out.
    let gap = std::mem::take(&mut ui.spacing_mut().item_spacing.y);
    egui::ScrollArea::vertical().max_height(160.0).auto_shrink([false, true]).show_rows(ui, form::ROW_H, entries.len(), |ui, rows| {
        for n in entries.get(rows).unwrap_or_default() {
            let resp = ui.selectable_label(current == *n, n);
            if resp.clicked() || resp.double_clicked() {
                d.values.insert("reference".into(), json!(n));
            }
            if resp.double_clicked() {
                *confirm = true;
            }
        }
    });
    ui.spacing_mut().item_spacing.y = gap;
    let mut r = d.values.get("reference").and_then(Json::as_str).unwrap_or("").to_string();
    let label = lang.tr("Reference:");
    form::row(ui, form::label_width(ui, &[label]), label, |ui, label| {
        ui.add(form::line(&mut r)).labelled_by(label.id).request_focus();
    });
    d.values.insert("reference".into(), json!(r.clone()));
    if ui.button(t(ui, "Special…")).clicked() {
        app.open_dialog("goToSpecial", json!({}));
        return;
    }
    let mut open = true;
    ok_cancel(ui, confirm, &mut open);
    if *confirm {
        app.run_or_alert("edit.goTo", json!({"reference": r, "record": true}));
        app.grid.ensure_visible = true;
    }
    if !open {
        *confirm = true;
    }
}
