use super::about::about;
use super::analysis::{analysis_toolpak, cancel_solver_options, goal_seek, in_solver_options, solver, solver_results};
use super::charts::{recommended_charts, select_data};
use super::command_search::command_search;
use super::cond_format_rules::manage_rules;
use super::data::{advanced_filter_form, data_validation_form, sort};
use super::find::{find, go_to};
use super::format_cells::format_cells;
use super::insert_function::insert_function;
use super::names::{name_manager, paste_name};
use super::nexus_cf;
use super::paste::{paste_special, paste_special_shortcuts};
use super::ref_edit::{RefLabel, SHEET_DELETED, end_pick, home_sheet_deleted, place_window, range_box, ref_edit, takes_range, window_shown};
use super::spelling::spelling;
use super::zoom::zoom;
use super::{Dialog, Field, Json, Key, RefPick, SheetApp, json, vec2};
use crate::nexus_form as form;
use crate::nexus_i18n::{t, tf};
use gridcraft_engine::model::PageOrder;

/// NexusOffice's own forms: what their fields mean to their commands.
fn nexus_params(d: &Dialog, v: &mut Json) {
    match d.name.as_str() {
        "diagram" => diagram_items(d, v),
        "scenarioAdd" => {
            if let Some(m) = v.as_object_mut() {
                super::nexus_whatif::scenario_values(m);
            }
        }
        _ => {
            let table = v.get("table").and_then(Json::as_f64).filter(|n| *n >= 1.0).map(|n| n.round() as u64);
            v["table"] = table.map_or(Json::Null, |n| json!(n));
        }
    }
}

/// NexusOffice: Insert › Diagram's items, one per `;`.
fn diagram_items(d: &Dialog, v: &mut Json) {
    let text = d.values.get("itemsText").and_then(Json::as_str).unwrap_or_default();
    v["items"] = Json::Array(text.split(';').map(str::trim).filter(|t| !t.is_empty()).map(|t| json!(t)).collect());
    if let Some(m) = v.as_object_mut() {
        m.remove("itemsText");
    }
}

/// Builds the command params from form values for dialogs that need translation.
/// The parameters OK sends to the dialog's command: its field values, reshaped per dialog.
/// Unchanged hyperlink display text is omitted so its number or formula stays intact.
pub(crate) fn build_params(d: &Dialog) -> Json {
    let mut v = Json::Object(d.values.clone());
    match d.name.as_str() {
        "insertLink" => {
            if d.original_link_text.as_deref().is_some_and(|text| d.values.get("text").and_then(Json::as_str) == Some(text))
                && let Some(m) = v.as_object_mut()
            {
                m.remove("text");
            }
        }
        "advancedFilter" => {
            if let Some(m) = v.as_object_mut() {
                m.remove("action");
                if d.values.get("action").and_then(Json::as_str) != Some("copy") {
                    m.remove("copyTo");
                }
                if m.get("criteria").and_then(Json::as_str).is_some_and(|s| s.trim().is_empty()) {
                    m.remove("criteria");
                }
            }
        }
        "dataValidation" => {
            let kind = d.values.get("type").and_then(Json::as_str).unwrap_or("any");
            let operator = d.values.get("operator").and_then(Json::as_str).unwrap_or("between");
            if let Some(m) = v.as_object_mut() {
                if !matches!(operator, "between" | "notBetween") || matches!(kind, "any" | "list" | "custom") {
                    m.remove("formula2");
                }
                if matches!(kind, "any" | "list" | "custom") {
                    m.remove("operator");
                }
                if kind == "any" {
                    m.remove("formula1");
                }
                if kind != "list" {
                    m.remove("dropdown");
                }
            }
        }
        "textToColumns" => {
            let mut delims = Vec::new();
            for (k, c) in [("tab", "\t"), ("semicolon", ";"), ("comma", ","), ("space", " ")] {
                if d.values.get(k).and_then(Json::as_bool) == Some(true) {
                    delims.push(json!(c));
                }
            }
            v["delimiters"] = Json::Array(delims);
        }
        "diagram" | "scenarioAdd" | "fromWeb" => nexus_params(d, &mut v),
        "moveSheet" => super::nexus_lists::move_sheet_params(d, &mut v),
        "consolidate" => super::nexus_consolidate::params(&mut v),
        "removeDuplicates" | "subtotal" => {
            if let Some(t) = d.values.get("columnsText").and_then(Json::as_str).filter(|t| !t.trim().is_empty()) {
                v["columns"] = Json::Array(t.split(',').map(|c| json!(c.trim().to_ascii_uppercase())).collect());
            }
        }
        "editRange" | "unlockRange" => {
            if let Some(m) = v.as_object_mut() {
                // Blank fields mean "unchanged"; the check box clears a password.
                m.retain(|_, x| x.as_str().is_none_or(|s| !s.trim().is_empty()));
                if m.remove("removePassword").and_then(|x| x.as_bool()) == Some(true) {
                    m.insert("password".into(), json!(""));
                }
            }
        }
        "cfQuick" => v = nexus_cf::params(d),
        "series" => {
            if let Some(s) = d.values.get("stop").and_then(Json::as_str).and_then(|s| s.parse::<f64>().ok()) {
                v["stop"] = json!(s);
            } else if let Some(m) = v.as_object_mut() {
                m.remove("stop");
            }
        }
        "defineName" => {
            if let Some(m) = v.as_object_mut() {
                for key in ["scope", "oldScope"] {
                    if m.get(key).and_then(Json::as_str).is_some_and(|v| v == "Workbook" || v == crate::i18n::Language::Vi.tr("Scope|Workbook")) {
                        m.remove(key);
                    }
                }
            }
        }
        "pageSetup" => {
            // NexusOffice: a Vietnamese region shows the margins in centimetres (`unitCm`); the
            // command takes inches.
            let cm = v.as_object_mut().and_then(|m| m.remove("unitCm")).and_then(|x| x.as_bool()) == Some(true);
            let per_inch = if cm { 2.54 } else { 1.0 };
            // A margin dragged below zero is zero, as the Margins command makes it (Page Setup
            // refuses negative margins from other callers).
            for key in ["left", "right", "top", "bottom", "header", "footer"] {
                if let Some(value) = d.values.get(key).and_then(Json::as_f64) {
                    v[key] = json!((value / per_inch).max(0.0));
                }
            }
            super::nexus_page_setup::params(&mut v);
        }
        // NexusOffice: "tự động" is the Vietnamese spelling of `auto`.
        "forecastSheet" => {
            if let Some(m) = v.as_object_mut()
                && m.get("seasonality").and_then(Json::as_str).is_some_and(|x| x.trim() == crate::i18n::Language::Vi.tr("Seasonality|auto"))
            {
                m.insert("seasonality".into(), json!("auto"));
            }
        }
        _ => {}
    }
    v
}

