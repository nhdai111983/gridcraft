//! NexusOffice: a web page opened as a workbook, with a sheet for each of its tables.

use std::collections::HashMap;
use std::sync::Arc;

use gridcraft_core::CellRef;
use gridcraft_model::{HAlign, Sheet, StyleId, Workbook};

use crate::clip_html::{HtmlCell, MAX_TABLES, PageTable, PageTables};
use crate::io::OpenContext;
use crate::{EngineError, Result};

/// The workbook of the page `text`, and its warnings; `None` when the page has no table.
/// `stem` names the sheets when the page doesn't.
pub(crate) fn read(stem: &str, text: &str, cx: &OpenContext) -> Option<Result<(Workbook, Vec<String>)>> {
    let PageTables { mut tables, more } = crate::clip_html::page_tables(text);
    let empty = |table: &PageTable| table.cut.is_none() && table.rows.iter().flatten().all(|cell| cell.num.is_none() && cell.text.trim().is_empty());
    // Tables that only space a page's parts apart get no sheet, unless there is nothing else.
    if !tables.iter().all(empty) {
        tables.retain(|table| !empty(table));
    }
    if tables.is_empty() {
        return None;
    }
    cx.web_page.set(true);
    Some(workbook(tables, more, &names(text), stem, cx))
}

fn workbook(tables: Vec<PageTable>, more: bool, names: &[String], stem: &str, cx: &OpenContext) -> Result<(Workbook, Vec<String>)> {
    let mut wb = Workbook::new();
    let (mut warnings, mut others) = (Vec::new(), Vec::new());
    // The page names all of its sheets, or only the first one is sure.
    let each = names.len() == tables.len();
    let first = names.first().map_or(stem, String::as_str);
    for (i, PageTable { rows, cut }) in tables.into_iter().enumerate() {
        let (mut sheet, said) = sheet(&mut wb, &rows, cx.csv_as_text)?;
        let name = names.get(i).filter(|_| each).map_or(first, String::as_str);
        if i == 0 {
            if let Some(name) = free_name(&wb, name, Some(0)) {
                sheet.name = name;
            }
            wb.sheets = vec![Arc::new(sheet)];
        } else {
            sheet.name = free_name(&wb, name, None).unwrap_or_else(|| wb.next_sheet_name_with(""));
            wb.sheets.push(Arc::new(sheet));
        }
        // A table longer than a sheet says so first, as a text file does.
        if let Some(cut) = cut {
            cx.cut.set(cx.cut.get().or(Some(cut)));
            warnings.extend(
                crate::nexus_csv_cut::warnings(&cut, crate::nexus_csv_cut::OPENED).into_iter().filter(|w| !warnings.contains(w)).collect::<Vec<_>>(),
            );
        }
        others.extend(said);
    }
    if more {
        warnings.push(format!("This page has more than {MAX_TABLES} tables. The first {MAX_TABLES} are open; the rest are not in the workbook."));
    }
    warnings.append(&mut others);
    Ok((wb, warnings))
}

/// One table as a sheet, its styles added to `wb`'s.
fn sheet(wb: &mut Workbook, rows: &[Vec<HtmlCell>], as_text: bool) -> Result<(Sheet, Vec<String>)> {
    // The cells go through the CSV reader, so numbers, dates and text read exactly as they do there.
    let mut tsv = String::new();
    for row in rows {
        let fields: Vec<String> = row.iter().map(|cell| field(cell, as_text)).collect();
        tsv.push_str(&fields.join("\t"));
        tsv.push('\n');
    }
    let opts = gridcraft_xlsx::CsvOptions { delimiter: b'\t', parse_values: !as_text, ..Default::default() };
    let (mut read, report) = gridcraft_xlsx::read_csv_with_report(tsv.as_bytes(), &opts).map_err(|e| EngineError::Other(e.to_string()))?;
    drop(tsv);
    if read.sheets.is_empty() {
        return Ok((Sheet::new("Sheet1"), report.warnings));
    }
    let mut sheet = Arc::unwrap_or_clone(read.sheets.swap_remove(0));
    let header = |at: CellRef| {
        let cell = rows.get(at.row as usize).and_then(|row| row.get(at.col as usize));
        cell.is_some_and(|cell| cell.header && !cell.text.trim().is_empty())
    };
    // Header cells are bold and centred on top of the style the CSV reader gave them, so a
    // date in a header keeps its date format.
    let mut styles: HashMap<(StyleId, bool), StyleId> = HashMap::new();
    let cells: Vec<(CellRef, StyleId)> = sheet.cells.iter().map(|(at, cell)| (at, cell.style)).collect();
    for (at, style) in cells {
        let header = header(at);
        let id = *styles.entry((style, header)).or_insert_with(|| {
            let mut look = read.styles.get(style).clone();
            if header {
                look.font.bold = true;
                look.align.h = HAlign::Center;
            }
            wb.styles.intern(look)
        });
        if id != style {
            sheet.set_style(at, id);
        }
    }
    Ok((sheet, report.warnings))
}

/// What a cell holds, as a field of tab-separated text.
fn field(cell: &HtmlCell, as_text: bool) -> String {
    // The number the page recorded (`x:num`) only when values are read; as text, the cell keeps
    // the text it shows.
    let text = match cell.num.filter(|_| !as_text) {
        Some(n) => gridcraft_core::number_to_text(n),
        // Whitespace is already collapsed; non-breaking spaces stay, as in Excel.
        None => cell.text.clone(),
    };
    if text.contains(['\t', '\n', '\r', '"']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text }
}

/// The names the page gives its sheets (`<x:Name>`, as spreadsheet programs write them).
fn names(text: &str) -> Vec<String> {
    let mut names = Vec::new();
    let mut rest = text;
    while let Some((name, after)) = crate::io::find_between(rest, "<x:Name>", "</x:Name>") {
        let name = crate::clip_html::normalized(name.trim());
        if !name.is_empty() {
            names.push(name);
        }
        rest = after;
        if names.len() > MAX_TABLES {
            break;
        }
    }
    names
}

/// `name` without the characters a sheet name can't hold, cut to 31 characters, and numbered when
/// a sheet of `wb` other than `except` has it. `None` when nothing is left of it, or it is reserved.
fn free_name(wb: &Workbook, name: &str, except: Option<usize>) -> Option<String> {
    let clean: String = name.chars().filter(|c| !matches!(c, ':' | '\\' | '/' | '?' | '*' | '[' | ']')).collect();
    (1..=wb.sheets.len() + 1).find_map(|n| {
        let suffix = if n == 1 { String::new() } else { format!(" ({n})") };
        let room = 31_usize.saturating_sub(suffix.len());
        let start: String = clean.chars().take(room).collect();
        let name = format!("{}{suffix}", start.trim().trim_matches('\''));
        wb.check_sheet_name(&name, except).is_ok().then_some(name)
    })
}
