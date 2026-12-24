//! NexusOffice: the window Insert ▸ PivotTable opens, which asks where the data is and where the
//! report goes. Without it the button built a report from whatever was selected, and on a
//! selection that is no list (a sheet's title, an empty cell) it could only refuse.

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
/// column and at least one row under them. `None` leaves the field for the person to fill.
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
    if block.end.row == block.start.row {
        return None;
    }
    let text = pivot::range_text(&sheet.name, block);
    pivot::read_source(&doc.wb, &text, doc.wb.active_sheet()).ok().map(|_| text)
}