/// Takes and draws the active dialog, dispatches its body by name, consumes picture-inbox results, runs OK/confirm commands, handles Esc/close and restores the back-dialog stack.
pub fn show(app: &mut SheetApp, ctx: &egui::Context) {
    // NexusOffice: as a tab of the NexusOffice window, Save Changes is the prompt every Nexus app
    // shows (`nexus_save` draws it and keeps it).
    let Some(mut d) = app.dialog.take().and_then(|d| super::nexus_save::other_than_embedded_prompt(app, ctx, d)) else { return };
    let home = app.ui_window();
    // The macro step editor is a large resizable window of its own.
    if d.name == "macroEditor" {
        let mut open = true;
        crate::macro_editor::window(app, ctx, &mut d, &mut open);
        if !open {
            app.macros.editor = None;
            app.grid.macro_overlay = None;
        } else if app.ui_window() != home {
            // Something run from the editor switched windows: the editor stays in its own.
            app.return_dialog(home, d);
        } else {
            app.dialog = Some(d);
        }
        return;
    }
    if d.name == "pasteSpecial" {
        paste_special_shortcuts(&mut d, ctx);
    }
    crate::nexus_kept::fill(&mut d, &app.ui.kept_choices);
    let mut open = true;
    let mut win_open = true;
    let mut confirm = false;
    let width = match d.name.as_str() {
        "formatCells" => 560.0,
        "about" => 820.0,
        "insertFunction" | "commandSearch" | "nameManager" | "manageRules" | "journal" | "agents" | "equation" => 520.0,
        "macros" => 500.0,
        "recommendedCharts" => 600.0,
        "analysisToolPak" => 420.0,
        "solver" => 460.0,
        "find" => 520.0,
        "assignAction" => 440.0,
        "zoom" => 220.0,
        "pageSetup" => super::nexus_page_setup::width(app, ctx),
        "pasteSpecial" => 480.0,
        _ => 380.0,
    };
    let window_id = egui::Id::unique("dialog").with(&d.name);
    let window = egui::Window::new(form::title(ctx, app.ui.language.tr(&d.title)))
        .id(window_id)
        .collapsible(false)
        .resizable(false)
        .default_width(width - 2.0 * f32::from(form::MARGIN))
        // A default position, not an anchor: egui anchors can't be dragged, and dialogs move by their title bar.
        .pivot(egui::Align2::CENTER_CENTER)
        .default_pos(ctx.content_rect().center() + vec2(0.0, -40.0))
        .open(&mut win_open);
    let window = match d.name.as_str() {
        "insertPicture" => window.default_height(240.0),
        "advancedFilter" => window.default_height(0.0),
        _ => window,
    };
    let window = super::sort_dialog::window(window, &d.name, ctx, app.ui.language);
    let (window, collapsed) = place_window(app, ctx, &mut d, window, window_id);
    let shown = window.show(ctx, |ui| form::body(ui, |ui| {
            if let Some(key) = &collapsed {
                let title = d.title.clone();
                ref_edit(app, ui, &mut d, key, RefLabel::Named(&title), (width - 40.0).min(380.0));
                return;
            }
            let inner = width - 2.0 * f32::from(form::MARGIN);
            ui.set_min_width(inner);
            // Sort is resized by hand; the others keep one width, which their fields fill.
            if d.name != "sort" {
                ui.set_max_width(inner);
            }
            match d.name.as_str() {
                "formatCells" => format_cells(app, ui, &mut d, &mut confirm),
                "dataValidation" => data_validation_form(app, ui, &mut d, &mut confirm, &mut open),
                "advancedFilter" => advanced_filter_form(app, ui, &mut d, &mut confirm, &mut open),
                "insertFunction" => insert_function(app, ui, &mut d, &mut confirm),
                "find" => {
                    find(app, ui, &mut d, &mut open);
                    crate::nexus_kept::keep(&d, &mut app.ui.kept_choices);
                }
                "goTo" => go_to(app, ui, &mut d, &mut confirm),
                super::nexus_merge::NAME => super::nexus_merge::show(app, ui, &mut d, &mut open),
                "zoom" => zoom(ui, &mut d, &mut confirm, &mut open),
                "sort" => sort(app, ui, &mut d, &mut confirm),
                "nameManager" => name_manager(app, ui, &mut d, &mut open),
                "pasteName" => paste_name(app, ui, &mut d, &mut confirm, &mut open),
                "manageRules" => manage_rules(app, ui),
                "recommendedCharts" => recommended_charts(app, ui, &mut d, &mut confirm, &mut open),
                "selectData" => select_data(app, ui, &mut d, &mut confirm, &mut open),
                "commandSearch" => command_search(app, ui, &mut d, &mut confirm),
                "scenarioManager" => super::nexus_whatif::scenario_manager(app, ui, &mut d, &mut open),
                "goalSeek" => goal_seek(app, ui, &mut d, &mut confirm, &mut open),
                "equation" => crate::equation::editor(app, ui, &mut d, &mut confirm, &mut open),
                "pasteSpecial" => paste_special(app, ui, &mut d, &mut confirm, &mut open),
                "analysisToolPak" => analysis_toolpak(app, ui, &mut d, &mut confirm, &mut open),
                "solver" => solver(app, ui, &mut d, &mut confirm, &mut open),
                "solverResults" => solver_results(app, ui, &mut d, &mut open),
                "spelling" => spelling(app, ui, &mut d, &mut open),
                "assignAction" => crate::control_ui::assign_dialog(app, ui, &mut d, &mut open),
                "formatControl" => crate::control_ui::format_dialog(app, ui, &mut d, &mut open),
                "controlQuestion" => crate::control_ui::question_dialog(app, ui, &mut d, &mut open),
                "agents" => {
                    // NexusOffice: in the interface's language.
                    ui.label(crate::nexus_i18n::t(ui, "Nexus Sheet is fully drivable by agents. Every menu item, button and gesture is a command:"));
                    ui.add_space(4.0);
                    ui.monospace("nexus-sheet --control 7979           # JSON-lines control channel\nnexus-sheet-cli mcp --connect 7979   # MCP bridged to this window\nnexus-sheet-cli mcp                  # headless MCP server");
                    ui.add_space(4.0);
                    ui.label(crate::nexus_i18n::tf(
                        ui,
                        "{} engine commands are available. See docs/mcp.md and docs/control-protocol.md.",
                        &[&gridcraft_engine::command_specs().len().to_string()],
                    ));
                }
                "about" => about(ui, &mut d),
                // NexusOffice: labelled, translated (QC-SHT-08).
                "journal" => crate::nexus_reports::journal(ui, &app.session.journal),
                "macros" => crate::macro_ui::macros_dialog(app, ui, &mut d, &mut open),
                "recordMacro" => crate::macro_ui::record_dialog(app, ui, &mut d, &mut open),
                "statistics" | "accessibility" | "errorChecking" | "evaluateFormula" | "comments" => {
                    let r = if d.name == "comments" {
                        app.session.active().and_then(|doc| doc.wb.active().map(|s| json!(s.comments.iter().map(|(c, m)| json!({"cell": c.a1(), "author": m.author, "text": m.text})).collect::<Vec<_>>())))
                    } else {
                        d.result.clone()
                    };
                    // NexusOffice: labelled, translated (QC-SHT-08).
                    crate::nexus_reports::report(ui, &d.name, &r.unwrap_or(Json::Null));
                }
                "insertPicture" => {
                    // A private inbox dies with this dialog; late browser results
                    // cannot affect a later picture choice or another workbook.
                    let arrived = d.picture_inbox.as_ref().and_then(|inbox| {
                        inbox.lock().unwrap_or_else(std::sync::PoisonError::into_inner).pop()
                    });
                    if let Some((name, bytes)) = arrived {
                        d.picture_inbox = None;
                        if bytes.len() > 16 * 1024 * 1024 {
                            app.message = Some((d.title.clone(), "Choose a PNG, JPEG or BMP no larger than 16 MB.".into()));
                        } else {
                            d.values.remove("path");
                            d.values.insert("alt".into(), json!(name));
                            d.values.insert("base64".into(), json!(gridcraft_engine::io::base64_encode(&bytes)));
                        }
                    }
                    if app.services.pick_picture_async.is_some() {
                        let name = d.values.get("alt").and_then(Json::as_str).unwrap_or(t(ui, "No picture selected"));
                        ui.label(name);
                    } else {
                        ui.label(t(ui, "Picture file path (PNG, JPEG or BMP):"));
                        let mut path = d.values.get("path").and_then(Json::as_str).unwrap_or("").to_string();
                        if ui.add(form::line(&mut path)).changed() {
                            d.values.remove("base64");
                            d.values.insert("path".into(), json!(path));
                        }
                    }
                    if (app.services.pick_picture.is_some() || app.services.pick_picture_async.is_some()) && ui.button(t(ui, "Browse…")).clicked() {
                        if let Some(start) = &app.services.pick_picture_async {
                            let inbox = crate::Inbox::default();
                            start(inbox.clone());
                            d.picture_inbox = Some(inbox);
                        } else if let Some(pick) = &app.services.pick_picture
                            && let Some(path) = pick()
                        {
                            d.values.remove("base64");
                            let alt = std::path::Path::new(&path).file_name().and_then(std::ffi::OsStr::to_str).unwrap_or("");
                            d.values.insert("alt".into(), json!(alt));
                            d.values.insert("path".into(), json!(path));
                        }
                    }
                    ui.label(t(ui, "Description (optional):"));
                    let mut alt = d.values.get("alt").and_then(Json::as_str).unwrap_or("").to_string();
                    if ui.add(form::line(&mut alt)).changed() {
                        d.values.insert("alt".into(), json!(alt));
                    }
                    if d.values.get("placement").and_then(Json::as_str) == Some("cell") {
                        ui.label(egui::RichText::new(t(ui, "Fits inside the selected cell and moves with its content.")).small());
                    }
                    ok_cancel(ui, &mut confirm, &mut open);
                }
                "pickList" => {
                    let items: Vec<String> = app
                        .session
                        .active()
                        .and_then(|doc| {
                            let sh = doc.wb.active()?;
                            let a = doc.selection.active;
                            let mut seen = std::collections::BTreeSet::new();
                            let mut r = a.row;
                            while r > 0 && !sh.value(gridcraft_engine::core::CellRef::new(r - 1, a.col)).is_empty() {
                                r -= 1;
                                seen.insert(sh.value(gridcraft_engine::core::CellRef::new(r, a.col)).display());
                            }
                            Some(seen.into_iter().collect())
                        })
                        .unwrap_or_default();
                    for it in items {
                        if ui.button(&it).clicked() {
                            app.run_or_alert("cell.set", json!({"input": it}));
                            open = false;
                        }
                    }
                }
                "saveCopy" => {
                    let fmt = d.values.get("format").and_then(Json::as_str).unwrap_or("xlsx").to_string();
                    ui.label(tf(ui, "Save a copy as .{}", &[&fmt]));
                    let mut path = d.values.get("path").and_then(Json::as_str).unwrap_or("").to_string();
                    ui.add(form::line(&mut path));
                    d.values.insert("path".into(), json!(path.clone()));
                    ok_cancel(ui, &mut confirm, &mut open);
                    if confirm {
                        save_copy(app, &fmt, path);
                    }
                }
                "saveChanges" => {
                    // NexusOffice: the question and its buttons in the interface's language.
                    let lang = app.ui.language;
                    let title = d.values.get("title").and_then(Json::as_str).unwrap_or("this workbook");
                    ui.label(lang.tr("Do you want to save the changes you made to {title}?").replace("{title}", title));
                    let quitting = d.values.get("quit").and_then(Json::as_bool) == Some(true);
                    form::buttons(ui, |ui| {
                        // In the order of the other NexusOffice save prompt.
                        for (label, answer) in
                            [("Save", crate::SaveAnswer::Save), ("Don't Save", crate::SaveAnswer::DontSave), ("Cancel", crate::SaveAnswer::Cancel)]
                        {
                            let text = lang.tr(label);
                            let button = if label == "Save" { form::primary(ui, text) } else { form::button(text) };
                            if ui.add(button).clicked() && app.answer_save_changes(answer, quitting, ui.ctx()) {
                                open = false;
                            }
                        }
                    });
                }
                "start" => {
                    ui.heading(t(ui, "Start a new workbook"));
                    ui.horizontal_wrapped(|ui| {
                        if ui.button(t(ui, "Blank workbook")).clicked() {
                            app.run_or_alert("file.new", json!({}));
                            open = false;
                        }
                        for (n, name) in gridcraft_engine::sample::SAMPLES {
                            if ui.button(t(ui, name)).clicked() {
                                app.run_or_alert("file.new", json!({"sample": n}));
                                open = false;
                            }
                        }
                    });
                    ui.separator();
                    ui.label(egui::RichText::new(t(ui, "Recent")).strong());
                    for path in app.ui.recent.clone() {
                        if ui.link(&path).clicked() {
                            app.open_path(&path);
                            open = false;
                        }
                    }
                    if ui.button(t(ui, "Open…")).clicked() {
                        app.open_dialog("open", json!({}));
                        open = false;
                    }
                }
                _ => form_dialog(app, ui, &mut d, &mut confirm, &mut open),
            }
            // NexusOffice: a dialog that only shows something ends with Close, as the others end
            // with their buttons.
            if matches!(
                d.name.as_str(),
                "manageRules" | "agents" | "about" | "journal" | "statistics" | "accessibility" | "errorChecking" | "evaluateFormula" | "comments"
            ) {
                form::buttons(ui, |ui| {
                    if ui.add(form::primary(ui, "Close")).clicked() {
                        open = false;
                    }
                });
            }
        }));
    window_shown(ctx, &mut d, collapsed.is_some(), shown.map(|r| r.response.rect));
    // Hyperlinks inside dialogs (About ▸ Contributors) open through the host's `open_url`, since
    // the native shell has no browser integration of its own.
    if let Some(open_url) = &app.services.open_url {
        let urls: Vec<String> = ctx.output_mut(|o| {
            let mut urls = vec![];
            o.commands.retain(|c| match c {
                egui::OutputCommand::OpenUrl(u) => {
                    urls.push(u.url.clone());
                    false
                }
                _ => true,
            });
            urls
        });
        for u in urls {
            open_url(&u);
        }
    }
    if ctx.input(|i| i.key_pressed(Key::Escape)) || !win_open {
        // In Solver Options, Escape (or closing the window) cancels the options only.
        if in_solver_options(&d) {
            cancel_solver_options(&mut d);
        } else {
            open = false;
        }
    }
    if confirm && d.name == "insertPicture" && d.picture_target != app.view_key() {
        app.message = Some((d.title.clone(), "Return to the original worksheet to insert this picture, or cancel and choose another cell.".into()));
        confirm = false;
    }
    if confirm && d.name == "openLink" {
        confirm = false;
        if confirm_open_link(app, &d) {
            open = false;
        }
    }
    if confirm && d.command.is_some() && home_sheet_deleted(app, &mut d) {
        // References without a sheet name would land on whichever sheet is shown now.
        app.message = Some((d.title.clone(), SHEET_DELETED.into()));
        confirm = false;
    }
    if confirm && let Err(e) = end_pick(app, &mut d) {
        // References without a sheet name mean the sheet the dialog was opened on: when it can't
        // be shown again (a text-box draft on the picked sheet could not be saved), the command
        // would read them against the wrong sheet, so it doesn't run and the dialog stays.
        app.message = Some((d.title.clone(), crate::clean_error(&e)));
        confirm = false;
    }
    if confirm && let Some(cmd) = d.command {
        let mut params = build_params(&d);
        // NexusOffice: numbers and dates typed in these dialogs are in the interface's regional format.
        super::nexus_locale::add_locale(app, cmd, &mut params);
        match app.run(cmd, params) {
            Ok(r) => {
                open = false;
                super::nexus_lists::say_removed(app, &d, &r);
                if d.name == "solver" {
                    app.open_dialog("solverResults", r);
                } else if d.name == "openPassword" {
                    let path = d.values.get("path").and_then(Json::as_str).map(str::to_string);
                    app.after_open(path.as_deref(), &r);
                }
            }
            // Data Analysis asks before replacing data in its output range.
            Err(e) if d.name == "analysisToolPak" && e.contains(gridcraft_engine::cmd::analysis::OVERWRITE_ERROR) => {
                d.values.insert("askOverwrite".into(), json!(true));
            }
            // A wrong password: say so, clear the field and stay open for another try.
            Err(e) if d.name == "openPassword" => {
                d.values.insert("password".into(), json!(""));
                app.message = Some((d.title.clone(), crate::clean_error(&e)));
            }
            Err(e) => app.message = Some((d.title.clone(), crate::clean_error(&e))),
        }
    } else if confirm {
        open = false;
    }
    if !open
        && !confirm
        && let Err(e) = end_pick(app, &mut d)
    {
        // Cancelled or closed: back to the sheet and selection from before picking. A confirmed
        // OK went back before its command ran, and stays where the command left things (Data
        // Analysis shows the report sheet it added). When the dialog's sheet can't be shown
        // again (a text-box draft on the picked sheet could not be saved), Cancel still closes
        // the dialog, since there is no command left to protect: the reason is shown, and the
        // draft and the selection stay where they are for the person to deal with. A script's
        // `ui.dialog.cancel` gets the error instead and keeps the dialog, so it can act on it.
        app.message = Some((d.title.clone(), crate::clean_error(&e)));
    }
    if app.ui_window() != home {
        // A command run from the dialog switched windows: whatever it opened shows in the new
        // window, and this dialog (or the one it returns to) stays in its own.
        let keep = if open { Some(d) } else { d.back.take().map(|b| *b) };
        if let Some(keep) = keep {
            app.return_dialog(home, keep);
        }
        return;
    }
    if let Some(child) = app.dialog.as_mut() {
        // The body opened another dialog (Name Manager › New…). It takes over; this one waits
        // behind it and comes back when it closes, as Excel returns to the Name Manager. Go To
        // hands over to Go To Special for good, as in Excel.
        if open && d.name != "goTo" {
            child.back = Some(Box::new(d));
        } else if child.back.is_none() {
            child.back = d.back.take();
        }
        return;
    }
    if open {
        app.dialog = Some(d);
    } else if let Some(back) = d.back.take() {
        app.dialog = Some(*back);
    }
}

