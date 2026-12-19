//! NexusOffice (W1.2): merge workbooks: every sheet of each file is copied into the active
//! workbook, after its own sheets, with its formatting. A sheet name that is already taken gets
//! " (2)", " (3)"…, renamed in its own workbook first so its formulas follow. One undo step.

use std::collections::HashMap;
use std::sync::Arc;

use gridcraft_model::{SheetUid, StyleId, Workbook};
use serde_json::{Value as Json, json};

use super::{CommandSpec, Result, Session, bad, cmd, has_doc};
use crate::DocState;

pub const ID: &str = "file.mergeWorkbooks";

/// The most files and the most sheets one merge brings in.
const MAX_FILES: usize = 100;
const MAX_SHEETS: usize = 1000;

pub fn specs() -> Vec<CommandSpec> {
    vec![cmd!(
        "file.mergeWorkbooks",
        "Merge Workbooks",
        ["File", "Open"],
        None,
        "{paths: [path]} → {sheets: [name]}: copies every sheet of each workbook (.xlsx, .xls, .ods, .csv…) into the active one, after its sheets, with their formatting. A name already taken gets \" (2)\" and the file's formulas follow the rename. One undo step",
        has_doc,
        merge
    )]
}

fn merge(s: &mut Session, p: &Json) -> Result<Json> {
    let paths: Vec<String> =
        p.get("paths").and_then(Json::as_array).map(|a| a.iter().filter_map(Json::as_str).map(str::to_string).collect()).unwrap_or_default();
    if paths.is_empty() {
        return Err(bad(ID, "missing `paths`"));
    }
    if paths.len() > MAX_FILES {
        return Err(bad(ID, format!("at most {MAX_FILES} files at once")));
    }
    if s.doc()?.wb.protected_structure {
        return Err(bad(ID, "the workbook's structure is protected"));
    }
    let locale = s.locale;
    let mut taken: Vec<String> = s.doc()?.wb.sheets.iter().map(|sh| sh.name.clone()).collect();
    let mut tables: Vec<String> = s.doc()?.wb.sheets.iter().flat_map(|sh| sh.tables.iter().map(|t| t.name.to_lowercase())).collect();
    let mut incoming: Vec<Workbook> = Vec::new();
    for path in &paths {
        let bytes = crate::io::read_file(path)?;
        let cx = crate::io::OpenContext { locale, csv_as_text: false };
        let (wb, _) = crate::io::open_bytes_in(path, &bytes, None, &cx)?;
        let wb = renamed(wb, &mut taken)?;
        for t in wb.sheets.iter().flat_map(|sh| sh.tables.iter()) {
            if tables.contains(&t.name.to_lowercase()) {
                return Err(bad(ID, format!("{path}: a table named \"{}\" is already in the workbook; rename one of them first", t.name)));
            }
            tables.push(t.name.to_lowercase());
        }
        incoming.push(wb);
    }
    if incoming.iter().map(|wb| wb.sheets.len()).sum::<usize>() > MAX_SHEETS {
        return Err(bad(ID, format!("at most {MAX_SHEETS} sheets at once")));
    }
    let d = s.doc_mut()?;
    let added = crate::cmd::commit(d, |cx| {
        let mut added = Vec::new();
        for src in &incoming {
            let mut map: HashMap<StyleId, StyleId> = HashMap::new();
            for sheet in &src.sheets {
                let mut sh = (**sheet).clone();
                sh.uid = SheetUid::fresh();
                let mut restyle = |id: StyleId| *map.entry(id).or_insert_with(|| cx.wb.styles.intern(src.styles.get(id).clone()));
                let cells: Vec<_> = sh.cells.iter().map(|(at, c)| (at, c.style)).collect();
                for (at, style) in cells {
                    let new = restyle(style);
                    if let Some(c) = sh.cells.get_mut(at) {
                        c.style = new;
                    }
                }
                for row in sh.rows.values_mut() {
                    row.style = row.style.map(&mut restyle);
                }
                for col in sh.cols.values_mut() {
                    col.style = col.style.map(&mut restyle);
                }
                added.push(sh.name.clone());
                cx.wb.sheets.push(Arc::new(sh));
            }
        }
        cx.structural = true;
        Ok(added)
    })?;
    let n = s.doc()?.wb.sheets.len();
    let d = s.doc_mut()?;
    d.sheet_selections.resize(n, crate::Selection::default());
    Ok(json!({ "sheets": added }))
}

