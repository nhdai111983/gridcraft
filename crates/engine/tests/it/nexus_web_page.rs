//! NexusOffice: a web page opens with a sheet for each table, as a new workbook that Save never
//! writes over the page.

use gridcraft_engine::core::{CellRef, Locale, Value};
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

/// The first sheet's cells of `page`, as text or number, opened where `locale` is the region.
fn values(page: &str, locale: Locale) -> Vec<Value> {
    let mut s = Session::new();
    s.set_locale(locale);
    let bytes = gridcraft_engine::io::base64_encode(page.as_bytes());
    s.execute("file.open", json!({"base64": bytes, "name": "trang.html"})).expect("opened");
    first_row(&s)
}

fn first_row(s: &Session) -> Vec<Value> {
    let sheet = s.active().and_then(|d| d.wb.active()).expect("a sheet");
    let used = sheet.used_range().expect("cells");
    (0..=used.end.col).map(|col| sheet.value(CellRef::new(0, col))).collect()
}

#[test]
fn numbers_are_read_the_way_the_cell_the_page_or_the_region_says() {
    let row = |cells: &[&str]| format!("<table><tr>{}</table>", cells.iter().map(|c| format!("<td{c}</td>")).collect::<String>());
    let number = Value::Number;
    let cells = row(&[">1.500", ">1.234.567,89", ">1,500.25"]);
    assert_eq!(values(&format!("<html>{cells}"), Locale::ViVn), [number(1500.0), number(1_234_567.89), Value::from("1,500.25")]);
    let english = values(&format!("<html lang=\"en\">{cells}"), Locale::ViVn);
    assert_eq!(english, [number(1.5), Value::from("1.234.567,89"), number(1500.25)], "the page's language beats the region");
    assert_eq!(values(&format!("<html lang=vi>{cells}"), Locale::EnUs)[0], number(1500.0));
    // What the cell says beats both.
    let exact = row(&[" x:num=\"1500.5\">1.500", " x:str>0123", " style='mso-number-format:\"\\@\"'>0123", ">0123"]);
    let zeros = [number(1500.5), Value::from("0123"), Value::from("0123"), number(123.0)];
    assert_eq!(values(&format!("<html>{exact}"), Locale::ViVn), zeros);
    // Data › From Web reads them the same way, in the region its dialog names.
    let mut s = Session::new();
    s.new_workbook();
    let page = "<html><table><tr><th>a<th>b<tr><td>1.500<td x:str>0123</table>";
    s.execute("data.fromWeb", json!({"html": page, "locale": "vi-VN"})).expect("imported");
    let sheet = s.active().and_then(|d| d.wb.active()).expect("a sheet");
    assert_eq!([0, 1].map(|col| sheet.value(CellRef::new(1, col))), [number(1500.0), Value::from("0123")]);
    assert_eq!(sheet.tables.len(), 1);
}

#[test]
fn a_table_goes_on_after_one_inside_it() {
    let page = "<html><table><tr><td>đầu<table><tr><td>trong<tr><td>nữa</table> cuối<td>b<tr><td>sau<td>c</table><table><tr><td>khác</table>";
    let (s, _) = open("long.html", page);
    let text: Vec<String> = sheets(&s).into_iter().map(|(_, text)| text).collect();
    assert_eq!(text, ["đầu cuối|b/sau|c", "trong/nữa", "khác"]);
    // Missing closing tags: the next table is not inside this one.
    let (s, _) = open("thieu.html", "<html><table><tr><td>a</td></tr><table><tr><td>b</td></tr></table>");
    assert_eq!(sheets(&s).len(), 2);
}

/// Deep nesting takes one pass, not one for each level.
#[test]
fn deep_tables_open() {
    let (s, _) = open("sau.html", &format!("<html>{}x{}", "<table><tr><td>".repeat(20_000), "</table>".repeat(20_000)));
    assert!(!s.active().expect("a workbook").wb.sheets.is_empty());
}

/// Get Data reads a text file once, in its region: what is text there isn't a number after all.
#[test]
fn imported_text_is_not_read_twice() {
    let mut s = Session::new();
    s.new_workbook();
    let text = "a\tb\n1,500.25\t1.500";
    s.execute("data.getData", json!({"text": text, "delimiter": "\t", "locale": "vi-VN"})).expect("imported");
    let sheet = s.active().and_then(|d| d.wb.active()).expect("a sheet");
    assert_eq!([0, 1].map(|col| sheet.value(CellRef::new(1, col))), [Value::from("1,500.25"), Value::Number(1500.0)]);
}

