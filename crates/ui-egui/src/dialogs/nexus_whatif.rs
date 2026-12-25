//! NexusOffice: the windows behind Data › What-If Analysis that upstream has commands for but no
//! window (Scenario Manager, Data Table), and what a command that only answers with data opens
//! when a person runs it from a menu, a key tip or Search.

use serde_json::{Map, Value as Json, json};

use super::{Dialog, Field};
use crate::SheetApp;
use crate::nexus_i18n::t;

/// Data Table: the block with its input values and formulas, and the cell each edge feeds.
pub(super) fn data_table(selection: &str) -> Dialog {
    Dialog::form(
        "dataTable",
        "Data Table",
        "data.dataTable",
        vec![
            Field::Ref { key: "range", label: "Table range:" },
            Field::Ref { key: "rowInput", label: "Row input cell:" },
            Field::Ref { key: "columnInput", label: "Column input cell:" },
            Field::Note("The results are written as values: run Data Table again after the figures change.".into()),
        ],
        json!({"range": selection, "rowInput": "", "columnInput": ""}),
    )
}

/// Add or edit a scenario. `from` is the scenario to change, or null for a new one.
pub(super) fn scenario_form(from: &Json, selection: &str) -> Dialog {
    let text = |k: &str| from.get(k).and_then(Json::as_str).unwrap_or("").to_string();
    let values: Vec<String> = from.get("values").and_then(Json::as_array).into_iter().flatten().map(shown_value).collect();
    let editing = !from.is_null();
    Dialog::form(
        "scenarioAdd",
        if editing { "Edit Scenario" } else { "Add Scenario" },
        "data.scenarioAdd",
        vec![
            Field::Text { key: "name", label: "Scenario name:" },
            Field::Ref { key: "changing", label: "Changing cells:" },
            Field::Text { key: "valuesText", label: "Values, separated with ; (blank: what the cells hold now):" },
            Field::Text { key: "comment", label: "Comment:" },
        ],
        json!({
            "name": text("name"), "comment": text("comment"), "valuesText": values.join("; "), "replace": editing,
            "changing": if editing { text("changing") } else { selection.to_string() },
        }),
    )
}

fn shown_value(v: &Json) -> String {
    v.as_str().map_or_else(|| v.to_string(), str::to_string)
}

/// The values typed in the scenario form, as the list the command takes.
pub(super) fn scenario_values(params: &mut Map<String, Json>) {
    let typed = params.remove("valuesText");
    if let Some(t) = typed.as_ref().and_then(Json::as_str).filter(|t| !t.trim().is_empty()) {
        params.insert("values".into(), t.split(';').map(|v| json!(v.trim())).collect());
    }
}

/// Scenario Manager: the active sheet's scenarios, with what to do with the selected one.
pub(super) fn scenario_manager(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, open: &mut bool) {
    let answer = app.session.run("data.scenarioManager", json!({})).unwrap_or(Json::Null);
    let list = answer.get("scenarios").and_then(Json::as_array).cloned().unwrap_or_default();
    d.list_index = d.list_index.min(list.len().saturating_sub(1));
    let selected = list.get(d.list_index).cloned();
    let name = |s: &Json| s.get("name").and_then(Json::as_str).unwrap_or("").to_string();
    let selection = app.session.active().map(|doc| super::abs(&doc.selection.current())).unwrap_or_default();
    ui.horizontal(|ui| {
        if ui.button(t(ui, "Add…")).clicked() {
            app.dialog = Some(scenario_form(&Json::Null, &selection));
        }
        if ui.add_enabled(selected.is_some(), egui::Button::new(t(ui, "Edit…"))).clicked()
            && let Some(s) = &selected
        {
            app.dialog = Some(scenario_form(s, &selection));
        }
        if ui.add_enabled(selected.is_some(), egui::Button::new(t(ui, "Delete"))).clicked()
            && let Some(s) = &selected
        {
            app.run_or_alert("data.scenarioDelete", json!({"name": name(s)}));
        }
        if ui.add_enabled(selected.is_some(), egui::Button::new(t(ui, "Summary…"))).clicked() {
            app.dialog = Some(Dialog::form(
                "scenarioSummary",
                "Scenario Summary",
                "data.scenarioSummary",
                vec![Field::Ref { key: "resultCells", label: "Result cells:" }],
                json!({"resultCells": selection}),
            ));
        }
    });
    ui.add_space(4.0);
    egui::ScrollArea::vertical().max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
        if list.is_empty() {
            ui.label(egui::RichText::new(t(ui, "No scenarios on this sheet yet. Add one to keep a set of values for some cells.")).italics());
        }
        for (i, s) in list.iter().enumerate() {
            let cells = s.get("changing").and_then(Json::as_str).unwrap_or("");
            let row = ui.selectable_label(i == d.list_index, format!("{}    {cells}", name(s)));
            if row.clicked() {
                d.list_index = i;
            }
        }
    });
    if let Some(s) = &selected {
        let comment = s.get("comment").and_then(Json::as_str).unwrap_or("");
        if !comment.is_empty() {
            ui.label(egui::RichText::new(comment).small());
        }
    }
    crate::nexus_form::buttons(ui, |ui| {
        if ui.add_enabled(selected.is_some(), crate::nexus_form::primary(ui, format!(" {} ", t(ui, "Show")))).clicked()
            && let Some(s) = &selected
        {
            app.run_or_alert("data.scenarioShow", json!({"name": name(s)}));
        }
        if ui.add(crate::nexus_form::button(format!(" {} ", t(ui, "Close")))).clicked() {
            *open = false;
        }
    });
}

