//! Slicers: on-sheet widgets that filter one column of a table by clicking value tiles.
//!
//! A slicer is a thin front-end over the existing filter machinery: its selection is written as a
//! [`FilterCriterion::Values`] into the sheet's [`AutoFilter`] (over the table's range) and
//! [`super::data::apply_filter`] hides the rows. Creating a slicer (`insert.slicer` /
//! `table.insertSlicer`) selects everything, i.e. applies no filter.

use gridcraft_core::CellRef;
use gridcraft_model::{Anchor, AnchorMode, AutoFilter, FilterCriterion, Slicer, Workbook};
use serde_json::{Value as Json, json};

use super::{
    CommandSpec, EngineError, Result, Session, bad, bool_param, cell_param_on, cmd, edit, f64_param, has_doc, str_param, target_sheet, u32_param,
};

pub fn specs() -> Vec<CommandSpec> {
    vec![
        cmd!(
            "insert.slicer",
            "Slicer",
            ["Insert", "Filters"],
            None,
            "{table?, column?: \"Region\", columns?: 1, at?: \"H2\", width?, height?}",
            has_doc,
            insert_slicer
        ),
        cmd!(
            "table.insertSlicer",
            "Insert Slicer",
            ["Table", "Tools"],
            None,
            "{table?, column?: \"Region\", columns?: 1, at?, width?, height?}",
            has_doc,
            insert_slicer
        ),
        cmd!(
            "insert.timeline",
            "Timeline",
            ["Insert", "Filters"],
            None,
            "{table?, column?: a date column (default: the active cell's, else the table's first with dates), at?, width?, height?} → {slicer}: a slicer whose tiles are the months of the column's dates (`MM/YYYY`); a click shows one month, Ctrl+click (`multi`) stretches the run to that month, and the filter is the run's date range",
            has_doc,
            insert_timeline
        ),
        cmd!("slicer.toggle", "Toggle Slicer Value", [], None, "{slicer?: id, value: \"East\", multi?: false}", has_doc, slicer_toggle),
        cmd!("slicer.selectAll", "Clear Slicer Filter", [], None, "{slicer?: id}", has_doc, slicer_select_all),
        cmd!("slicer.clear", "Clear Slicer Filter", [], None, "{slicer?: id}", has_doc, slicer_select_all),
        cmd!("slicer.delete", "Delete Slicer", [], None, "{slicer?: id}", has_doc, slicer_delete),
    ]
}

/// Distinct, non-blank display values of a table column, in first-seen order. Used to populate a
/// slicer's tiles and to detect "everything selected".
pub fn column_values(wb: &Workbook, sheet: usize, table: &str, column: &str) -> Vec<String> {
    let Some(sh) = wb.sheet(sheet) else { return vec![] };
    let Some(t) = sh.tables.iter().find(|t| t.name.eq_ignore_ascii_case(table)) else { return vec![] };
    let Some(ci) = t.column_index(column) else { return vec![] };
    let Some(dr) = t.data_range() else { return vec![] };
    let col = dr.start.col + ci as u32;
    let mut seen = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for row in dr.start.row..=dr.end.row {
        let text = crate::display::cell_text(wb, sh, CellRef::new(row, col));
        if text.is_empty() {
            continue;
        }
        if seen.insert(text.to_lowercase()) {
            out.push(text);
        }
    }
    out
}

/// A slicer's tile labels: the column's values, or its months for a timeline.
fn tile_values(wb: &Workbook, sheet: usize, months: bool, table: &str, column: &str) -> Vec<String> {
    if months { column_months(wb, sheet, table, column).into_iter().map(|m| m.label).collect() } else { column_values(wb, sheet, table, column) }
}

/// One month of a timeline: its label and the serials of its first day and of the next month's.
pub struct Month {
    pub label: String,
    pub start: f64,
    pub end: f64,
}

/// The months a table column's dates fall in, oldest first. A date is a number (not text) shown
/// in a date format.
pub fn column_months(wb: &Workbook, sheet: usize, table: &str, column: &str) -> Vec<Month> {
    use gridcraft_core::date::{datetime_from_serial, serial_from_ymd};
    let Some(sh) = wb.sheet(sheet) else { return vec![] };
    let Some(t) = sh.tables.iter().find(|t| t.name.eq_ignore_ascii_case(table)) else { return vec![] };
    let Some(ci) = t.column_index(column) else { return vec![] };
    let Some(dr) = t.data_range() else { return vec![] };
    let col = dr.start.col + ci as u32;
    let mut months = std::collections::BTreeSet::new();
    for row in dr.start.row..=dr.end.row {
        let Some(cell) = sh.cell(CellRef::new(row, col)) else { continue };
        let Some(n) = cell.value.as_f64() else { continue };
        if !gridcraft_numfmt::NumberFormat::parse(wb.styles.get(cell.style).num_fmt.as_str()).is_date() {
            continue;
        }
        if let Some(dt) = datetime_from_serial(wb.date_system, n) {
            months.insert((dt.year, dt.month));
        }
    }
    months
        .into_iter()
        .filter_map(|(y, m)| {
            let start = serial_from_ymd(wb.date_system, i64::from(y), i64::from(m), 1)?;
            let end = serial_from_ymd(wb.date_system, i64::from(y), i64::from(m) + 1, 1).unwrap_or(start + 31.0);
            Some(Month { label: format!("{m:02}/{y}"), start, end })
        })
        .collect()
}

