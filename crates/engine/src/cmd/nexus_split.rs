//! NexusOffice (W1.2): split a workbook, each sheet into a workbook of its own, written beside
//! each other in a folder. A formula that reads another sheet keeps its last value (that sheet
//! isn't in the new file); everything else on the sheet, formulas included, stays as it is.

use std::path::Path;

use gridcraft_model::Visibility;
use serde_json::{Value as Json, json};

use super::{CommandSpec, Result, Session, bad, cmd, has_doc, str_param};
use crate::DocState;

pub const ID: &str = "file.splitSheets";

/// The most sheets one split writes.
const MAX_SHEETS: usize = 1000;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        query "file.splitSheets",
        "Split Workbook by Sheet",
        ["File", "Export"],
        None,
        "{dir, sheets?: [name]} → {files: [path], frozen}: writes each visible sheet (or the named ones) as its own .xlsx in `dir`, named \"<workbook> - <sheet>.xlsx\" (never over an existing file). Formulas reading other sheets keep their last value (`frozen` counts them); the open workbook doesn't change",
        has_doc,
        split
    )]
}

fn split(s: &mut Session, p: &Json) -> Result<Json> {
    let dir = str_param(p, "dir").map(str::trim).filter(|d| !d.is_empty()).ok_or_else(|| bad(ID, "missing `dir`"))?;
    if !Path::new(dir).is_dir() {
        return Err(bad(ID, format!("`{dir}` is not a folder")));
    }
    let d = s.doc()?;
    let wb = (*d.wb).clone();
    let stem = Path::new(&d.display_title()).file_stem().and_then(|x| x.to_str()).unwrap_or("Book").to_string();
    let wanted: Option<Vec<String>> =
        p.get("sheets").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(str::to_string).collect());
    let picked: Vec<usize> = wb
        .sheets
        .iter()
        .enumerate()
        .filter(|(_, sh)| match &wanted {
            Some(names) => names.iter().any(|n| n.eq_ignore_ascii_case(&sh.name)),
            None => sh.visibility == Visibility::Visible,
        })
        .map(|(i, _)| i)
        .take(MAX_SHEETS)
        .collect();
    if picked.is_empty() {
        return Err(bad(ID, "no sheet to split"));
    }
    if wb.protected_structure {
        return Err(bad(ID, "the workbook's structure is protected"));
    }
    let mut files = Vec::new();
    let mut frozen = 0usize;
    for i in picked {
        let (one, n) = only_sheet(&wb, i)?;
        frozen += n;
        let name = wb.sheets.get(i).map(|sh| sh.name.clone()).unwrap_or_default();
        let path = free_path(Path::new(dir), &format!("{} - {}", safe(&stem), safe(&name)));
        let bytes = crate::display::with_locale(one.locale, || crate::io::save_bytes(&one, &path))?;
        crate::io::write_file(&path, &bytes)?;
        files.push(path);
    }
    Ok(json!({"files": files, "frozen": frozen}))
}

/// The workbook with only sheet `i`: its formulas that read other sheets keep their values,
/// then every other sheet is deleted the way Delete Sheet deletes one (so names and links to
/// them become #REF! rather than dangling).
fn only_sheet(wb: &gridcraft_model::Workbook, i: usize) -> Result<(gridcraft_model::Workbook, usize)> {
    let mut wb = wb.clone();
    let mut frozen = 0usize;
    if let Some(sh) = wb.sheets.get_mut(i) {
        let sh = std::sync::Arc::make_mut(sh);
        let cross: Vec<_> = sh.cells.iter().filter(|(_, c)| c.formula.as_ref().is_some_and(|f| f.text.contains('!'))).map(|(at, _)| at).collect();
        for at in cross {
            if let Some(c) = sh.cells.get_mut(at) {
                c.formula = None;
                frozen += 1;
            }
        }
        sh.visibility = Visibility::Visible;
    }
    let keep = wb.sheets.get(i).map(|sh| sh.name.clone()).unwrap_or_default();
    let mut t = Session::new();
    t.add_document(DocState::new(wb, None, keep.clone(), crate::Trust::Local));
    loop {
        let others: Vec<String> = t.doc()?.wb.sheets.iter().map(|sh| sh.name.clone()).filter(|n| *n != keep).collect();
        let Some(other) = others.first() else { break };
        // A hidden sheet can't be the last visible one deleted around: show it first.
        let _ = t.execute("sheet.unhide", json!({"sheet": other}));
        t.execute("home.deleteSheet", json!({"sheet": other}))?;
    }
    let out = (*t.doc()?.wb).clone();
    out.set_active_sheet(0);
    Ok((out, frozen))
}