/// What a person sees for a command that only answers with data: the window or pane its ribbon
/// button opens. `false` when the command shows its own effect.
pub(crate) fn show_answer(app: &mut SheetApp, id: &str) -> bool {
    let dialog = match id {
        "formulas.nameManager" => "nameManager",
        "formulas.errorChecking" => "errorChecking",
        "formulas.evaluateFormula" => "evaluateFormula",
        "formulas.watchWindow" => "watch",
        "arrange.selectionPane" => "selectionPane",
        "review.spelling" => "spelling",
        "review.workbookStatistics" => "statistics",
        "review.checkAccessibility" => "accessibility",
        "review.allowEditRanges" => "allowEditRanges",
        "home.manageRules" => "manageRules",
        "view.macros" => "macros",
        "data.scenarioManager" => "scenarioManager",
        "data.dataTable" => "dataTable",
        "review.showChanges" => {
            app.grid.pane = Some("changes".into());
            return true;
        }
        "formulas.removeArrows" => {
            let _ = app.run(id, json!({}));
            app.grid.trace = None;
            return true;
        }
        "formulas.tracePrecedents" | "formulas.traceDependents" => {
            trace(app, id);
            return true;
        }
        _ => {
            let Some(category) = function_category(id) else { return false };
            app.open_dialog("insertFunction", json!({"category": category}));
            return true;
        }
    };
    if id == "home.manageRules" {
        // Recorded in the action journal, as the command always was.
        let _ = app.run(id, json!({}));
    }
    app.open_dialog(dialog, json!({}));
    true
}

/// Trace Precedents and Trace Dependents: draws the arrows, or says that the cell has none (the
/// buttons did nothing there, as if broken).
pub(crate) fn trace(app: &mut SheetApp, id: &str) {
    let Ok(found) = app.run(id, json!({})) else { return };
    if found.as_array().is_some_and(Vec::is_empty) {
        let why =
            if id == "formulas.tracePrecedents" { "This cell has no formula that refers to other cells." } else { "No formula refers to this cell." };
        app.toast = Some((app.ui.language.tr(why).to_string(), crate::clock::now_ms()));
        return;
    }
    app.grid.trace = crate::grid::Trace::new(app, found);
}

/// What to say when `id` answered `found` and that is nothing: the sheet looks the same after it.
pub(crate) fn nothing_to_act_on(app: &SheetApp, id: &str, found: &Json) -> Option<&'static str> {
    let on = |key: &str| found.get(key).and_then(Json::as_bool) == Some(true);
    match id {
        "data.circleInvalid" => {
            let none = found.get("invalid").and_then(Json::as_array).is_some_and(Vec::is_empty);
            (none && !on("truncated")).then_some("No cell breaks its validation rule.")
        }
        "review.convertToComments" => (found.get("converted") == Some(&json!(0))).then_some("This workbook has no notes."),
        "review.showAllNotes" => {
            let notes = |s: &gridcraft_engine::model::Sheet| s.comments.values().any(|c| !c.threaded);
            let any = app.session.active().and_then(|d| d.wb.active()).is_some_and(notes);
            (on("on") && !any).then_some("This sheet has no notes.")
        }
        _ => None,
    }
}

/// The Insert Function category a Function Library command lists.
fn function_category(id: &str) -> Option<&'static str> {
    Some(match id {
        "formulas.recentlyUsed" => crate::function_library::MOST_RECENTLY_USED,
        "formulas.financial" => "Financial",
        "formulas.logical" => "Logical",
        "formulas.text" => "Text",
        "formulas.dateTime" => "DateTime",
        "formulas.lookupReference" => "Lookup",
        "formulas.mathTrig" => "MathTrig",
        "formulas.moreFunctions" => "Statistical",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> SheetApp {
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        SheetApp::new(session, Default::default())
    }

    #[test]
    fn a_command_that_finds_nothing_says_so() {
        let mut app = app();
        for id in ["data.circleInvalid", "review.convertToComments", "review.showAllNotes"] {
            app.toast = None;
            app.run(id, json!({})).unwrap();
            assert!(app.toast.is_some(), "{id}");
        }
    }
}