/// A slicer's tiles as `(value, selected)`, for the UI. `selected` is true for every tile when the
/// slicer has no filter (`selected == None`).
pub fn slicer_items(wb: &Workbook, sheet: usize, sl: &Slicer) -> Vec<(String, bool)> {
    tile_values(wb, sheet, sl.months, &sl.table, &sl.column)
        .into_iter()
        .map(|v| {
            let on = match &sl.selected {
                None => true,
                Some(set) => set.iter().any(|x| x.eq_ignore_ascii_case(&v)),
            };
            (v, on)
        })
        .collect()
}

/// Writes the slicer's current selection into the sheet filter and re-applies it.
fn reapply_slicer(wb: &mut Workbook, sheet: usize, id: u32) {
    let info = wb.sheet(sheet).and_then(|sh| {
        let sl = sh.slicers.iter().find(|s| s.id == id)?;
        let t = sh.tables.iter().find(|t| t.name.eq_ignore_ascii_case(&sl.table))?;
        let ci = t.column_index(&sl.column)?;
        Some((t.range, t.range.start.col + ci as u32, sl.selected.clone(), sl.months.then(|| (sl.table.clone(), sl.column.clone()))))
    });
    let Some((table_range, abs_col, selected, months)) = info else { return };
    // A timeline filters by the date range of its run of months.
    let criterion = match (selected, months) {
        (None, _) => None,
        (Some(chosen), Some((table, column))) => {
            let run: Vec<Month> = column_months(wb, sheet, &table, &column).into_iter().filter(|m| chosen.contains(&m.label)).collect();
            match (run.first(), run.last()) {
                (Some(a), Some(b)) => {
                    Some(FilterCriterion::Custom { a: (">=".into(), a.start.to_string()), b: Some(("<".into(), b.end.to_string())), and: true })
                }
                // No month left of the run: nothing shows, as with an empty slicer.
                _ => Some(FilterCriterion::Values { values: vec![], blanks: false }),
            }
        }
        (Some(values), None) => Some(FilterCriterion::Values { values, blanks: false }),
    };
    {
        let Some(sh) = wb.sheet_mut(sheet) else { return };
        let af = sh.autofilter.get_or_insert_with(|| AutoFilter { range: table_range, criteria: vec![] });
        let off = abs_col.saturating_sub(af.range.start.col);
        af.criteria.retain(|(o, _)| *o != off);
        if let Some(c) = criterion {
            af.criteria.push((off, c));
        }
    }
    super::data::apply_filter(wb, sheet);
}

fn insert_slicer(s: &mut Session, p: &Json) -> Result<Json> {
    // A table named by `table` is found on any sheet, as the other table commands find it, and the slicer goes on that
    // table's sheet. Looked up on the active sheet only, a named table on another sheet gave "Select a cell inside a
    // table first, or pass `table`" although `table` was passed.
    let named = match str_param(p, "table") {
        Some(name) => Some(s.doc()?.wb.table(name).ok_or_else(|| bad("insert.slicer", format!("no table named `{name}`")))?),
        None => None,
    };
    let sheet = match named {
        Some((si, _)) => si,
        None => target_sheet(s, p)?,
    };
    let d = s.doc()?;
    let sh = d.wb.sheet(sheet).ok_or(EngineError::NoDocument)?;
    let t = match named {
        Some((_, ti)) => sh.tables.get(ti),
        None => sh.table_at(d.selection.active),
    }
    .ok_or_else(|| EngineError::Other("Select a cell inside a table first, or pass `table`.".into()))?;
    let column = match str_param(p, "column") {
        Some(c) => t
            .columns
            .iter()
            .find(|tc| tc.name.eq_ignore_ascii_case(c))
            .map(|tc| tc.name.clone())
            .ok_or_else(|| bad("insert.slicer", format!("table has no column `{c}`")))?,
        None => {
            // Default to the active cell's column within the table, else the first column.
            let idx = d.selection.active.col.checked_sub(t.range.start.col).map(|o| o as usize).filter(|o| *o < t.columns.len()).unwrap_or(0);
            t.columns.get(idx).map(|tc| tc.name.clone()).ok_or_else(|| bad("insert.slicer", "the table has no columns"))?
        }
    };
    let table = t.name.clone();
    let at = cell_param_on(s, p, "at", sheet)?
        .unwrap_or_else(|| CellRef::new(t.range.start.row, t.range.end.col.saturating_add(2).min(gridcraft_core::MAX_COLS - 1)));
    let columns = u32_param(p, "columns").unwrap_or(1).clamp(1, 10);
    let width = f64_param(p, "width").unwrap_or(168.0).clamp(60.0, 10000.0) as f32;
    let height = f64_param(p, "height").unwrap_or(200.0).clamp(60.0, 10000.0) as f32;
    let id = d.wb.next_object_id();
    let slicer = Slicer {
        id,
        table,
        column: column.clone(),
        caption: column,
        anchor: Anchor { cell: at, dx: 4.0, dy: 4.0, width, height, mode: AnchorMode::MoveOnly },
        selected: None,
        columns,
        months: false,
    };
    edit(s, |cx| {
        cx.sheet_mut(sheet)?.slicers.push(slicer);
        Ok(json!({"slicer": id}))
    })
}