/// OK in Open Hyperlink; returns whether the prompt closes. A pass that carries control-channel
/// input (`ui.key`, `ui.click`, `ui.drag`) can't say yes for the user (#2181): the link stays
/// unopened and the prompt open, with a message. Real input in that same pass is refused too, so
/// the user just presses OK again.
pub(super) fn confirm_open_link(app: &mut SheetApp, d: &Dialog) -> bool {
    if app.synthetic_pending {
        app.message = Some((d.title.clone(), SYNTHETIC_LINK_CONFIRM.into()));
        return false;
    }
    if let Err(e) = open_confirmed_link(app, d) {
        app.message = Some((d.title.clone(), crate::clean_error(&e)));
    }
    true
}

/// Why Open Hyperlink ignored an OK that arrived with synthetic control-channel input.
pub(super) const SYNTHETIC_LINK_CONFIRM: &str = "Synthetic input from the control channel can't open a link: press OK yourself to open it.";

/// The user pressed OK in Open Hyperlink: opens the address the prompt showed (`d.link`), never
/// one a caller edited into its values afterwards.
pub(super) fn open_confirmed_link(app: &mut SheetApp, d: &Dialog) -> Result<(), String> {
    let url = d.link.as_deref().unwrap_or_default();
    let r = app.session.open_confirmed_link(url).map(|_| ()).map_err(|e| e.to_string());
    app.after_engine();
    r
}

