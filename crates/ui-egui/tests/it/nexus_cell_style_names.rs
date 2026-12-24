//! NexusOffice: Home ▸ Cell Styles names its styles in the interface language, while the command
//! and the workbook file keep the names other programs know them by.

use egui_kittest::kittest::Queryable;
use gridcraft_ui_egui::i18n::Language;
use serde_json::json;

/// Every built-in style of the gallery and its Vietnamese name.
const VIETNAMESE: &[(&str, &str)] = &[
    ("Normal", "Thường"),
    ("Bad", "Xấu"),
    ("Good", "Tốt"),
    ("Neutral", "Trung tính"),
    ("Calculation", "Tính toán"),
    ("Check Cell", "Ô kiểm tra"),
    ("Explanatory Text", "Chữ giải thích"),
    ("Input", "Nhập liệu"),
    ("Linked Cell", "Ô liên kết"),
    ("Note", "Ghi chú"),
    ("Output", "Kết quả"),
    ("Warning Text", "Chữ cảnh báo"),
    ("Heading 1", "Tiêu đề 1"),
    ("Heading 2", "Tiêu đề 2"),
    ("Heading 3", "Tiêu đề 3"),
    ("Heading 4", "Tiêu đề 4"),
    ("Title", "Tiêu đề chính"),
    ("Total", "Tổng"),
    ("20% - Accent1", "20% - Nhấn 1"),
    ("40% - Accent3", "40% - Nhấn 3"),
    ("60% - Accent6", "60% - Nhấn 6"),
    ("Accent2", "Nhấn 2"),
    ("Comma", "Dấu phẩy"),
    ("Comma [0]", "Dấu phẩy [0]"),
    ("Currency", "Tiền tệ"),
    ("Currency [0]", "Tiền tệ [0]"),
    ("Percent", "Phần trăm"),
];

#[test]
fn cell_style_names_are_vietnamese_and_english_stays_english() {
    for (name, vietnamese) in VIETNAMESE {
        assert_eq!(Language::Vi.tr_cell_style(name), *vietnamese, "{name}");
        assert_eq!(Language::En.tr_cell_style(name), *name);
    }
    // The gallery's wording is its own: the same English label elsewhere keeps its translation.
    assert_ne!(Language::Vi.tr("Title"), Language::Vi.tr_cell_style("Title"));
}

/// The gallery, opened in a Vietnamese interface, offers the styles by their Vietnamese names
/// and none in English; picking one applies the style, and the saved file holds no translated
/// name.
#[test]
fn the_gallery_shows_vietnamese_names_and_the_file_keeps_the_originals() {
    let mut session = crate::support::blank_session();
    session.execute("cell.set", json!({"cell": "B2", "input": "Doanh thu"})).unwrap();
    session.execute("selection.set", json!({"cell": "B2"})).unwrap();
    let mut app = crate::common::app(session);
    app.ui.language = Language::Vi;
    // The bundled faces lack some Vietnamese letters without the optional fonts; names are read
    // from the controls, not from pixels.
    let mut h = crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1200.0, 800.0)), app, 4);
    h.get_by_label(Language::Vi.tr("Cell Styles")).click();
    h.run_steps(4);
    for (name, vietnamese) in VIETNAMESE {
        assert!(h.query_all_by_label(vietnamese).next().is_some(), "{vietnamese} is offered");
        // The names of several words are no other control's: none of them is left in English.
        assert!(!name.contains(' ') || h.query_all_by_label(name).next().is_none(), "{name} is still shown in English");
    }
    let bold = |h: &crate::common::Harness| {
        let doc = h.state().session.active().unwrap();
        let sheet = doc.wb.active().unwrap();
        doc.wb.styles.get(sheet.style_id(gridcraft_engine::core::CellRef::parse("B2").unwrap())).font.bold
    };
    assert!(!bold(&h));
    h.query_all_by_label("Tiêu đề 1").next().expect("the Heading 1 tile").click();
    h.run_steps(4);
    assert!(bold(&h), "Heading 1 is applied by its Vietnamese name");

    // A style of the person's own keeps its name through a save and reopen, and the built-in
    // ones are not written under a translated name.
    let mut wb = (*h.state().session.active().unwrap().wb).clone();
    wb.cell_styles.push(("Heading 1".into(), gridcraft_engine::model::Style::default()));
    let bytes = gridcraft_engine::io::save_bytes(&wb, "styles.xlsx").unwrap();
    let (reopened, _) = gridcraft_engine::io::open_bytes("styles.xlsx", &bytes).unwrap();
    let names: Vec<&str> = reopened.cell_styles.iter().map(|(n, _)| n.as_str()).collect();
    assert!(names.contains(&"Heading 1") && !names.iter().any(|n| n.contains("Tiêu đề")), "{names:?}");
}