/// `name` without the characters a Windows file name can't hold.
fn safe(name: &str) -> String {
    let cleaned: String =
        name.chars().map(|c| if matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') || c.is_control() { '_' } else { c }).collect();
    let trimmed = cleaned.trim().trim_end_matches('.').to_string();
    if trimmed.is_empty() { "_".into() } else { trimmed }
}

/// `<dir>/<base>.xlsx`, or `<base> (2).xlsx`… when that is taken.
fn free_path(dir: &Path, base: &str) -> String {
    let mut n = 1;
    loop {
        let file = if n == 1 { format!("{base}.xlsx") } else { format!("{base} ({n}).xlsx") };
        let path = dir.join(file);
        if !path.exists() || n > 999 {
            return path.to_string_lossy().into_owned();
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("gc-split-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn open(path: &str) -> Session {
        let mut s = Session::new();
        s.execute("file.open", json!({"path": path})).unwrap();
        s
    }

    /// Each visible sheet becomes its own file holding just that sheet; a formula on the sheet
    /// stays a formula, one reading another sheet keeps its value, and the open workbook is
    /// unchanged.
    #[test]
    fn each_sheet_becomes_a_workbook() {
        let mut s = Session::new();
        s.new_workbook();
        s.execute("cell.set", json!({"cell": "A1", "input": "2"})).unwrap();
        s.execute("cell.set", json!({"cell": "A2", "input": "=A1*3"})).unwrap();
        s.execute("home.insertSheet", json!({"name": "Chi nhánh 2"})).unwrap();
        s.execute("cell.set", json!({"cell": "B1", "input": "=Sheet1!A2+1"})).unwrap();
        s.execute("home.insertSheet", json!({"name": "Ẩn"})).unwrap();
        s.execute("sheet.hide", json!({"sheet": "Ẩn"})).unwrap();
        let before = s.doc().unwrap().wb.sheets.len();
        let dir = tmp("each");
        let r = s.execute(ID, json!({"dir": dir.to_string_lossy()})).unwrap();
        let files: Vec<String> = r["files"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect();
        assert_eq!(files.len(), 2, "the visible sheets: {files:?}");
        assert_eq!(r["frozen"], 1);
        assert_eq!(s.doc().unwrap().wb.sheets.len(), before, "the open workbook is untouched");
        for f in &files {
            assert_eq!(open(f).doc().unwrap().wb.sheets.len(), 1, "{f}");
        }
        let second = files.iter().find(|f| f.contains("Chi nhánh 2")).unwrap();
        let mut b = open(second);
        let cell = b.execute("cell.get", json!({"cell": "B1"})).unwrap();
        assert!(cell["formula"].is_null(), "another sheet's formula is a value now: {cell}");
        assert_eq!(cell["value"], json!(7.0));
        let first = files.iter().find(|f| f.ends_with("Sheet1.xlsx")).unwrap();
        let mut a = open(first);
        assert!(a.execute("cell.get", json!({"cell": "A2"})).unwrap()["formula"].is_string(), "its own formula stays");
        // A second split doesn't write over the first.
        let again = s.execute(ID, json!({"dir": dir.to_string_lossy(), "sheets": ["Sheet1"]})).unwrap();
        assert!(again["files"][0].as_str().unwrap().ends_with("Sheet1 (2).xlsx"), "{again}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_missing_folder_or_sheet_is_refused() {
        let mut s = Session::new();
        s.new_workbook();
        assert!(s.execute(ID, json!({})).is_err());
        assert!(s.execute(ID, json!({"dir": "/no/such/folder/here"})).is_err());
        let dir = tmp("none");
        assert!(s.execute(ID, json!({"dir": dir.to_string_lossy(), "sheets": ["Nope"]})).is_err());
        assert_eq!(safe("a/b:c?"), "a_b_c_");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
