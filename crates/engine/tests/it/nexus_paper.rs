//! NexusOffice: new workbooks and sheets are on A4 in a Vietnamese region; files keep their paper.

use gridcraft_engine::Session;
use gridcraft_engine::core::Locale;
use serde_json::json;

fn papers(s: &Session) -> Vec<String> {
    s.active().expect("a workbook").wb.sheets.iter().map(|sheet| sheet.print.paper.clone()).collect()
}

#[test]
fn what_is_new_in_vietnam_is_on_a4() {
    let mut s = Session::new();
    s.new_workbook();
    assert_eq!(papers(&s), ["Letter"]);
    s.set_locale(Locale::ViVn);
    assert_eq!(papers(&s), ["A4"], "the empty workbook the app started with");
    assert!(!s.active().expect("a workbook").is_dirty(), "nothing to save");
    s.execute("home.insertSheet", json!({})).expect("a sheet");
    assert_eq!(papers(&s), ["A4", "A4"]);
    s.execute("file.new", json!({})).expect("a workbook");
    assert_eq!(papers(&s), ["A4"]);
    s.execute("file.new", json!({"sample": "sales"})).expect("a sample");
    assert!(papers(&s).iter().all(|paper| paper == "A4"));
}

#[test]
fn a_file_keeps_its_paper() {
    let mut s = Session::new();
    s.new_workbook();
    let file = s.execute("file.saveBytes", json!({"format": "xlsx"})).expect("bytes");
    s.execute("cell.set", json!({"cell": "A1", "input": "1"})).expect("a value");
    s.set_locale(Locale::ViVn);
    assert_eq!(papers(&s), ["Letter"], "a workbook in use is left alone");
    s.execute("file.open", json!({"base64": file["base64"], "name": "t.xlsx"})).expect("opened");
    assert_eq!(papers(&s), ["Letter"]);
}
