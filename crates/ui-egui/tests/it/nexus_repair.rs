//! NexusOffice: a damaged workbook opened in the window.

use gridcraft_ui_egui::i18n::Language;
use gridcraft_ui_egui::nexus_errors::{UNKNOWN_ERROR, UNKNOWN_WARNING, tr_error};
use serde_json::json;

/// The name of the new workbook, which Save As suggests, and every paragraph of the message are in
/// the interface's language, with a regional format of another country too.
#[test]
fn a_repaired_workbook_is_named_and_explained_in_the_interface_language() {
    let mut s = crate::support::blank_session();
    for r in 1..=400 {
        s.execute("cell.set", json!({"cell": format!("A{r}"), "input": format!("{}", (r * 7919) % 10007)})).unwrap();
    }
    let bytes = gridcraft_engine::io::save_bytes(&s.doc().unwrap().wb, "a.xlsx").unwrap();
    let sheet = b"xl/worksheets/sheet1.xml";
    let start = bytes.windows(sheet.len()).position(|w| w == sheet).unwrap();
    let packed = u32::from_le_bytes(bytes[start - 12..start - 8].try_into().unwrap()) as usize;
    let cut = gridcraft_engine::io::base64_encode(&bytes[..start + sheet.len() + packed / 2]);

    for (language, region, title) in [(Language::Vi, "en-US", "Sổ quỹ (đã sửa).xlsx"), (Language::En, "vi-VN", "Sổ quỹ (repaired).xlsx")]
    {
        let mut a = crate::common::app(crate::support::blank_session());
        a.ui.language = language;
        a.run("ui.region", json!({"value": region})).unwrap();
        a.run("file.open", json!({"name": "Sổ quỹ.xlsx", "base64": cut})).unwrap();
        let d = a.session.active().unwrap();
        assert_eq!(d.display_title(), title);
        assert!(d.path.is_none());
        let (_, message) = a.message.clone().unwrap();
        if language == Language::Vi {
            let shown = tr_error(language, &message);
            assert_eq!(shown.split("\n\n").count(), message.split("\n\n").count(), "each loss keeps its paragraph: {shown}");
            assert!(![UNKNOWN_ERROR, UNKNOWN_WARNING].iter().any(|t| shown.contains(language.tr(t))) && !shown.contains("Lost"), "{shown}");
        }
    }
}