/// The target slicer: by `slicer` id, else the last one on the active sheet.
fn find_slicer(s: &Session, p: &Json) -> Result<(usize, u32)> {
    let d = s.doc()?;
    let sh = d.wb.active().ok_or(EngineError::NoDocument)?;
    let idx = match u32_param(p, "slicer") {
        Some(id) => sh.slicers.iter().position(|x| x.id == id),
        None => sh.slicers.len().checked_sub(1),
    };
    idx.and_then(|i| sh.slicers.get(i).map(|x| (i, x.id))).ok_or_else(|| bad("slicer", "no slicer on this sheet"))
}

fn slicer_toggle(s: &mut Session, p: &Json) -> Result<Json> {
    let (idx, id) = find_slicer(s, p)?;
    let value = str_param(p, "value").ok_or_else(|| bad("slicer.toggle", "missing `value`"))?.to_string();
    let multi = bool_param(p, "multi").unwrap_or(false);
    let sheet = s.doc()?.wb.active_sheet();
    let (table, column, current, months) = {
        let d = s.doc()?;
        let sl = d.wb.active().and_then(|sh| sh.slicers.get(idx)).ok_or_else(|| bad("slicer.toggle", "no slicer"))?;
        (sl.table.clone(), sl.column.clone(), sl.selected.clone(), sl.months)
    };
    let all = tile_values(&s.doc()?.wb, sheet, months, &table, &column);
    if !all.iter().any(|v| v.eq_ignore_ascii_case(&value)) {
        return Err(bad("slicer.toggle", "value is not in the column"));
    }
    let new_selected: Option<Vec<String>> = if months {
        month_run(&all, current.as_deref(), &value, multi)
    } else if multi {
        let mut set: Vec<String> = current.unwrap_or_else(|| all.clone());
        match set.iter().position(|x| x.eq_ignore_ascii_case(&value)) {
            Some(pos) => {
                set.remove(pos);
            }
            None => set.push(value.clone()),
        }
        // Everything selected is the same as no filter.
        if set.len() == all.len() && all.iter().all(|a| set.iter().any(|x| x.eq_ignore_ascii_case(a))) { None } else { Some(set) }
    } else {
        // Single click: show only this value; clicking the sole selected value clears the filter.
        match &current {
            Some(set) if set.len() == 1 && set.iter().any(|x| x.eq_ignore_ascii_case(&value)) => None,
            _ => Some(vec![value.clone()]),
        }
    };
    edit(s, |cx| {
        if let Some(sl) = cx.sheet_mut(sheet)?.slicers.get_mut(idx) {
            sl.selected = new_selected;
        }
        reapply_slicer(&mut cx.wb, sheet, id);
        cx.structural = true;
        Ok(Json::Null)
    })
}

/// A timeline's new run of months: a click is that month alone (or every month again, when it
/// was the only one shown); `multi` stretches the run from its nearer end to the month clicked.
fn month_run(all: &[String], current: Option<&[String]>, value: &str, multi: bool) -> Option<Vec<String>> {
    let at = all.iter().position(|v| v == value)?;
    let shown: Vec<usize> = current.map(|c| all.iter().enumerate().filter(|(_, v)| c.contains(v)).map(|(i, _)| i).collect()).unwrap_or_default();
    let (lo, hi) = match (multi, shown.first(), shown.last()) {
        (true, Some(&a), Some(&b)) => (a.min(at), b.max(at)),
        _ if shown == [at] => return None,
        _ => (at, at),
    };
    let run: Vec<String> = all.get(lo..=hi).map(<[String]>::to_vec).unwrap_or_default();
    if run.len() == all.len() { None } else { Some(run) }
}

