//! NexusOffice: Page Layout ▸ Print Titles: the print area and the rows and columns each printed
//! page repeats.

use gridcraft_engine::core::{CellRef, RangeRef};
use serde_json::json;

use super::{Dialog, Field};
use crate::SheetApp;

/// Opens on the sheet's own settings; OK runs `pageLayout.pageSetup`, one undo step for all.
pub(super) fn open(app: &SheetApp) -> Dialog {
    let print = app.session.active().and_then(|d| d.wb.active()).map(|s| s.print.clone()).unwrap_or_default();
    let rows = print.title_rows.map(|(a, b)| format!("${}:${}", a + 1, b + 1)).unwrap_or_default();
    let cols = print.title_cols.map(|(a, b)| format!("${}:${}", column(a), column(b))).unwrap_or_default();
    Dialog::form(
        "pageSetup",
        "Print Titles",
        "pageLayout.pageSetup",
        vec![
            Field::Ref { key: "printArea", label: "Print area:" },
            Field::Ref { key: "titleRows", label: "Rows to repeat at the top:" },
            Field::Ref { key: "titleCols", label: "Columns to repeat at the left:" },
            Field::Choice {
                key: "pageOrder",
                label: "Page order",
                options: vec![("downThenOver", "Down, then over"), ("overThenDown", "Over, then down")],
            },
        ],
        json!({
            "printArea": print.print_area.map(|r: RangeRef| r.a1()).unwrap_or_default(),
            "titleRows": rows,
            "titleCols": cols,
            "pageOrder": print.page_order.id(),
        }),
    )
}

fn column(col: u32) -> String {
    CellRef::new(0, col).a1().trim_end_matches('1').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::build_params;

    fn app() -> SheetApp {
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        SheetApp::new(session, Default::default())
    }

    #[test]
    fn print_titles_names_the_repeated_rows_and_keeps_them() {
        let mut app = app();
        let mut d = Dialog::open(&mut app, "pageSetup", json!({"tab": "Sheet"})).unwrap();
        d.values.insert("titleRows".into(), json!("1:2"));
        d.values.insert("titleCols".into(), json!("$K:$L"));
        app.run(d.command.unwrap(), build_params(&d)).unwrap();
        let titles = |app: &SheetApp| app.session.active().and_then(|d| d.wb.active()).map(|s| (s.print.title_rows, s.print.title_cols)).unwrap();
        assert_eq!(titles(&app), (Some((0, 1)), Some((10, 11))));
        // Opened again and confirmed unchanged, they stay.
        let d = Dialog::open(&mut app, "pageSetup", json!({"tab": "Sheet"})).unwrap();
        app.run(d.command.unwrap(), build_params(&d)).unwrap();
        assert_eq!(titles(&app), (Some((0, 1)), Some((10, 11))));
    }
}