pub(super) fn ok_cancel(ui: &mut egui::Ui, confirm: &mut bool, open: &mut bool) {
    form::buttons(ui, |ui| ok_cancel_around(ui, confirm, open, |_, _| {}));
}

/// OK and Cancel in a button row, with what `between` adds between them.
pub(super) fn ok_cancel_around(ui: &mut egui::Ui, confirm: &mut bool, open: &mut bool, between: impl FnOnce(&mut egui::Ui, &mut bool)) {
    let lang = crate::i18n::current(ui.ctx());
    let ok = ui.add(form::primary(ui, format!("   {}   ", lang.tr("OK"))));
    if ok.clicked() || ui.input(|i| i.key_pressed(Key::Enter)) {
        *confirm = true;
    }
    between(ui, confirm);
    if ui.add(form::button(format!(" {} ", lang.tr("Cancel")))).clicked() {
        *open = false;
    }
}

fn form_dialog(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    match d.name.as_str() {
        // NexusOffice: these pick from the workbook's sheets, columns and settings.
        "moveSheet" => super::nexus_lists::move_sheet(app, ui, d, confirm, open),
        "removeDuplicates" => super::nexus_lists::duplicates(app, ui, d, confirm, open),
        "consolidate" => super::nexus_consolidate::show(app, ui, d, confirm, open),
        "allowEditRanges" => super::nexus_edit_ranges::list(app, ui, d, open),
        "pageSetup" => super::nexus_page_setup::show(app, ui, d, confirm, open),
        _ => {
            form_fields(app, ui, d);
            ok_cancel(ui, confirm, open);
        }
    }
}

