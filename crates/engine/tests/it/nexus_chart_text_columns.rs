//! A chart over a list whose name and unit columns hold text plots only the numbers: the text
//! columns are not series (they have nothing to plot), and the first of them names the categories.

use gridcraft_engine::Session;
use serde_json::json;

/// A goods list, taller than wide so it is plotted by columns: item number, name, unit,
/// quantity, price, amount.
fn goods() -> Session {
    let mut s = Session::new();
    s.new_workbook();
    let rows = json!([
        ["STT", "Tên hàng", "ĐVT", "Số lượng", "Đơn giá", "Thành tiền"],
        [1, "Gạo", "kg", 10, 18000, 180000],
        [2, "Đường", "kg", 5, 22000, 110000],
        [3, "Nước mắm", "chai", 4, 35000, 140000],
        [4, "Dầu ăn", "chai", 6, 45000, 270000],
        [5, "Muối", "gói", 8, 6000, 48000],
        [6, "Trứng", "chục", 3, 30000, 90000],
    ]);
    s.execute("range.setValues", json!({"range": "A1", "values": rows})).unwrap();
    s
}

#[test]
fn text_columns_are_not_series() {
    let mut s = goods();
    s.execute("insert.chart", json!({"range": "A1:F7", "type": "column"})).unwrap();
    let doc = s.doc().unwrap();
    let chart = &doc.wb.sheet(0).unwrap().charts[0];
    let names: Vec<&str> = chart.series.iter().filter_map(|x| x.name.as_deref()).collect();
    for text_column in ["$B$1", "$C$1"] {
        assert!(!names.iter().any(|n| n.ends_with(text_column)), "{text_column} became a series: {names:?}");
    }
    assert!(names.iter().any(|n| n.ends_with("$D$1")), "the numbers are still plotted: {names:?}");
    // The item names label the categories.
    let categories = chart.series.first().and_then(|x| x.categories.as_deref()).unwrap_or_default();
    assert!(categories.contains("$B$2:$B$7"), "categories: {categories:?}");
}

#[test]
fn a_range_of_only_text_still_says_to_select_data() {
    let mut s = goods();
    let r = s.execute("insert.chart", json!({"range": "B1:C7", "type": "column"}));
    // Nothing numeric: either refused, or the text columns kept as before; never an empty chart.
    if r.is_ok() {
        let doc = s.doc().unwrap();
        assert!(!doc.wb.sheet(0).unwrap().charts[0].series.is_empty());
    }
}

#[test]
fn a_default_title_can_be_given_in_the_interface_language() {
    let mut s = goods();
    s.execute("insert.chart", json!({"range": "A1:F7", "type": "column", "defaultTitle": "Tiêu đề biểu đồ"})).unwrap();
    s.execute("chart.addElement", json!({"element": "title", "on": false})).unwrap();
    s.execute("chart.addElement", json!({"element": "title", "on": true, "defaultTitle": "Tiêu đề biểu đồ"})).unwrap();
    let doc = s.doc().unwrap();
    let chart = &doc.wb.sheet(0).unwrap().charts[0];
    assert_eq!(chart.title.as_deref(), Some("Tiêu đề biểu đồ"));
}
