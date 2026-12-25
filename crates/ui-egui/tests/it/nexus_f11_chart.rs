//! NexusOffice: F11 charts the data around the selection as columns. The chart goes on the sheet
//! the data is on (there are no chart sheets yet); with nothing to chart, the key says why.

use egui::{Event, Key, Modifiers};
use gridcraft_engine::Session;
use gridcraft_engine::model::ChartKind;
use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

fn sales() -> Session {
    let mut s = crate::support::blank_session();
    let rows = json!([["Tên hàng", "Số lượng", "Thành tiền"], ["Gạo", 10, 250000], ["Đường", 20, 500000], ["Sữa", 30, 750000]]);
    s.execute("range.setValues", json!({"range": "B3", "values": rows})).unwrap();
    s.execute("selection.set", json!({"cell": "C4"})).unwrap();
    s
}

fn vietnamese(session: Session) -> crate::common::Harness {
    let mut app = crate::common::app(session);
    app.ui.language = Language::Vi;
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1200.0, 800.0)), app, 4)
}

fn press(h: &mut crate::common::Harness, modifiers: Modifiers) {
    for pressed in [true, false] {
        h.input_mut().events.push(Event::Key { key: Key::F11, physical_key: None, pressed, repeat: false, modifiers });
    }
    h.run_steps(3);
}

/// (sheets, charts on the active sheet).
fn counts(h: &crate::common::Harness) -> (usize, usize) {
    let wb = &h.state().session.active().unwrap().wb;
    (wb.sheets.len(), wb.active().unwrap().charts.len())
}

#[test]
fn f11_charts_the_list_around_the_selection_as_columns_on_its_sheet() {
    let mut h = vietnamese(sales());
    let before = counts(&h);
    press(&mut h, Modifiers::NONE);
    assert!(h.state().message.is_none(), "{:?}", h.state().message);
    assert_eq!(counts(&h), (before.0, before.1 + 1), "one chart more, on the sheet the data is on");
    let wb = &h.state().session.active().unwrap().wb;
    let chart = wb.active().unwrap().charts.last().unwrap();
    assert_eq!(chart.kind, ChartKind::ColumnClustered);
    // Both columns of figures are charted, against the names beside them.
    assert_eq!(chart.series.len(), 2, "{:?}", chart.series);
    assert!(chart.series.iter().all(|series| series.categories.as_deref().is_some_and(|c| c.contains("$B$4"))), "{:?}", chart.series);
}

#[test]
fn f11_with_nothing_to_chart_says_why_and_other_uses_of_the_key_stay() {
    // An empty sheet: the reason, in the interface's language, and no chart.
    let mut h = vietnamese(crate::support::blank_session());
    let before = counts(&h);
    press(&mut h, Modifiers::NONE);
    let (_, raw) = h.state().message.clone().expect("the key answers");
    let shown = gridcraft_ui_egui::nexus_errors::tr_error(Language::Vi, &raw);
    assert_ne!(shown, Language::Vi.tr(gridcraft_ui_egui::nexus_errors::UNKNOWN_ERROR), "it says why");
    assert_ne!(shown, raw, "in Vietnamese");
    assert_eq!(counts(&h), before);
    // The message has the keyboard now: the key is not for the grid.
    press(&mut h, Modifiers::NONE);
    assert_eq!(counts(&h), before);

    // Shift+F11 is still a new sheet, and no chart.
    let mut h = vietnamese(sales());
    let before = counts(&h);
    press(&mut h, Modifiers::SHIFT);
    assert_eq!(h.state().session.active().unwrap().wb.sheets.len(), before.0 + 1);
    assert_eq!(h.state().session.active().unwrap().wb.sheets.iter().map(|sh| sh.charts.len()).sum::<usize>(), before.1);

    // While a cell is being typed in, the key leaves the sheet alone.
    let mut h = vietnamese(sales());
    h.state_mut().begin_edit(Some("12".into()), false);
    h.run_steps(2);
    press(&mut h, Modifiers::NONE);
    assert_eq!(counts(&h), before);
}
