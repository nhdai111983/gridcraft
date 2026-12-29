//! NexusOffice: dialogs that ask the person to pick from what the workbook has, instead of typing
//! its names: the sheet a moved sheet goes before, the columns Remove Duplicates compares, and
//! the scope of a new name.

use std::collections::BTreeSet;

use gridcraft_engine::core::{CellRef, RangeRef, col_to_letters, split_sheet};
use gridcraft_engine::display;
use gridcraft_engine::model::{Visibility, Workbook};
use serde_json::{Value as Json, json};

use super::ref_edit::{RefLabel, ref_edit};
use super::show::{ok_cancel, take_first_focus};
use super::{Dialog, SheetApp};
use crate::nexus_form as form;
use crate::nexus_i18n::t;

/// Move or Copy's own value: the sheet the moved one goes before, the number of sheets for the end.
const BEFORE: &str = "before";
/// Remove Duplicates' columns to compare: letters joined by commas, empty for every column.
const COLUMNS: &str = "columnsText";
/// [`COLUMNS`] when none is ticked: no column has this name.
const NO_COLUMN: &str = "-";

fn workbook(app: &SheetApp) -> Option<&Workbook> {
    app.session.active().map(|doc| &*doc.wb)
}

fn index(d: &Dialog, key: &str) -> Option<usize> {
    d.values.get(key).and_then(Json::as_u64).and_then(|n| usize::try_from(n).ok())
}

fn ticked(d: &Dialog, key: &str) -> bool {
    d.values.get(key).and_then(Json::as_bool) == Some(true)
}

/// The sheet Move or Copy moves, by its place: `asked` (a place or a name), else the one shown.
pub(super) fn moved_sheet(app: &SheetApp, asked: Option<&Json>) -> Json {
    let named = asked.and_then(Json::as_str).and_then(|name| workbook(app)?.sheet_index(name));
    let asked = asked.filter(|sheet| sheet.is_u64()).cloned();
    asked.unwrap_or_else(|| json!(named.unwrap_or_else(|| workbook(app).map_or(0, Workbook::active_sheet))))
}

/// The sheet the choice stands before. Until one is picked it follows `to`, the place the sheet
/// ends at, which is one further on when the sheet itself leaves from before it.
fn before(d: &Dialog) -> usize {
    let to = index(d, "to").unwrap_or(0);
    let leaves_from_before = !ticked(d, "copy") && index(d, "sheet").is_some_and(|from| from < to);
    index(d, BEFORE).unwrap_or(to + usize::from(leaves_from_before))
}

/// Move or Copy: the sheets by name, the end of the workbook last.
pub(super) fn move_sheet(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    let (mut places, mut names) = (Vec::new(), Vec::new());
    if let Some(wb) = workbook(app) {
        for (place, sheet) in wb.sheets.iter().enumerate().filter(|(_, sheet)| sheet.visibility == Visibility::Visible) {
            places.push(place);
            names.push(sheet.name.clone());
        }
        places.push(wb.sheets.len());
        names.push(t(ui, "(move to end)").to_owned());
    }
    ui.label(t(ui, "Before sheet:"));
    let chosen = before(d);
    let selected = places.iter().position(|place| *place >= chosen).unwrap_or(places.len().saturating_sub(1));
    let list = form::pick_list(ui, "sheets", 176.0, &names, selected);
    if let Some(row) = &list.current {
        take_first_focus(d, row);
    }
    if let Some(place) = list.picked.and_then(|row| places.get(row)) {
        d.values.insert(BEFORE.into(), json!(place));
    }
    let mut copy = ticked(d, "copy");
    if ui.checkbox(&mut copy, t(ui, "Create a copy")).changed() {
        // The same sheet stays chosen.
        d.values.insert(BEFORE.into(), json!(before(d)));
        d.values.insert("copy".into(), json!(copy));
    }
    ok_cancel(ui, confirm, open);
    *confirm |= list.confirmed;
}

/// What `sheet.move` takes: `to` is the sheet's place once it has left its old one.
pub(super) fn move_sheet_params(d: &Dialog, params: &mut Json) {
    let Some(place) = index(d, BEFORE) else { return };
    let leaves_from_before = !ticked(d, "copy") && index(d, "sheet").is_some_and(|from| from < place);
    params["to"] = json!(place - usize::from(leaves_from_before));
    if let Some(params) = params.as_object_mut() {
        params.remove(BEFORE);
    }
}

/// The columns of the range typed in Remove Duplicates: each one's letters and its label.
fn columns(app: &SheetApp, d: &Dialog) -> Vec<(String, String)> {
    let text = d.values.get("range").and_then(Json::as_str).unwrap_or_default();
    let (name, cells) = split_sheet(text);
    let Some(wb) = workbook(app) else { return Vec::new() };
    let Some(sheet) = name.map_or_else(|| wb.active(), |name| wb.sheet(wb.sheet_index(&name)?)) else { return Vec::new() };
    // Columns past the data hold nothing to compare: a whole row would list thousands.
    let Some(range) = RangeRef::parse(cells.trim()).and_then(|range| sheet.used_range()?.intersection(&range)) else { return Vec::new() };
    let header = ticked(d, "header");
    (range.start.col..=range.end.col)
        .map(|col| {
            let letters = col_to_letters(col);
            let text = if header { display::cell_text(wb, sheet, CellRef::new(range.start.row, col)) } else { String::new() };
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            let label = if text.is_empty() { app.ui.language.tr_fill("Column {letters}", &[("letters", &letters)]) } else { text };
            (letters, label)
        })
        .collect()
}