/// Gives keyboard focus to the first text or number field the first time a form is drawn. A
/// focused number field is in typing mode with its value selected, so Alt+H, O, W then 12 and
/// Enter sets the width, as in Excel.
/// Keeps asking until the field really has focus: a new window's first frame is an invisible
/// sizing pass where a focus request is ignored.
pub(super) fn take_first_focus(d: &mut Dialog, r: &egui::Response) {
    if !d.focus_first_field {
        return;
    }
    if !r.has_focus() {
        r.request_focus();
        return;
    }
    // Focus has landed, and the field is now a text box: select its whole value so typing
    // replaces it (the field's own select-on-focus fired before it was a text box).
    let mut state = egui::text_edit::TextEditState::load(&r.ctx, r.id).unwrap_or_default();
    let all = egui::text::CCursorRange::two(egui::text::CCursor::new(0), egui::text::CCursor::new(usize::MAX / 2));
    state.cursor.set_char_range(Some(all));
    state.store(&r.ctx, r.id);
    d.focus_first_field = false;
}

/// Keeps a picking formula box's caret, and gives it the keyboard back after a grid click put a
/// reference in it (the click took the focus), its caret after the reference.
fn track_pick(pick: &mut RefPick, r: &egui::Response, typed: bool) {
    if typed {
        pick.point = None;
    }
    if pick.refocus {
        let mut state = egui::text_edit::TextEditState::load(&r.ctx, r.id).unwrap_or_default();
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(pick.caret))));
        state.store(&r.ctx, r.id);
        r.request_focus();
        pick.refocus = false;
    } else if r.has_focus()
        && let Some(range) = egui::text_edit::TextEditState::load(&r.ctx, r.id).and_then(|state| state.cursor.char_range())
    {
        pick.caret = range.primary.index.into();
    }
}

