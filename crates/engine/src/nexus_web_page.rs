//! NexusOffice: a web page opened as a workbook, with a sheet for each of its tables.

use std::collections::HashMap;
use std::sync::Arc;

use gridcraft_core::date::DateSystem;
use gridcraft_core::{CellRef, Locale, RangeRef, Value};
use gridcraft_model::{Cell, HAlign, NumFmt, Sheet, StyleId, StyleTable, Workbook};

use serde_json::{Value as Json, json};

use crate::clip_html::{HtmlCell, MAX_TABLES, PageTable, PageTables};
use crate::io::OpenContext;
use crate::nexus_web_cell::Exact;
use crate::{EngineError, Result, Session};

/// The workbook of the page `text`, and its warnings; `None` when the page has no table.
/// `stem` names the sheets when the page doesn't.
pub(crate) fn read(stem: &str, text: &str, cx: &OpenContext) -> Option<Result<(Workbook, Vec<String>)>> {
    let PageTables { mut tables, more } = crate::clip_html::page_tables(text);
    let empty =
        |table: &PageTable| table.cut.is_none() && table.rows.iter().flatten().all(|cell| cell.exact.is_none() && cell.text.trim().is_empty());
    // Tables that only space a page's parts apart get no sheet, unless there is nothing else.
    if !tables.iter().all(empty) {
        tables.retain(|table| !empty(table));
    }
    if tables.is_empty() {
        return None;
    }
    cx.web_page.set(true);
    let reading = Reading { as_text: cx.csv_as_text, locale: locale(text, &tables).unwrap_or(cx.locale) };
    Some(workbook(PageTables { tables, more }, &names(text), stem, reading, cx))
}

/// How the page `html` writes its numbers: as those in its `tables` that can only be read one way
/// do, else as in the language it says it is in. `None` when neither tells.
pub(crate) fn locale(html: &str, tables: &[PageTable]) -> Option<Locale> {
    let cells = tables.iter().flat_map(|table| table.rows.iter().flatten());
    let texts = cells.filter(|cell| cell.exact.is_none()).map(|cell| cell.text.as_str());
    crate::nexus_web_numbers::convention(texts).or_else(|| crate::nexus_web_cell::locale(html))
}

/// How the cells' text is read.
#[derive(Clone, Copy)]
pub(crate) struct Reading {
    /// Every cell keeps the text it shows.
    pub(crate) as_text: bool,
    /// How numbers and dates are written.
    pub(crate) locale: Locale,
}

