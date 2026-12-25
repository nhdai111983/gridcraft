//! NexusOffice: how many values a merge of cells would drop. A merged area keeps what its
//! upper-left cell holds and clears the rest; the window asks before that happens.

use std::collections::BTreeSet;

use gridcraft_core::{CellRef, RangeRef};
use gridcraft_model::Sheet;
use serde_json::Value as Json;

use super::{target_ranges, target_sheet};
use crate::Session;

/// Cells an area may have for a merge to clear its other cells; a larger one keeps what they hold.
pub(super) const MAX_CLEARED: u64 = 1_000_000;

/// The way a command merges (`center`, `across`, `cells`); `None` for any other command.
fn how(id: &str) -> Option<&'static str> {
    match id {
        "home.mergeCenter" => Some("center"),
        "home.mergeAcross" => Some("across"),
        "home.mergeCells" => Some("cells"),
        _ => None,
    }
}

/// The cells whose value or formula merging `ranges` clears. A cell that only has a format holds
/// nothing; a formula counts, also when it shows nothing, and so does a value an array spilled.
pub(super) fn lost(sh: &Sheet, ranges: &[RangeRef], how: &str) -> BTreeSet<CellRef> {
    let mut out = BTreeSet::new();
    if how == "unmerge" {
        return out;
    }
    for r in ranges {
        let across = how == "across";
        if !across && r.count() > MAX_CLEARED {
            continue;
        }
        let kept = |c: CellRef| if across { c.col == r.start.col } else { c == r.start };
        let held = sh.cells.iter_range(*r).filter(|(_, x)| x.formula.is_some() || x.py.is_some() || !x.value.is_empty());
        out.extend(held.map(|(c, _)| c).filter(|c| !kept(*c)));
        // What an array shows in the area goes too: it can't spill over merged cells.
        let spilled = sh.spill.range(r.start..=r.end).filter(|(c, v)| r.contains(**c) && !v.is_empty());
        out.extend(spilled.map(|(c, _)| *c).filter(|c| !kept(*c)));
    }
    out
}

/// How many values command `id` with `p` would drop, for a window that asks first: 0 when it is no
/// merge, drops nothing, takes a merge back, or is going to be refused.
pub fn would_drop(s: &Session, id: &str, p: &Json) -> usize {
    let Some(how) = how(id) else { return 0 };
    let (Ok(sheet), Ok(ranges), Ok(d)) = (target_sheet(s, p), target_ranges(s, p), s.doc()) else { return 0 };
    let Some(sh) = d.wb.sheet(sheet) else { return 0 };
    if how == "center" && ranges.iter().all(|r| sh.merges.contains(r)) {
        return 0;
    }
    if ranges.iter().any(|r| !r.is_single() && sh.tables.iter().any(|t| t.range.intersects(r))) {
        return 0;
    }
    let lost = lost(sh, &ranges, how);
    if sh.is_protected() && lost.iter().any(|c| d.wb.styles.get(sh.style_id(*c)).protection.locked) {
        return 0;
    }
    lost.len()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value as Json, json};

    use super::would_drop;
    use crate::Session;

    fn sheet() -> Session {
        let mut s = Session::new();
        s.new_workbook();
        s.execute("range.setValues", json!({"range": "A1", "values": [[1, 2, 3], [4, Json::Null, 6]]})).unwrap();
        s.execute("cell.set", json!({"cell": "B2", "input": "=\"\""})).unwrap();
        s.execute("home.bold", json!({"range": "A3:C5"})).unwrap();
        s
    }

    /// Asked beforehand and told afterwards, the number is the same, and it is how many cells the
    /// merge emptied.
    #[test]
    fn a_merge_says_how_many_values_it_dropped() {
        for (id, range, dropped) in [
            ("home.mergeCenter", "A1:C2", 5),
            ("home.mergeCells", "A1:C2", 5),
            // Each row keeps its first value; the formula that shows nothing is a value.
            ("home.mergeAcross", "A1:C2", 4),
            // Bold cells hold nothing.
            ("home.mergeCells", "A2:A5", 0),
            ("home.mergeCells", "A1:B1,C1:C2", 2),
            ("home.mergeCells", "A1", 0),
        ] {
            let mut s = sheet();
            let p = json!({"range": range});
            assert_eq!(would_drop(&s, id, &p), dropped, "{id} {range}");
            let held =
                |s: &Session| s.doc().unwrap().wb.active().unwrap().cells.iter().filter(|(_, c)| c.formula.is_some() || !c.value.is_empty()).count();
            let before = held(&s);
            let r = s.execute(id, p).unwrap();
            assert_eq!(r["dropped"], json!(dropped), "{id} {range}: {r}");
            assert_eq!(before - held(&s), dropped, "{id} {range}");
        }
    }

    #[test]
    fn values_an_array_spilled_count() {
        let mut s = sheet();
        s.execute("cell.set", json!({"cell": "E1", "input": "=SEQUENCE(3)"})).unwrap();
        assert_eq!(would_drop(&s, "home.mergeCells", &json!({"range": "E1:E3"})), 2);
        assert_eq!(would_drop(&s, "home.mergeCells", &json!({"range": "E3:F3"})), 0);
    }

    #[test]
    fn what_drops_nothing_or_is_refused_is_not_asked_about() {
        let mut s = sheet();
        s.execute("home.mergeCenter", json!({"range": "A1:C2"})).unwrap();
        for id in ["home.mergeCenter", "home.unmergeCells", "home.bold"] {
            assert_eq!(would_drop(&s, id, &json!({"range": "A1:C2"})), 0, "{id}");
        }
        // The same command takes the merge back, and says nothing of values.
        assert!(s.execute("home.mergeCenter", json!({"range": "A1:C2"})).unwrap().get("dropped").is_none());

        // Refused: the cells reach into a table.
        let mut s = sheet();
        s.execute("insert.table", json!({"range": "A1:C2"})).unwrap();
        assert_eq!(would_drop(&s, "home.mergeCells", &json!({"range": "C2:D3"})), 0);

        let mut s = sheet();
        s.execute("review.protectSheet", json!({})).unwrap();
        assert_eq!(would_drop(&s, "home.mergeCells", &json!({"range": "A1:C2"})), 0);
        assert!(s.execute("home.mergeCells", json!({"range": "A1:C2"})).is_err());
    }
}