/// Draws a dialog's `fields`, editing its values.
pub(super) fn form_fields(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog) {
    // Field labels, choices and notes are English source strings, translated as they are drawn.
    let lang = crate::i18n::current(ui.ctx());
    // Number fields stand in one column, whatever the length of their labels.
    let numbers: Vec<&str> = d.fields.iter().filter_map(|f| if let Field::Number { label, .. } = f { Some(lang.tr(label)) } else { None }).collect();
    let number_labels = form::label_width(ui, &numbers);
    let label_gap = 4.0;
    // NexusOffice: one field asks for the keyboard; two of them took it from each other for good.
    let first = super::ref_edit::first_field(d);
    ui.vertical(|ui| {
        for f in d.fields.clone() {
            match f {
                Field::Text { key, label } => {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = label_gap;
                        let label = ui.label(lang.tr(label));
                        if d.name == "defineName" && key == "scope" {
                            return super::nexus_lists::scope(app, ui, d, label.id);
                        }
                        if takes_range(d, key) {
                            return range_box(app, ui, d, key, label.id);
                        }
                        let mut s = d
                            .values
                            .get(key)
                            .map(|v| v.as_str().map(str::to_string).unwrap_or_else(|| if v.is_null() { String::new() } else { v.to_string() }))
                            .unwrap_or_default();
                        // A link's display text is one line, like its address under it.
                        let multiline = key == "text" && !matches!(d.name.as_str(), "insertLink" | "cfQuick");
                        let r = if multiline {
                            ui.add(egui::TextEdit::multiline(&mut s).desired_rows(4).desired_width(f32::INFINITY).margin(vec2(8.0, 4.0)))
                                .labelled_by(label.id)
                        } else {
                            ui.add(form::line(&mut s)).labelled_by(label.id)
                        };
                        if first == Some(key) {
                            take_first_focus(d, &r);
                        }
                        if r.changed() {
                            d.values.insert(key.into(), json!(s));
                        }
                        if let Some(pick) = d.pick.as_mut().filter(|pick| pick.key == key) {
                            track_pick(pick, &r, r.changed());
                        }
                    });
                }
                Field::Ref { key, label } => {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = label_gap;
                        let l = ui.label(lang.tr(label));
                        ref_edit(app, ui, d, key, RefLabel::By(l.id), ui.available_width());
                    });
                }
                Field::Password { key, label } => {
                    // Masked as typed (Excel shows dots); "Show password" reveals it on purpose.
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = label_gap;
                        let label = ui.label(lang.tr(label));
                        let mut s = d.values.get(key).and_then(Json::as_str).unwrap_or_default().to_string();
                        if ui.add(form::line(&mut s).password(!d.show_password)).labelled_by(label.id).changed() {
                            d.values.insert(key.into(), json!(s));
                        }
                        ui.checkbox(&mut d.show_password, lang.tr("Show password"));
                    });
                }
                Field::Number { key, label } => {
                    form::row(ui, number_labels, lang.tr(label), |ui, label| {
                        ui.spacing_mut().interact_size.x = 88.0;
                        let mut n = d.values.get(key).and_then(Json::as_f64).unwrap_or(0.0);
                        // Typed values count straight away: otherwise Enter or OK in the same frame
                        // confirms the old value, because a number field only commits when it loses focus.
                        // NexusOffice: two decimals and the region's decimal mark ("1,78", not "1.778").
                        let field = super::nexus_number::localized(
                            egui::DragValue::new(&mut n).speed(0.5).update_while_editing(true),
                            app.ui.regional_format(),
                        );
                        let r = ui.add(field).labelled_by(label.id);
                        if first == Some(key) {
                            take_first_focus(d, &r);
                        }
                        if r.changed() {
                            d.values.insert(key.into(), json!(n));
                        }
                    });
                }
                Field::Choice { key, label, options } => {
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = label_gap;
                        let as_list = matches!(d.name.as_str(), "dataValidation" | "forecastSheet");
                        // NexusOffice: Forecast Sheet's three sets of radio buttons made it taller than a
                        // laptop's screen, its title above the top. A list is a field like the text boxes around it, so its label
                        // reads like theirs; only a set of radio buttons has a heading.
                        let text = egui::RichText::new(lang.tr(label));
                        let field_label =
                            if as_list { ui.label(format!("{}:", lang.tr(label).trim_end_matches(':'))) } else { ui.label(text.strong()) };
                        let cur = d.values.get(key).and_then(Json::as_str).unwrap_or("").to_string();
                        if as_list {
                            let selected = options.iter().find(|(val, _)| *val == cur).map(|(_, text)| lang.tr(text)).unwrap_or("");
                            craft_ui::ComboBox::from_id_salt((d.name.clone(), key))
                                .icon(crate::nexus_combo::chevron)
                                .selected_text(selected)
                                .width(ui.available_width())
                                .show_ui(ui, |ui| {
                                    for (val, text) in options {
                                        if ui.selectable_label(cur == val, lang.tr(text)).clicked() {
                                            d.set_value(key, json!(val));
                                        }
                                    }
                                })
                                .response
                                .labelled_by(field_label.id);
                        } else {
                            let radios = |ui: &mut egui::Ui, d: &mut Dialog| {
                                for (val, text) in &options {
                                    if ui.radio(cur == *val, lang.tr(text)).clicked() {
                                        d.set_value(key, json!(val));
                                    }
                                }
                            };
                            if key == "pageOrder" {
                                // Page Setup pictures the order beside its choices.
                                ui.horizontal(|ui| {
                                    ui.vertical(|ui| radios(ui, d));
                                    ui.add_space(24.0);
                                    page_order_preview(ui, PageOrder::parse(&cur).unwrap_or_default());
                                });
                            } else {
                                radios(ui, d);
                            }
                        }
                    });
                }
                Field::Check { key, label } => {
                    let mut b = d.values.get(key).and_then(Json::as_bool).unwrap_or(false);
                    if ui.checkbox(&mut b, lang.tr(label)).changed() {
                        d.values.insert(key.into(), json!(b));
                    }
                }
                Field::Note(t) => {
                    // A note can carry user data (a URL, a file or sheet name); `tr` reads a `|` as a
                    // context separator, so such a note is shown as it is.
                    let text = if t.contains('|') { t.as_str() } else { lang.tr(&t) };
                    ui.label(egui::RichText::new(text).small());
                }
            }
        }
    });
}