fn workbook(
    PageTables { tables, more }: PageTables,
    names: &[String],
    stem: &str,
    reading: Reading,
    cx: &OpenContext,
) -> Result<(Workbook, Vec<String>)> {
    let mut wb = Workbook::new();
    let (mut warnings, mut others) = (Vec::new(), Vec::new());
    // The page names all of its sheets, or only the first one is sure.
    let each = names.len() == tables.len();
    let first = names.first().map_or(stem, String::as_str);
    for (i, PageTable { rows, cut, widths }) in tables.into_iter().enumerate() {
        let (mut sheet, said) = sheet(&mut wb, &rows, reading)?;
        crate::nexus_web_columns::set(&mut sheet, &widths);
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
pub(crate) fn sheet(wb: &mut Workbook, rows: &[Vec<HtmlCell>], reading: Reading) -> Result<(Sheet, Vec<String>)> {
    // The cells go through the CSV reader, so numbers, dates and text read exactly as they do there.
    let mut tsv = String::new();
    for row in rows {
        let fields: Vec<String> = row.iter().map(|cell| field(cell, reading.as_text)).collect();
        tsv.push_str(&fields.join("\t"));
        tsv.push('\n');
    }
    let opts = gridcraft_xlsx::CsvOptions { delimiter: b'\t', parse_values: !reading.as_text, locale: reading.locale, ..Default::default() };
    let (mut read, report) = gridcraft_xlsx::read_csv_with_report(tsv.as_bytes(), &opts).map_err(|e| EngineError::Other(e.to_string()))?;
    drop(tsv);
    if read.sheets.is_empty() {
        return Ok((Sheet::new("Sheet1"), report.warnings));
    }
    let mut sheet = Arc::unwrap_or_clone(read.sheets.swap_remove(0));
    if !reading.as_text {
        put_exact(&mut sheet, &mut read.styles, rows, reading.locale);
    }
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

/// Data › From Web: `page` on a new sheet called `name`, as a table.
pub(crate) fn import(s: &mut Session, page: &PageTable, name: Option<&str>, locale: Locale) -> Result<Json> {
    let mut read = Workbook::new();
    let (table, _) = sheet(&mut read, &page.rows, Reading { as_text: false, locale })?;
    let Some(used) = table.used_range() else { return Err(EngineError::Other("Nothing to import.".into())) };
    let made = s.execute("home.insertSheet", json!({"name": name})).or_else(|_| s.execute("home.insertSheet", json!({})))?;
    crate::cmd::edit(s, |cx| {
        let at = cx.sheet_index();
        for (cell, from) in table.cells.iter() {
            let style = cx.wb.styles.intern(read.styles.get(from.style).clone());
            cx.sheet_mut(at)?.set_cell(cell, Cell { style, ..from.clone() });
            cx.changed.push((at, cell));
        }
        Ok(())
    })?;
    let range = RangeRef::new(CellRef::new(0, 0), used.end);
    let _ = s.execute("insert.table", json!({"range": range.a1(), "header": true}));
    let measure = s.text_width.clone();
    crate::cmd::edit(s, |cx| {
        let at = cx.sheet_index();
        crate::nexus_web_columns::set(cx.sheet_mut(at)?, &page.widths);
        crate::nexus_web_columns::fit(&mut cx.wb, at, measure.as_ref());
        Ok(())
    })?;
    Ok(json!({"sheet": made["name"], "rows": used.end.row + 1, "cols": used.end.col + 1}))
}

/// Puts in the cells that say what they hold: the number itself, in the format its text is written
/// in, or text that no reading turns into a number.
fn put_exact(sheet: &mut Sheet, styles: &mut StyleTable, rows: &[Vec<HtmlCell>], locale: Locale) {
    let cells = rows.iter().enumerate().flat_map(|(r, row)| row.iter().enumerate().map(move |(c, cell)| (CellRef::new(r as u32, c as u32), cell)));
    for (at, cell) in cells {
        let Some(exact) = &cell.exact else { continue };
        let text = |text: &str| (Value::text(text), Some("@"));
        let (value, format) = match exact {
            Exact::Number(n) => (Value::number(*n), format_of(&cell.text, *n, locale)),
            Exact::Bool(b) => (Value::Bool(*b), None),
            Exact::Text(kept) => text(kept),
            Exact::AsShown => text(&cell.text),
        };
        if matches!(&value, Value::Text(text) if text.is_empty()) {
            continue;
        }
        let style = format.map(|code| styles.derive(StyleId::default(), |style| style.num_fmt = NumFmt::new(code))).unwrap_or_default();
        sheet.set_cell(at, Cell { value, style, ..Default::default() });
    }
}

/// The format `n` is shown in as `shown`: a date stays a date. `None` when the text is another
/// number, or a plain one.
fn format_of(shown: &str, n: f64, locale: Locale) -> Option<&'static str> {
    let parsed = gridcraft_core::parse::parse_input_in(shown.trim(), DateSystem::default(), locale);
    let close = matches!(parsed.value, Value::Number(m) if (m - n).abs() <= 0.5_f64.min(n.abs() * 0.05).max(f64::EPSILON));
    parsed.format.filter(|_| close)
}

/// What a cell holds, as a field of tab-separated text.
fn field(cell: &HtmlCell, as_text: bool) -> String {
    // What the cell says it holds is put in as it is (`put_exact`), unless every cell keeps the
    // text it shows. Whitespace is already collapsed; non-breaking spaces stay.
    let text = if cell.exact.is_some() && !as_text { "" } else { cell.text.as_str() };
    if text.contains(['\t', '\n', '\r', '"']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.to_owned() }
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
