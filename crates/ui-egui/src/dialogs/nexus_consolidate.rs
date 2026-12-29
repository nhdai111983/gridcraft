//! NexusOffice: Data › Consolidate: several ranges, on one sheet or many, made into one by a
//! function, by position or by the labels they share. OK runs `data.consolidate`.

use std::collections::HashSet;
use std::sync::Arc;

use gridcraft_engine::core::{CellRef, RangeRef, split_sheet};
use gridcraft_engine::model::{Sheet, Workbook};
use gridcraft_engine::{display, formula::quote_sheet};
use serde_json::{Value as Json, json};

use super::ref_edit::{RefLabel, ref_edit};
use super::show::ok_cancel;
use super::{Dialog, SheetApp};
use crate::i18n::Language;
use crate::nexus_form as form;
use crate::nexus_i18n::t;

/// The functions the command has.
const FUNCTIONS: [(&str, &str); 7] = [
    ("sum", "Sum"),
    ("count", "Count"),
    ("average", "Average"),
    ("max", "Max"),
    ("min", "Min"),
    ("product", "Product"),
    ("countNums", "Count Numbers"),
];
/// The dialog's own values: the range being added, the sheet it was opened on, what went wrong.
const REFERENCE: &str = "reference";
const HOME: &str = "home";
const PROBLEM: &str = "problem";
/// How many filled cells the result would replace, and what that was counted for.
const FILLED: &str = "filled";
const FILLED_FOR: &str = "filledFor";
const DESTINATION: &str = "destination";

/// Opens on the active cell, where the result goes, with what `given` has of the command's own
/// parameters filled in.
pub(super) fn open(app: &SheetApp, given: &Json) -> Dialog {
    let doc = app.session.active();
    let home = doc.and_then(|d| d.wb.active()).map(|sheet| sheet.name.clone()).unwrap_or_default();
    let at = doc.map(|d| d.selection.active.a1()).unwrap_or_default();
    let values = json!({
        "function": "sum", "sources": [], "topRow": false, "leftColumn": false,
        DESTINATION: at, REFERENCE: "", HOME: home,
    });
    let mut d = Dialog::custom("consolidate", "Consolidate", values);
    for key in ["function", "sources", "topRow", "leftColumn", DESTINATION] {
        if let Some(value) = given.get(key) {
            d.values.insert(key.into(), value.clone());
        }
    }
    d.command = Some("data.consolidate");
    d
}

/// What the command takes.
pub(super) fn params(params: &mut Json) {
    if let Some(params) = params.as_object_mut() {
        // The box says no sheet for a cell on the one the dialog was opened on.
        let home = params.get(HOME).and_then(Json::as_str).unwrap_or_default().to_owned();
        if let Some(Json::String(at)) = params.get_mut(DESTINATION)
            && split_sheet(at.trim()).0.is_none()
        {
            *at = format!("{}!{}", quote_sheet(&home), at.trim());
        }
        for own in [REFERENCE, HOME, PROBLEM, FILLED, FILLED_FOR] {
            params.remove(own);
        }
    }
}

fn text(d: &Dialog, key: &str) -> String {
    d.values.get(key).and_then(Json::as_str).unwrap_or_default().to_owned()
}

fn sources(d: &Dialog) -> Vec<String> {
    d.values.get("sources").and_then(Json::as_array).into_iter().flatten().filter_map(Json::as_str).map(str::to_owned).collect()
}

/// A range by its sheet's place and its cells; one without a sheet is on the sheet `home`.
fn place(wb: &Workbook, reference: &str, home: &str) -> Option<(usize, RangeRef)> {
    let (sheet, cells) = split_sheet(reference.trim());
    let sheet = wb.sheet_index(sheet.as_deref().unwrap_or(home))?;
    let range = RangeRef::parse(cells.trim())?;
    let used = wb.sheet(sheet)?.used_range();
    let whole = range.is_full_cols() || range.is_full_rows();
    // A whole column is as long as the sheet's data, as the command reads it.
    Some((sheet, used.filter(|_| whole).and_then(|used| range.intersection(&RangeRef::new(CellRef::new(0, 0), used.end))).unwrap_or(range)))
}

/// Adds the range typed or picked to the list, or says why it can't be.
fn add(app: &SheetApp, d: &mut Dialog) -> bool {
    let (reference, home) = (text(d, REFERENCE), text(d, HOME));
    let Some(wb) = app.session.active().map(|doc| &*doc.wb) else { return false };
    let mut list = sources(d);
    let lang = app.ui.language;
    let problem = match place(wb, &reference, &home) {
        None => Some(lang.tr_fill("'{range}' is not a range of cells.", &[("range", reference.trim())])),
        Some((sheet, range)) => {
            let other = list.iter().find(|other| place(wb, other, &home).is_some_and(|(s, r)| s == sheet && r.intersects(&range)));
            match other {
                Some(other) => {
                    Some(lang.tr_fill("'{range}' overlaps '{other}', which is in the list.", &[("range", reference.trim()), ("other", other)]))
                }
                None => {
                    let name = wb.sheet(sheet).map(|s| quote_sheet(&s.name)).unwrap_or_default();
                    list.push(format!("{name}!{}", split_sheet(reference.trim()).1.trim()));
                    None
                }
            }
        }
    };
    let added = problem.is_none();
    if added {
        d.list_index = list.len() - 1;
        d.values.insert("sources".into(), json!(list));
        d.values.insert(REFERENCE.into(), json!(""));
    }
    d.values.insert(PROBLEM.into(), json!(problem));
    added
}

