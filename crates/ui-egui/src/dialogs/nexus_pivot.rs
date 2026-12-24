//! NexusOffice: the window Insert ▸ PivotTable opens, which asks where the data is and where the
//! report goes. Without it the button built a report from whatever was selected, and on a
//! selection that is no list (a sheet's title, an empty cell) it could only refuse.

use gridcraft_engine::core::{CellRef, RangeRef, Value};
use gridcraft_engine::model::Sheet;
use gridcraft_engine::pivot;
use serde_json::json;

use super::{Dialog, Field};
use crate::SheetApp;

/// New PivotTable: the source list and the cell the report starts at. OK runs
/// `insert.pivotTable`, which puts the report on a new sheet when no place is given.
pub(super) fn create(app: &SheetApp) -> Dialog {
    Dialog::form(
        "createPivotTable",
        "New PivotTable",
        "insert.pivotTable",
        vec![
            Field::Ref { key: "source", label: "Source data:" },
            Field::Ref { key: "destination", label: "Put the report at:" },
            Field::Note("The first row of the source data holds the column labels. Leave the place blank to put the report on a new sheet.".into()),
        ],
        json!({"source": proposed_source(app).unwrap_or_default(), "destination": ""}),
    )
}

/// The list the selection is in, as the source to propose: the table there, else the selected
/// block or the block of filled cells around the active cell, when it has a label over every
/// column and at least one row under them. A row of totals at its foot is left out: summed again
/// with the rows it adds up, it would double every figure. `None` leaves the field for the person
/// to fill.
fn proposed_source(app: &SheetApp) -> Option<String> {
    let doc = app.session.active()?;
    let sheet = doc.wb.active()?;
    let active = doc.selection.active;
    if let Some(table) = sheet.table_at(active) {
        return Some(table.name.clone());
    }
    let selected = doc.selection.current();
    // One cell, or one merged cell, means the list around it.
    let one_cell = selected.is_single() || sheet.merges.contains(&selected);
    let block = if one_cell {
        gridcraft_engine::selection::current_region(sheet, active)
    } else {
        sheet.used_range().and_then(|used| selected.intersection(&used))?
    };
    let block = without_total_row(sheet, block);
    if block.end.row == block.start.row {
        return None;
    }
    let text = pivot::range_text(&sheet.name, block);
    pivot::read_source(&doc.wb, &text, doc.wb.active_sheet()).ok().map(|_| text)
}

/// `block` without its last row when that row is the list's totals: its first text says so.
fn without_total_row(sheet: &Sheet, block: RangeRef) -> RangeRef {
    let label = (block.start.col..=block.end.col).find_map(|col| match sheet.value(CellRef::new(block.end.row, col)) {
        Value::Text(text) => Some(text.to_string()),
        _ => None,
    });
    if block.end.row > block.start.row && label.is_some_and(|text| names_a_total(&text)) {
        RangeRef::new(block.start, CellRef::new(block.end.row - 1, block.end.col))
    } else {
        block
    }
}

/// Whether `label` opens with a word for a total, in Vietnamese or English, in any case, with or
/// without its accents: "Tổng cộng", "TONG", "Cộng", "Total:", "Sum". Without its accents "Cộng"
/// reads like "Công (ty…)", so "cong" counts only with the low tone on it or standing alone.
fn names_a_total(label: &str) -> bool {
    let lower = label.to_lowercase();
    let mut words = lower.split(|c: char| !(c.is_alphanumeric() || is_tone_mark(c))).filter(|w| !w.is_empty());
    let Some(first) = words.next() else { return false };
    let bare: String = first.chars().filter(|c| !is_tone_mark(*c)).map(without_accent).collect();
    match bare.as_str() {
        "tong" | "total" | "totals" | "sum" => true,
        "cong" => first.contains(['ộ', '\u{323}']) || (first == "cong" && words.next().is_none()),
        _ => false,
    }
}

/// An accent typed as a mark of its own after its letter.
fn is_tone_mark(c: char) -> bool {
    ('\u{300}'..='\u{36f}').contains(&c)
}

/// The Vietnamese letter `c` (lower case) without its accent.
fn without_accent(c: char) -> char {
    const LETTERS: [(char, &str); 7] = [
        ('a', "àáảãạăằắẳẵặâầấẩẫậ"),
        ('e', "èéẻẽẹêềếểễệ"),
        ('i', "ìíỉĩị"),
        ('o', "òóỏõọôồốổỗộơờớởỡợ"),
        ('u', "ùúủũụưừứửữự"),
        ('y', "ỳýỷỹỵ"),
        ('d', "đ"),
    ];
    LETTERS.iter().find(|(_, accented)| accented.contains(c)).map_or(c, |(base, _)| *base)
}

#[cfg(test)]
mod tests {
    use super::names_a_total;

    #[test]
    fn a_total_is_told_by_its_first_word_whatever_the_case_or_accents() {
        for label in [
            "Tổng cộng",
            "TỔNG",
            "tong cong",
            "Tổng:",
            "Cộng",
            "CONG",
            "Total",
            "Totals",
            "total (VND)",
            "Sum",
            "Tô\u{309}ng cô\u{323}ng",
            "Co\u{302}\u{323}ng",
        ] {
            assert!(names_a_total(label), "{label}");
        }
        for label in ["Công ty Hoa Mai", "Cong ty Hoa Mai", "Co\u{302}ng ty", "Summary", "Sữa", "Totally", "Bảng tổng", "", "12"] {
            assert!(!names_a_total(label), "{label}");
        }
    }
}
