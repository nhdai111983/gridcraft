//! NexusOffice: what is said about a text file or web page with more rows or columns than a sheet has. The
//! part that fits opens as a new workbook, so Save can't write it over the whole file.

use gridcraft_core::{Locale, MAX_COLS, col_to_letters};
use gridcraft_xlsx::CsvCut;
use serde_json::{Value as Json, json};

/// Said first about a file that was opened in part.
pub const OPENED: &str = "This file holds more than one sheet can. The part that fits is open as a new workbook; the rest isn't in it, and the file itself was not changed.";
/// Said first about data that was imported in part.
pub const IMPORTED: &str =
    "This data holds more than one sheet can. Only the part that fits was imported; the rest isn't in the workbook, and the source was not changed.";

/// `lead` ([`OPENED`] or [`IMPORTED`]), then what is left out.
pub(crate) fn warnings(cut: &CsvCut, lead: &str) -> Vec<String> {
    let mut out = vec![lead.to_string()];
    if cut.rows_left > 0 {
        out.push(format!(
            "It has {} rows. The first {} are in the workbook; the last {} are not.",
            grouped(cut.rows),
            grouped(cut.rows - cut.rows_left.min(cut.rows)),
            grouped(cut.rows_left)
        ));
    }
    if cut.rows_wide > 0 {
        out.push(format!(
            "Rows with data past column {}, the last one of a sheet: {}. That data is not in the workbook.",
            col_to_letters(MAX_COLS - 1),
            grouped(cut.rows_wide)
        ));
    }
    out
}

/// `1,200,000`; the interface writes it as its language does.
fn grouped(n: u64) -> String {
    let digits = n.to_string();
    let mut out = String::new();
    for (i, d) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(d);
    }
    out
}

/// `So quy (part).xlsx`, named as [`crate::nexus_repair::title`] names a repaired workbook.
pub(crate) fn title(name: &str, template: Option<&str>, locale: Locale) -> String {
    crate::nexus_repair::named(name, template, if locale == Locale::ViVn { "{name} (một phần)" } else { "{name} (part)" })
}

/// The cut for programs.
pub(crate) fn json(cut: &CsvCut) -> Json {
    json!({"rows": cut.rows, "rowsLeftOut": cut.rows_left, "rowsCutAtLastColumn": cut.rows_wide})
}