/// How far the result reaches: a row and a column for each label, or for each place.
fn result(wb: &Workbook, d: &Dialog, ranges: &[(usize, RangeRef)]) -> Option<(usize, RangeRef)> {
    let on = |key: &str| d.values.get(key).and_then(Json::as_bool) == Some(true);
    let (top, left) = (on("topRow"), on("leftColumn"));
    let (sheet, at) = place(wb, &text(d, DESTINATION), &text(d, HOME))?;
    let (mut rows, mut cols) = ((HashSet::new(), 0), (HashSet::new(), 0));
    for (source, range) in ranges {
        let sheet = wb.sheet(*source)?;
        let label = |row, col| display::cell_text(wb, sheet, CellRef::new(row, col)).trim().to_lowercase();
        if left {
            rows.0.extend((range.start.row + u32::from(top)..=range.end.row).map(|row| label(row, range.start.col)).filter(|l| !l.is_empty()));
        }
        if top {
            cols.0.extend((range.start.col + u32::from(left)..=range.end.col).map(|col| label(range.start.row, col)).filter(|l| !l.is_empty()));
        }
        rows.1 = rows.1.max(range.height().saturating_sub(u32::from(top)));
        cols.1 = cols.1.max(range.width().saturating_sub(u32::from(left)));
    }
    let count = |labels: bool, found: (HashSet<String>, u32)| if labels { u32::try_from(found.0.len()).unwrap_or(u32::MAX) } else { found.1 };
    let (rows, cols) = (count(left, rows).saturating_add(u32::from(top)), count(top, cols).saturating_add(u32::from(left)));
    let end = CellRef::new(at.start.row.saturating_add(rows.max(1) - 1), at.start.col.saturating_add(cols.max(1) - 1));
    Some((sheet, RangeRef::new(at.start, end)))
}

/// The ranges of the list that are still there.
fn places(wb: &Workbook, d: &Dialog) -> Vec<(usize, RangeRef)> {
    let home = text(d, HOME);
    sources(d).iter().filter_map(|source| place(wb, source, &home)).collect()
}

/// How many cells that hold something the result would replace. Counted again only when what it
/// depends on changed: reading the labels of long ranges on every frame would be slow.
fn filled(app: &SheetApp, d: &mut Dialog) -> u64 {
    let Some(wb) = app.session.active().map(|doc| &doc.wb) else { return 0 };
    let inputs = json!([Arc::as_ptr(wb) as usize, d.values.get("sources"), d.values.get("topRow"), d.values.get("leftColumn"), text(d, DESTINATION)]);
    if d.values.get(FILLED_FOR) != Some(&inputs) {
        let ranges = places(wb, d);
        // Between labels above and labels at the left, nothing is written.
        let corner = ["topRow", "leftColumn"].iter().all(|key| d.values.get(*key).and_then(Json::as_bool) == Some(true));
        let area = if ranges.is_empty() { None } else { result(wb, d, &ranges) };
        let count = area.and_then(|(sheet, area)| Some(held(wb.sheet(sheet)?, area, corner))).unwrap_or(0);
        d.values.insert(FILLED.into(), json!(count));
        d.values.insert(FILLED_FOR.into(), inputs);
    }
    d.values.get(FILLED).and_then(Json::as_u64).unwrap_or(0)
}

/// The cells of `area`, without its first one for a `corner`, that have a value, a formula, a
/// formula's spilled value or a picture.
fn held(sheet: &Sheet, area: RangeRef, corner: bool) -> u64 {
    let typed = sheet.cells.iter_range(area).filter(|(_, cell)| cell.formula.is_some() || !cell.value.is_empty()).map(|(at, _)| at);
    let others = sheet.spill.keys().chain(sheet.cell_pictures.keys()).copied();
    typed.chain(others).filter(|at| area.contains(*at) && !(corner && *at == area.start)).collect::<HashSet<_>>().len() as u64
}

