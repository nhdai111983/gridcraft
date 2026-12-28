//! NexusOffice: a text file that doesn't fit in a sheet, opened in the window.

use gridcraft_ui_egui::i18n::Language;
use gridcraft_ui_egui::nexus_errors::{UNKNOWN_ERROR, UNKNOWN_WARNING, tr_error};
use serde_json::json;

/// The new workbook's name and every paragraph of the message box are in the interface's
/// language, whatever the regional format; so is the import's.
#[test]
fn a_cut_csv_is_named_and_explained_in_the_interface_language() {
    let text = format!("a{}x\n{}7\n", ",".repeat(20_000), "\n".repeat(1_200_000));
    let base64 = gridcraft_engine::io::base64_encode(text.as_bytes());
    for (language, region, title) in [(Language::Vi, "en-US", "Sổ quỹ (một phần).xlsx"), (Language::En, "vi-VN", "Sổ quỹ (part).xlsx")] {
        let mut a = crate::common::app(crate::support::blank_session());
        a.ui.language = language;
        a.run("ui.region", json!({"value": region})).unwrap();
        a.run("file.open", json!({"name": "Sổ quỹ.csv", "base64": base64})).unwrap();
        assert_eq!(a.session.active().unwrap().display_title(), title);
        let opened = a.message.take().unwrap().1;
        a.run("data.fromTextCsv", json!({"text": text, "delimiter": ","})).unwrap();
        let imported = a.message.take().unwrap().1;
        assert_ne!(opened, imported, "an import isn't a new workbook");
        for message in [opened, imported] {
            let shown = tr_error(language, &message);
            assert_eq!(shown.split("\n\n").count(), 3, "{shown}");
            if language == Language::Vi {
                assert!(["1.200.002", "1.048.576", "151.426", "XFD"].iter().all(|n| shown.contains(n)), "{shown}");
                assert!(![UNKNOWN_ERROR, UNKNOWN_WARNING].iter().any(|t| shown.contains(language.tr(t))), "{shown}");
                assert!(!shown.contains("bị hỏng") && !shown.contains("sheet"), "{shown}");
            }
        }
    }
}