/// The letters of the ticked ones of `columns`.
fn compared(d: &Dialog, columns: &[(String, String)]) -> BTreeSet<String> {
    let listed = d.values.get(COLUMNS).and_then(Json::as_str).unwrap_or_default();
    let listed: Vec<String> = listed.split(',').map(|c| c.trim().to_ascii_uppercase()).filter(|c| !c.is_empty()).collect();
    columns.iter().map(|(letters, _)| letters.clone()).filter(|letters| listed.is_empty() || listed.contains(letters)).collect()
}

/// What [`COLUMNS`] holds when `on` are ticked.
fn columns_text(on: &BTreeSet<String>, columns: &[(String, String)]) -> String {
    if on.is_empty() {
        return NO_COLUMN.to_owned();
    }
    if on.len() == columns.len() {
        return String::new();
    }
    columns.iter().map(|(letters, _)| letters.as_str()).filter(|letters| on.contains(*letters)).collect::<Vec<_>>().join(",")
}

/// Remove Duplicates: the range, and its columns to tick by their header text.
pub(super) fn duplicates(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    let label = ui.label(t(ui, "Range:"));
    let range = d.values.get("range").cloned();
    ref_edit(app, ui, d, "range", RefLabel::By(label.id), ui.available_width());
    if d.values.get("range") != range.as_ref() {
        // Another range has other columns: all of them again.
        d.values.insert(COLUMNS.into(), json!(""));
    }
    let mut header = ticked(d, "header");
    if ui.checkbox(&mut header, t(ui, "My data has headers")).changed() {
        d.values.insert("header".into(), json!(header));
    }
    let columns = columns(app, d);
    let mut on = compared(d, &columns);
    let was = on.clone();
    ui.horizontal(|ui| {
        ui.label(t(ui, "Compare these columns:"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.add_enabled(!on.is_empty(), form::button(t(ui, "Unselect all"))).clicked() {
                on.clear();
            }
            if ui.add_enabled(on.len() < columns.len(), form::button(t(ui, "Select All"))).clicked() {
                on = columns.iter().map(|(letters, _)| letters.clone()).collect();
            }
        });
    });
    form::list(ui, "columns", 176.0, |ui| {
        for (letters, label) in &columns {
            let mut tick = on.contains(letters);
            ui.push_id(letters, |ui| {
                let label = egui::RichText::new(label).text_style(egui::TextStyle::Body);
                if ui.add(egui::Checkbox::new(&mut tick, label)).on_hover_text(letters.as_str()).changed() {
                    if tick {
                        on.insert(letters.clone())
                    } else {
                        on.remove(letters)
                    };
                }
            });
        }
    });
    if on != was {
        d.values.insert(COLUMNS.into(), json!(columns_text(&on, &columns)));
    }
    let nothing = !columns.is_empty() && on.is_empty();
    if nothing {
        ui.label(egui::RichText::new(t(ui, "Select at least one column.")).small());
    }
    ok_cancel(ui, confirm, open);
    // Nothing to compare: OK waits for a tick.
    *confirm &= !nothing;
}

/// How many rows went and how many stay, once Remove Duplicates ran.
pub(super) fn say_removed(app: &mut SheetApp, d: &Dialog, result: &Json) {
    if d.name != "removeDuplicates" {
        return;
    }
    let count = |key: &str| result.get(key).and_then(Json::as_u64).unwrap_or(0);
    let (removed, left) = (count("removed"), count("remaining"));
    let text =
        if removed == 0 { "No duplicate rows were found.".to_owned() } else { format!("Duplicate rows removed: {removed}. Rows left: {left}.") };
    app.message = Some((d.title.clone(), text));
}

/// New Name's scope: the workbook or one of its sheets.
pub(super) fn scope(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog, label: egui::Id) {
    let whole = t(ui, "Scope|Workbook").to_owned();
    let current = d.values.get("scope").and_then(Json::as_str).filter(|scope| *scope != "Workbook").unwrap_or(&whole).to_owned();
    let sheets = workbook(app).into_iter().flat_map(|wb| wb.sheets.iter().map(|sheet| sheet.name.clone()));
    let choices: Vec<String> = std::iter::once(whole).chain(sheets).collect();
    craft_ui::ComboBox::from_id_salt("nexus_name_scope")
        .icon(crate::nexus_combo::chevron)
        .selected_text(current.as_str())
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for choice in &choices {
                if ui.selectable_label(*choice == current, choice).clicked() {
                    d.values.insert("scope".into(), json!(choice));
                }
            }
        })
        .response
        .labelled_by(label);
}