/// Page Setup's picture of a page order: four pages, two tall and two wide, numbered in the
/// order they print, with a line through them from the first to the last.
fn page_order_preview(ui: &mut egui::Ui, order: PageOrder) {
    let t = crate::theme::Tokens::get(ui.ctx());
    let (page, gap) = (vec2(22.0, 28.0), 8.0);
    let (rect, _) = ui.allocate_exact_size(vec2(page.x * 2.0 + gap, page.y * 2.0 + gap), egui::Sense::hover());
    let p = ui.painter();
    let mut path = [egui::Pos2::ZERO; 4];
    for (row, col) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let r = egui::Rect::from_min_size(rect.min + vec2(col as f32 * (page.x + gap), row as f32 * (page.y + gap)), page);
        p.rect_filled(r, 1.0, t.paper);
        p.rect_stroke(r, 1.0, egui::Stroke::new(1.0, t.text_dim), egui::StrokeKind::Inside);
        let n = order.index(row, col, 2, 2);
        p.text(r.left_top() + vec2(4.0, 2.0), egui::Align2::LEFT_TOP, (n + 1).to_string(), crate::theme::ui_font(9.0), t.text);
        if let Some(at) = path.get_mut(n) {
            *at = r.center() + vec2(2.0, 3.0);
        }
    }
    let stroke = egui::Stroke::new(1.5, t.accent);
    p.add(egui::Shape::line(path.to_vec(), stroke));
    // An arrowhead on the last page.
    let (from, to) = (path[2], path[3]);
    let d = (to - from).normalized();
    let n = vec2(-d.y, d.x);
    p.add(egui::Shape::convex_polygon(vec![to, to - d * 6.0 + n * 3.5, to - d * 6.0 - n * 3.5], t.accent, egui::Stroke::NONE));
}

