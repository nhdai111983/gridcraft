//! NexusOffice: Convert to Range keeps the formulas that read the table. A structured reference
//! (`Sales[Total]`, `[@Q1]`, the table's name alone) becomes the cells it stands for, as in
//! Excel; without its table it would be `#REF!`.

use std::sync::Arc;

use gridcraft_core::{CellRef, RangeRef};
use gridcraft_formula::{Anchor, Expr, RefKind, Reference, SheetSel, StructItem, StructRef, same_name};
use gridcraft_model::{Formula, Workbook};

/// Where a formula lives: its sheet, and its cell when it is a cell's.
type Host = (Option<usize>, Option<CellRef>);

/// Rewrites every formula of `wb` (cells, names, rules, charts…) that reads table `ti` of sheet
/// `si` to plain cell references. Called while the table is still there.
pub(crate) fn plain_references(wb: &mut Workbook, si: usize, ti: usize) {
    let snapshot = wb.clone();
    let Some(sheet) = snapshot.sheet(si) else { return };
    let Some(table) = sheet.tables.get(ti) else { return };
    let is_name = |n: &str| same_name(n, &table.name);
    let reads = |e: &Expr, (host, at): Host| match e {
        Expr::Struct(s) if s.table.is_empty() => host == Some(si) && at.is_some_and(|c| table.range.contains(c)),
        Expr::Struct(s) => is_name(&s.table),
        Expr::Name(n) => is_name(n),
        _ => false,
    };
    let plain = |e: Expr, host: Host| {
        e.map(&mut |x| {
            if !reads(&x, host) {
                return x;
            }
            let whole = StructRef { table: table.name.clone(), specifiers: Vec::new(), col_start: None, col_end: None };
            let s = if let Expr::Struct(s) = &x { s } else { &whole };
            // A row of the table read from outside a cell (a rule, a name) has no cells to name.
            let this_row = s.specifiers.contains(&StructItem::ThisRow);
            let Some(at) = host.1.or((!this_row).then_some(table.range.start)) else { return x };
            match gridcraft_calc::structured_range(&snapshot, host.0.unwrap_or(si), at, s) {
                Ok((_, range)) => {
                    let sheet = if host.0 == Some(si) { SheetSel::Current } else { SheetSel::Named(sheet.name.clone()) };
                    Expr::Ref(Reference { sheet, kind: cells(range, this_row) })
                }
                Err(e) => Expr::Error(e),
            }
        })
    };
    // Cell formulas first: `[@Q1]` depends on the cell it is in.
    for (host, sh) in snapshot.sheets.iter().enumerate() {
        let changed: Vec<(CellRef, Formula)> = sh
            .cells
            .iter()
            .filter_map(|(at, cell)| {
                let old = cell.formula.as_ref()?;
                let new = old.with_expr(|e| Some(plain(e.clone(), (Some(host), Some(at)))).filter(|n| n != e))??;
                Some((at, Formula { array: old.array, dynamic: old.dynamic, ..Formula::from_expr(new) }))
            })
            .collect();
        if changed.is_empty() {
            continue;
        }
        let Some(sh) = wb.sheet_mut(host) else { continue };
        for (at, formula) in changed {
            if let Some(cell) = sh.cells.get_mut(at) {
                cell.formula = Some(Arc::new(formula));
            }
        }
    }
    wb.rewrite_references(&|host, e| plain(e, (host.sheet, None)));
}

/// `range` as Excel writes it here: `$C$5:$C$10`, or `$C7` for a cell of the formula's own row.
fn cells(range: RangeRef, this_row: bool) -> RefKind {
    let anchor = |c: CellRef| Anchor { row: c.row, col: c.col, row_abs: !this_row, col_abs: true };
    if range.is_single() { RefKind::Cell(anchor(range.start)) } else { RefKind::Range(anchor(range.start), anchor(range.end)) }
}

#[cfg(test)]
mod tests {
    use crate::Session;
    use serde_json::{Value as Json, json};

    /// Totals, a calculated column, a formula on another sheet, a defined name and the table's
    /// bare name all keep their values once the table is a plain range, and follow later edits.
    #[test]
    fn formulas_that_read_the_table_keep_their_values() {
        let mut s = Session::new();
        s.new_workbook();
        let set = |s: &mut Session, cell: &str, input: &str| {
            s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
        };
        for (cell, input) in [("A1", "Hàng"), ("B1", "Giá"), ("C1", "Thuế"), ("A2", "Bút"), ("B2", "10"), ("A3", "Vở"), ("B3", "30")] {
            set(&mut s, cell, input);
        }
        s.execute("insert.table", json!({"range": "A1:C3"})).unwrap();
        s.execute("table.rename", json!({"name": "Ban", "cell": "A2"})).unwrap();
        set(&mut s, "C2", "=[@Giá]*2");
        set(&mut s, "C3", "=[@Giá]*2");
        set(&mut s, "E1", "=SUM(Ban[Giá])");
        set(&mut s, "E2", "=Ban[[#Headers],[Giá]]");
        set(&mut s, "E3", "=ROWS(Ban)");
        s.execute("formulas.defineName", json!({"name": "Gia", "refersTo": "=Ban[Giá]"})).unwrap();
        set(&mut s, "E4", "=MAX(Gia)");
        s.execute("home.insertSheet", json!({"name": "Khac"})).unwrap();
        set(&mut s, "A1", "=SUM(Ban[Giá])+1");
        let read = |s: &mut Session| -> Vec<Json> {
            let mut out = Vec::new();
            for (sheet, cells) in [(0, &["C2", "C3", "E1", "E2", "E3", "E4"][..]), (1, &["A1"][..])] {
                s.execute("sheet.activate", json!({"sheet": sheet})).unwrap();
                out.extend(cells.iter().map(|c| s.execute("cell.get", json!({"cell": c})).unwrap()["value"].clone()));
            }
            out
        };
        let before = read(&mut s);
        s.execute("sheet.activate", json!({"sheet": 0})).unwrap();
        s.execute("table.convertToRange", json!({"table": "Ban"})).unwrap();
        assert!(s.doc().unwrap().wb.sheets[0].tables.is_empty());
        assert_eq!(read(&mut s), before);
        s.execute("sheet.activate", json!({"sheet": 0})).unwrap();
        set(&mut s, "B2", "100");
        let after = read(&mut s);
        for i in [0, 2, 5, 6] {
            assert!(after[i].as_f64() > before[i].as_f64(), "formula {i} follows the edit: {} → {}", before[i], after[i]);
        }
    }
}