/// A Vietnamese page whose template says `lang="en"` is read by its own numbers.
#[test]
fn a_pages_own_numbers_beat_the_language_it_says() {
    let page = |cells: &str| format!("<html lang=en><table><tr>{cells}</table>");
    let first = |cells: &str| values(&page(cells), Locale::EnUs)[0].clone();
    assert_eq!(first("<td>1.500<td>1.234.567"), Value::Number(1500.0));
    assert_eq!(first("<td>1.500<td>1,234.5<td>1.234.567"), Value::Number(1.5), "evidence for both: the language");
    assert_eq!(first("<td>1.500<td x:str>1.234.567"), Value::Number(1.5), "a cell that says it is text is no evidence");
    assert_eq!(first("<td>1.500</table><table><tr><td>1.234.567"), Value::Number(1500.0), "the whole page is one");
    let mut s = Session::new();
    s.new_workbook();
    let html = "<html lang=en><table><tr><th>a<th>b<tr><td>1.500<td>1.234.567</table>";
    s.execute("data.fromWeb", json!({"html": html})).expect("imported");
    let sheet = s.active().and_then(|d| d.wb.active()).expect("a sheet");
    assert_eq!(sheet.value(CellRef::new(1, 0)), Value::Number(1500.0));
}

fn width(s: &Session, sheet: usize, col: u32) -> f32 {
    s.active().expect("a workbook").wb.sheets[sheet].col_width(col)
}

#[test]
fn columns_are_as_wide_as_the_page_says_or_as_what_they_hold() {
    let long = "chữ ".repeat(200);
    let page = format!(
        "<html lang=vi><table><tr><td>1<td>123.456.789.012<td>{long}<td>Nguyễn Thị Minh Khai</table>\
         <table><col width=150><col style='width:30pt'><col width='20%'><tr><td>a<td>123.456.789.012<td>b</table>"
    );
    let (s, _) = open("so.xls", &page);
    let usual = s.active().expect("a workbook").wb.sheets[0].default_col_width;
    let first: Vec<f32> = (0..4).map(|col| width(&s, 0, col)).collect();
    assert_eq!(first[0], usual, "never narrower");
    assert!(first[1] > usual && first[3] > usual, "{first:?}");
    assert!(first[2] > first[3] && first[2] < usual * 10.0, "a long text doesn't fill the screen: {first:?}");
    assert_eq!((width(&s, 1, 0), width(&s, 1, 2)), (150.0, usual));
    assert_eq!(width(&s, 1, 1), first[1], "a number never shows as ####, whatever the page says");
    assert!(!s.active().expect("a workbook").is_dirty());
}

#[test]
fn an_imported_table_has_the_same_widths() {
    let mut s = Session::new();
    s.new_workbook();
    let long = "chữ ".repeat(200);
    let html = format!("<table><col><col width=150><col><tr><th>Số<th>Tên<th>Ghi chú<tr><td>123,456,789,012<td>a<td>{long}</table>");
    s.execute("data.fromWeb", json!({"html": html})).expect("imported");
    let sheet = s.active().expect("a workbook").wb.active_sheet();
    let usual = s.active().expect("a workbook").wb.sheets[sheet].default_col_width;
    assert!(width(&s, sheet, 0) > usual);
    assert_eq!(width(&s, sheet, 1), 150.0);
    assert!(width(&s, sheet, 2) > usual && width(&s, sheet, 2) < usual * 10.0);
}

/// What the message box says isn't in the bar as well, and what loses nothing gets no box.
#[test]
fn a_warning_is_said_in_one_place() {
    let said = |name: &str, page: &str| {
        let (s, r) = open(name, page);
        let boxes = s.ui_requests.iter().filter_map(|q| if let UiRequest::Message(m) = q { Some(m.clone()) } else { None }).collect::<String>();
        let bar: Vec<String> = r["barWarnings"].as_array().expect("a list").iter().map(|w| w.as_str().expect("text").to_owned()).collect();
        (boxes, bar)
    };
    let (boxes, bar) = said("so.xls", "<html><table><tr><td>1</table>");
    assert_eq!(boxes, "");
    assert!(bar.len() == 1 && bar[0].contains("web page"), "{bar:?}");
    let (boxes, bar) = said("so.xls", &format!("<html>{}", "<table><tr><td>1</table>".repeat(501)));
    assert!(boxes.contains("more than 500 tables") && !boxes.contains("web page"), "{boxes}");
    assert!(bar.len() == 1 && bar[0].contains("web page"), "{bar:?}");
}
