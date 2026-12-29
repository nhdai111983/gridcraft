//! NexusOffice: a warning about an opened file is in the bar or in the message box, never in both.

use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

#[test]
fn the_bar_does_not_repeat_the_message_box() {
    let table = "<table><tr><td>1</table>";
    // One table; more than are opened, in a file named as a workbook and in one named as a page.
    for (name, tables, boxed, bar) in [("so.xls", 1, false, true), ("so.xls", 501, true, true), ("so.html", 501, true, false)] {
        let app = crate::common::app(crate::support::blank_session());
        let mut h = crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1200.0, 800.0)), app, 4);
        h.state_mut().ui.language = Language::Vi;
        let page = format!("<html>{}", table.repeat(tables));
        let params = json!({"name": name, "base64": gridcraft_engine::io::base64_encode(page.as_bytes())});
        let opened = h.state_mut().run("file.open", params).expect("opened");
        h.state_mut().show_open_warnings(&opened);
        h.run_steps(3);
        let app = h.state();
        assert_eq!(app.message.is_some(), boxed, "{name} {tables}: {:?}", app.message);
        let notice = app.notice.as_ref().map(|notice| notice.text.as_str());
        assert_eq!(notice.is_some_and(|text| text.contains("trang web (HTML)")), bar, "{name} {tables}: {notice:?}");
        assert!(bar || notice.is_none(), "{notice:?}");
        // One warning in the bar, so it doesn't count the one in the box.
        assert!(!notice.is_some_and(|text| text.starts_with('2')), "{notice:?}");
    }
}