/// `wb` with each sheet whose name is in `taken` renamed to the next free "<name> (n)", through
/// Rename Sheet so the workbook's own formulas follow; the new names join `taken`.
fn renamed(wb: Workbook, taken: &mut Vec<String>) -> Result<Workbook> {
    let mut t = Session::new();
    let names: Vec<String> = wb.sheets.iter().map(|sh| sh.name.clone()).collect();
    t.add_document(DocState::new(wb, None, "merge".into(), crate::Trust::Local));
    for (i, name) in names.iter().enumerate() {
        let lower = |n: &str| n.to_lowercase();
        let final_name = if taken.iter().any(|x| lower(x) == lower(name)) {
            let mut k = 2;
            let fresh = loop {
                let candidate = format!("{} ({k})", name.chars().take(26).collect::<String>());
                if !taken.iter().any(|x| lower(x) == lower(&candidate)) && !names.iter().any(|x| lower(x) == lower(&candidate)) {
                    break candidate;
                }
                k += 1;
            };
            t.execute("sheet.rename", json!({"sheet": i, "name": fresh}))?;
            fresh
        } else {
            name.clone()
        };
        taken.push(final_name);
    }
    Ok((*t.doc()?.wb).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("gc-merge-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Two branch workbooks merge into a third: every sheet arrives after the workbook's own,
    /// a clashing name is renamed with its formulas following, bold stays bold, and one undo
    /// takes it all back.
    #[test]
    fn sheets_of_each_file_join_the_workbook() {
        let dir = tmp("join");
        let save = |name: &str, f: &dyn Fn(&mut Session)| {
            let mut b = Session::new();
            b.new_workbook();
            f(&mut b);
            let path = dir.join(name);
            b.execute("file.saveAs", json!({"path": path.to_string_lossy()})).unwrap();
            path.to_string_lossy().into_owned()
        };
        let a = save("chi-nhanh-a.xlsx", &|b| {
            b.execute("cell.set", json!({"cell": "A1", "input": "10"})).unwrap();
            b.execute("home.bold", json!({"range": "A1", "on": true})).unwrap();
            b.execute("home.insertSheet", json!({"name": "Tổng"})).unwrap();
            b.execute("cell.set", json!({"cell": "A1", "input": "=Sheet1!A1*2"})).unwrap();
        });
        let c = save("chi-nhanh-b.xlsx", &|b| {
            b.execute("cell.set", json!({"cell": "B2", "input": "5"})).unwrap();
        });
        let mut s = Session::new();
        s.new_workbook();
        let r = s.execute(ID, json!({"paths": [a, c]})).unwrap();
        let names: Vec<String> = s.doc().unwrap().wb.sheets.iter().map(|sh| sh.name.clone()).collect();
        assert_eq!(names.len(), 4, "{names:?}");
        assert_eq!(names[0], "Sheet1", "the workbook's own sheet stays first");
        assert_eq!(r["sheets"].as_array().unwrap().len(), 3, "{r}");
        assert!(names.iter().any(|n| n == "Sheet1 (2)") && names.iter().any(|n| n == "Sheet1 (3)"), "{names:?}");
        let tong = names.iter().position(|n| n == "Tổng").unwrap();
        s.execute("sheet.activate", json!({"sheet": tong})).unwrap();
        let cell = s.execute("cell.get", json!({"cell": "A1"})).unwrap();
        assert!(cell["formula"].as_str().unwrap_or_default().contains("Sheet1 (2)"), "the formula follows the rename: {cell}");
        assert_eq!(cell["value"], json!(20.0));
        let a1 = names.iter().position(|n| n == "Sheet1 (2)").unwrap();
        s.execute("sheet.activate", json!({"sheet": a1})).unwrap();
        assert_eq!(s.execute("cell.get", json!({"cell": "A1"})).unwrap()["style"]["font"]["bold"], json!(true), "formatting carries over");
        s.execute("edit.undo", json!({})).unwrap();
        assert_eq!(s.doc().unwrap().wb.sheets.len(), 1, "one undo step");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn nothing_or_a_missing_file_is_refused() {
        let mut s = Session::new();
        s.new_workbook();
        assert!(s.execute(ID, json!({})).is_err());
        assert!(s.execute(ID, json!({"paths": ["/no/such/book.xlsx"]})).is_err());
        assert_eq!(s.doc().unwrap().wb.sheets.len(), 1);
    }
}