/// Whether OK can run: there are ranges, all of them still there, and the result covers none.
fn ready(app: &SheetApp, d: &mut Dialog) -> bool {
    let told = filled(app, d);
    // A range picked and not added yet is meant to be one of them.
    if !text(d, REFERENCE).trim().is_empty() && !add(app, d) {
        return false;
    }
    let Some(wb) = app.session.active().map(|doc| &*doc.wb) else { return false };
    let (lang, home, list) = (app.ui.language, text(d, HOME), sources(d));
    let ranges: Vec<_> = list.iter().map(|source| place(wb, source, &home)).collect();
    let problem = if list.is_empty() {
        Some(lang.tr("Add at least one range.").to_owned())
    } else if let Some(gone) = list.iter().zip(&ranges).find_map(|(source, place)| place.is_none().then_some(source)) {
        Some(lang.tr_fill("'{range}' is not a range of cells.", &[("range", gone)]))
    } else if place(wb, &text(d, DESTINATION), &home).is_none() {
        Some(lang.tr_fill("'{range}' is not a range of cells.", &[("range", text(d, DESTINATION).trim())]))
    } else {
        let ranges: Vec<_> = ranges.into_iter().flatten().collect();
        let covered = result(wb, d, &ranges).and_then(|(sheet, cells)| ranges.iter().position(|(s, r)| *s == sheet && r.intersects(&cells)));
        let covered = covered.and_then(|i| list.get(i));
        covered.map(|range| lang.tr_fill("The result would cover '{range}'. Choose another cell in the box above.", &[("range", range)]))
    };
    // The range just added made the result larger: what it now replaces is shown first.
    let ready = problem.is_none() && filled(app, d) <= told;
    d.values.insert(PROBLEM.into(), json!(problem));
    ready
}

/// `n` with its digits in groups of three.
fn grouped(n: u64, mark: char) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(mark);
        }
        out.push(digit);
    }
    out
}

/// The window: the function, a range to add, the list of them, and which labels to go by.
pub(super) fn show(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    let label = ui.label(t(ui, "Function:"));
    let current = text(d, "function");
    let shown = FUNCTIONS.iter().find(|(id, _)| *id == current).map_or("", |(_, name)| t(ui, name));
    craft_ui::ComboBox::from_id_salt("nexus_consolidate_function")
        .icon(crate::nexus_combo::chevron)
        .selected_text(shown)
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for (id, name) in FUNCTIONS {
                if ui.selectable_label(id == current, t(ui, name)).clicked() {
                    d.values.insert("function".into(), json!(id));
                }
            }
        })
        .response
        .labelled_by(label.id);
    let label = ui.label(t(ui, "Reference:"));
    ref_edit(app, ui, d, REFERENCE, RefLabel::By(label.id), ui.available_width());
    if ui.add_enabled(!text(d, REFERENCE).trim().is_empty(), form::button(t(ui, "Add to list"))).clicked() {
        add(app, d);
    }
    ui.label(t(ui, "Ranges to consolidate:"));
    let mut list = sources(d);
    d.list_index = d.list_index.min(list.len().saturating_sub(1));
    let picked = form::pick_list(ui, "sources", 104.0, &list, d.list_index).picked;
    d.list_index = picked.unwrap_or(d.list_index);
    if ui.add_enabled(!list.is_empty(), form::button(t(ui, "Remove"))).clicked() {
        list.remove(d.list_index);
        d.values.insert("sources".into(), json!(list));
        d.values.insert(PROBLEM.into(), Json::Null);
    }
    ui.label(t(ui, "Match rows and columns by the labels in:"));
    ui.horizontal(|ui| {
        for (key, label) in [("topRow", "Top row"), ("leftColumn", "Left column")] {
            let mut on = d.values.get(key).and_then(Json::as_bool) == Some(true);
            if ui.checkbox(&mut on, t(ui, label)).changed() {
                d.values.insert(key.into(), json!(on));
            }
        }
    });
    let label = ui.label(t(ui, "Place the result at:"));
    let before = d.refs.picks_into(DESTINATION);
    ref_edit(app, ui, d, DESTINATION, RefLabel::By(label.id), ui.available_width());
    if !before && d.refs.picks_into(DESTINATION) {
        // The sheet shown may still be the one the last range was picked on.
        let sheet = split_sheet(text(d, DESTINATION).trim()).0.unwrap_or_else(|| text(d, HOME));
        if app.session.active().is_some_and(|doc| doc.wb.sheet_index(&sheet).is_some_and(|i| i != doc.wb.active_sheet())) {
            app.run_or_alert("sheet.activate", json!({"sheet": sheet}));
        }
    }
    let filled = filled(app, d);
    if filled > 0 {
        let lang = app.ui.language;
        let line = if filled == 1 {
            lang.tr("It will replace 1 cell that holds data.").to_owned()
        } else {
            lang.tr_fill(
                "It will replace {n_cells} cells that hold data.",
                &[("n_cells", &grouped(filled, if lang == Language::Vi { '.' } else { ',' }))],
            )
        };
        ui.add(egui::Label::new(line).wrap());
    }
    let problem = text(d, PROBLEM);
    if !problem.is_empty() {
        let danger = crate::theme::Tokens::get(ui.ctx()).danger;
        ui.add(egui::Label::new(egui::RichText::new(problem).color(danger)).wrap());
    }
    ok_cancel(ui, confirm, open);
    if *confirm {
        *confirm = ready(app, d);
    }
}
