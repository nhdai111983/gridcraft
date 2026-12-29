//! NexusOffice: a web page opens with a sheet for each table, as a new workbook that Save never
//! writes over the page.

use gridcraft_engine::core::CellRef;
use gridcraft_engine::{Session, UiRequest};
use serde_json::{Value as Json, json};

fn open(name: &str, page: &str) -> (Session, Json) {
    let mut s = Session::new();
    let r = s.execute("file.open", json!({"base64": gridcraft_engine::io::base64_encode(page.as_bytes()), "name": name})).expect("opened");
    (s, r)
}

/// Each sheet's name and text, row after row.
fn sheets(s: &Session) -> Vec<(String, String)> {
    let wb = &s.active().expect("a workbook").wb;
    let text = |i: usize| {
        let used = wb.sheets[i].used_range().expect("cells");
        gridcraft_engine::display::range_text(wb, i, used).trim_end().replace('\n', "/").replace('\t', "|")
    };
    wb.sheets.iter().enumerate().map(|(i, sheet)| (sheet.name.clone(), text(i))).collect()
}

#[test]
fn every_table_has_its_own_sheet() {
    let page = "<html><!-- <table><tr><td>ghi chú</table> --><script>'<table><tr><td>mã'</script><p>Lời dẫn</p>\
        <table><tr><th>Tháng<th>Thu<tr><td>1<td>10</table><table><tr><td> </table>\
        <TABLE border=1><tr><td>2026-01-02<td>b</TABLE>";
    let (s, r) = open("Báo cáo.html", page);
    assert_eq!(
        sheets(&s),
        [("Báo cáo".to_owned(), "Tháng|Thu/1|10".to_owned()), ("Báo cáo (2)".to_owned(), "2026-01-02|b".to_owned())],
        "no sheet for a comment, a script or an empty table"
    );
    assert_eq!(r["warnings"], json!([]));
    let wb = &s.active().expect("a workbook").wb;
    let bold = |sheet: usize| wb.styles.get(wb.sheets[sheet].style_id(CellRef::new(0, 0))).font.bold;
    assert!(bold(0) && !bold(1), "each sheet has its own headers");
}

#[test]
fn sheets_take_the_names_the_page_gives_them() {
    let table = "<table><tr><td>x</table>";
    let named = |names: &[&str]| names.iter().map(|n| format!("<x:Name>{n}</x:Name>")).collect::<String>();
    let names = |page: &str| sheets(&open("tep.xls", page).0).into_iter().map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(names(&format!("<html>{}{table}{table}", named(&["Thu", "Chi"]))), ["Thu", "Chi"]);
    // One name for two tables, and names a sheet can't have.
    let long = "a".repeat(40);
    assert_eq!(names(&format!("<html>{}{table}{table}", named(&[&long]))), ["a".repeat(31), format!("{} (2)", "a".repeat(27))]);
    assert_eq!(names(&format!("<html>{}{table}{table}", named(&["Quý/1", "quý1"]))), ["Quý1", "quý1 (2)"]);
}

#[test]
fn saving_never_replaces_the_page() {
    for name in ["trang.html", "xuat.xls", "khong-duoi"] {
        let path = std::env::temp_dir().join(format!("nexus-page-{}-{name}", std::process::id()));
        let page = "<html><p>Lời dẫn</p><table><tr><td>1</table>";
        std::fs::write(&path, page).expect("written");
        let mut s = Session::new();
        s.execute("file.open", json!({"path": path.to_string_lossy()})).expect("opened");
        assert_eq!(s.active().expect("a workbook").path, None, "{name}");
        assert!(s.active().expect("a workbook").title.ends_with(".xlsx"));
        s.execute("cell.set", json!({"cell": "A1", "input": "2"})).expect("edited");
        s.take_ui_requests();
        s.execute("file.save", json!({})).expect("asks");
        assert!(matches!(s.take_ui_requests().as_slice(), [UiRequest::Dialog(dialog, _)] if dialog == "saveAs"), "{name}: Save asks where");
        assert_eq!(std::fs::read_to_string(&path).expect("still there"), page);
        std::fs::remove_file(path).expect("removed");
    }
}

#[test]
fn a_page_of_too_many_tables_says_so() {
    let (s, r) = open("nhieu.html", &format!("<html>{}", "<table><tr><td>1</table>".repeat(501)));
    assert_eq!(s.active().expect("a workbook").wb.sheets.len(), 500);
    assert!(r["warnings"][0].as_str().is_some_and(|w| w.contains("more than 500 tables")), "{}", r["warnings"]);
}