/// Save a Copy's OK: writes the workbook as `fmt` to `path`, asking the host's file dialog or the
/// desktop picker for a place when there is none.
fn save_copy(app: &mut SheetApp, fmt: &str, path: String) {
    let id = match fmt {
        "csv" => "file.exportCsv",
        "html" => "file.exportHtml",
        _ => "file.saveAs",
    };
    // NexusOffice: the host's dialog answers later; the copy is written then.
    let asked = path.is_empty()
        && app.ask_file(
            crate::FileDialogRequest::Save { name: format!("Copy.{fmt}"), types: vec![fmt.to_string()] },
            crate::file_dialogs::AfterPick::SaveCopy { command: id.into(), ext: fmt.to_string() },
        );
    // A bare name has no folder: written as typed it would land in the
    // process's working directory (`/` from the Finder, the install folder on
    // Windows), never where the user looks. The picker chooses the folder.
    let pick = app.services.pick_save.as_ref();
    let target = if asked {
        None
    } else if path.is_empty() {
        pick.and_then(|f| f(&format!("Copy.{fmt}")))
    } else if let Some(f) = pick.filter(|_| std::path::Path::new(&path).is_relative()) {
        f(&if path.ends_with(&format!(".{fmt}")) { path } else { format!("{path}.{fmt}") })
    } else {
        Some(path)
    };
    if let Some(t) = target {
        app.run_or_alert(id, json!({"path": t}));
    }
}