fn insert_timeline(s: &mut Session, p: &Json) -> Result<Json> {
    const CMD: &str = "insert.timeline";
    let named = match str_param(p, "table") {
        Some(name) => Some(s.doc()?.wb.table(name).ok_or_else(|| bad(CMD, format!("no table named `{name}`")))?),
        None => None,
    };
    let sheet = match named {
        Some((si, _)) => si,
        None => target_sheet(s, p)?,
    };
    let d = s.doc()?;
    let sh = d.wb.sheet(sheet).ok_or(EngineError::NoDocument)?;
    let t = match named {
        Some((_, ti)) => sh.tables.get(ti),
        None => sh.table_at(d.selection.active),
    }
    .ok_or_else(|| EngineError::Other("Select a cell inside a table with dates first, or pass `table`.".into()))?;
    let has_dates = |c: &str| !column_months(&d.wb, sheet, &t.name, c).is_empty();
    let column = match str_param(p, "column") {
        Some(c) => {
            let name = t
                .columns
                .iter()
                .find(|tc| tc.name.eq_ignore_ascii_case(c))
                .map(|tc| tc.name.clone())
                .ok_or_else(|| bad(CMD, format!("table has no column `{c}`")))?;
            if !has_dates(&name) {
                return Err(bad(CMD, format!("column `{name}` has no dates")));
            }
            name
        }
        None => {
            let active = d.selection.active.col.checked_sub(t.range.start.col).and_then(|o| t.columns.get(o as usize)).map(|tc| tc.name.clone());
            active
                .filter(|c| has_dates(c))
                .or_else(|| t.columns.iter().map(|tc| tc.name.clone()).find(|c| has_dates(c)))
                .ok_or_else(|| bad(CMD, "the table has no column of dates"))?
        }
    };
    let table = t.name.clone();
    let at = cell_param_on(s, p, "at", sheet)?
        .unwrap_or_else(|| CellRef::new(t.range.end.row.saturating_add(2).min(gridcraft_core::MAX_ROWS - 1), t.range.start.col));
    let width = f64_param(p, "width").unwrap_or(480.0).clamp(120.0, 10000.0) as f32;
    let height = f64_param(p, "height").unwrap_or(96.0).clamp(60.0, 10000.0) as f32;
    let id = d.wb.next_object_id();
    let timeline = Slicer {
        id,
        table,
        column: column.clone(),
        caption: column,
        anchor: Anchor { cell: at, dx: 4.0, dy: 4.0, width, height, mode: AnchorMode::MoveOnly },
        selected: None,
        columns: 6,
        months: true,
    };
    edit(s, |cx| {
        cx.sheet_mut(sheet)?.slicers.push(timeline);
        Ok(json!({"slicer": id}))
    })
}

fn slicer_select_all(s: &mut Session, p: &Json) -> Result<Json> {
    let (idx, id) = find_slicer(s, p)?;
    let sheet = s.doc()?.wb.active_sheet();
    edit(s, |cx| {
        if let Some(sl) = cx.sheet_mut(sheet)?.slicers.get_mut(idx) {
            sl.selected = None;
        }
        reapply_slicer(&mut cx.wb, sheet, id);
        cx.structural = true;
        Ok(Json::Null)
    })
}

fn slicer_delete(s: &mut Session, p: &Json) -> Result<Json> {
    let (idx, id) = find_slicer(s, p)?;
    let sheet = s.doc()?.wb.active_sheet();
    // Absolute column of the slicer, so its filter criterion can be removed too.
    let abs_col = s.doc().ok().and_then(|d| {
        let sh = d.wb.active()?;
        let sl = sh.slicers.get(idx)?;
        let t = sh.tables.iter().find(|t| t.name.eq_ignore_ascii_case(&sl.table))?;
        let ci = t.column_index(&sl.column)?;
        Some(t.range.start.col + ci as u32)
    });
    edit(s, |cx| {
        let sh = cx.sheet_mut(sheet)?;
        sh.slicers.retain(|x| x.id != id);
        if let (Some(abs), Some(af)) = (abs_col, sh.autofilter.as_mut()) {
            let off = abs.saturating_sub(af.range.start.col);
            af.criteria.retain(|(o, _)| *o != off);
        }
        super::data::apply_filter(&mut cx.wb, sheet);
        cx.structural = true;
        Ok(Json::Null)
    })
}
