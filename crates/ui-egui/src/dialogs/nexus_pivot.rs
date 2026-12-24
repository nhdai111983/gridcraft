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
/// column and at least one row under them. A row of totals at its foot is left out
/// ([`without_total_row`]): summed again with the rows it adds up, it would double every figure.
/// `None` leaves the field for the person to fill.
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

/// `block` without its last row when that row is the list's totals. Its first text has to say
/// so, and one of its columns has to show it: a row of data whose name happens to open with
/// "Tổng" (a product, a customer) must stay, or the report would miss its figures unnoticed.
fn without_total_row(sheet: &Sheet, block: RangeRef) -> RangeRef {
    let last = block.end.row;
    // The labels, at least two rows of data to add up, and the row in question.
    if last < block.start.row.saturating_add(3) {
        return block;
    }
    let label = (block.start.col..=block.end.col).find_map(|col| match sheet.value(CellRef::new(last, col)) {
        Value::Text(text) => Some(text.to_string()),
        _ => None,
    });
    let above = RangeRef::new(CellRef::new(block.start.row + 1, block.start.col), CellRef::new(last - 1, block.end.col));
    let adds_up = (block.start.col..=block.end.col).any(|col| is_total_of(sheet, CellRef::new(last, col), above));
    if label.is_some_and(|text| names_a_total(&text)) && adds_up { RangeRef::new(block.start, CellRef::new(last - 1, block.end.col)) } else { block }
}

/// Whether the number at `at` totals its column over the rows of `above`: by a formula that sums
/// cells there, or by being the sum of the numbers there. A column where it is neither says
/// nothing either way (an average or a count under the totals).
fn is_total_of(sheet: &Sheet, at: CellRef, above: RangeRef) -> bool {
    let Some(cell) = sheet.cell(at) else { return false };
    let Value::Number(total) = cell.value else { return false };
    if cell.formula.as_ref().is_some_and(|formula| sums_cells_in(&formula.text, above)) {
        return true;
    }
    let numbers: Vec<f64> = (above.start.row..=above.end.row).filter_map(|row| sheet.value(CellRef::new(row, at.col)).as_f64()).collect();
    let sum: f64 = numbers.iter().sum();
    // Two numbers at least: one number under itself is a copy, not a sum.
    numbers.len() >= 2 && (total - sum).abs() <= 1e-9 * total.abs().max(sum.abs()).max(1.0)
}

/// Whether `formula` is a SUM, SUBTOTAL or AGGREGATE over cells inside `above`.
fn sums_cells_in(formula: &str, above: RangeRef) -> bool {
    use gridcraft_engine::formula::Expr;
    let Ok(mut expr) = gridcraft_engine::formula::parse(formula.trim_start_matches('=')) else { return false };
    while let Expr::Paren(inner) = expr {
        expr = *inner;
    }
    let Expr::Call(name, arguments) = &expr else { return false };
    matches!(name.as_str(), "SUM" | "SUBTOTAL" | "AGGREGATE")
        && arguments
            .iter()
            .any(|argument| matches!(argument, Expr::Ref(cells) if above.intersection(&cells.range()).is_some_and(|shared| shared == cells.range())))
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
