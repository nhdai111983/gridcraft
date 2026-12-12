//! A chart inserted in the Vietnamese interface gets a Vietnamese placeholder title, not English.

use gridcraft_engine::Session;
use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

#[test]
fn a_new_chart_title_is_in_the_interface_language() -> Result<(), String> {
    let mut s = Session::new();
    s.new_workbook();
    let rows = json!([["Tháng", "Thu", "Chi"], ["T1", 10, 4], ["T2", 12, 5]]);
    s.execute("range.setValues", json!({"range": "A1", "values": rows})).map_err(|e| e.to_string())?;
    s.execute("selection.set", json!({"range": "A1:C3"})).map_err(|e| e.to_string())?;
    let mut app = crate::common::app(s);
    app.ui.language = Language::Vi;
    app.run("insert.chart", json!({"type": "column"}))?;
    let title = app.session.doc().map_err(|e| e.to_string())?.wb.sheet(0).and_then(|sh| sh.charts.first()).and_then(|c| c.title.clone());
    let title = title.unwrap_or_default();
    assert!(!title.is_empty() && title != "Chart Title", "{title:?}");
    assert_eq!(title, Language::Vi.tr("Chart Title"));
    Ok(())
}
