//! NexusOffice: a text file with more rows or columns than a sheet has.

use gridcraft_core::{Locale, MAX_COLS, MAX_ROWS};
use gridcraft_engine::{Session, UiRequest};
use serde_json::{Value as Json, json};

fn in_file<R>(name: &str, text: &str, f: impl FnOnce(&str) -> R) -> R {
    let dir = std::env::temp_dir().join(format!("nexus-csv-cut-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    let r = f(path.to_str().unwrap());
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file on disk was not changed");
    std::fs::remove_dir_all(&dir).unwrap();
    r
}

fn warnings(r: &Json) -> String {
    r["warnings"].as_array().map(|w| w.iter().filter_map(Json::as_str).collect::<Vec<_>>().join("\n")).unwrap_or_default()
}

fn boxes(s: &Session) -> String {
    s.ui_requests.iter().filter_map(|q| if let UiRequest::Message(m) = q { Some(m.as_str()) } else { None }).collect::<Vec<_>>().join("\n")
}

#[test]
fn a_csv_longer_than_a_sheet_opens_apart_from_its_file_and_says_so() {
    let text = format!("{}7\n8\n9\n", "1\n".repeat(MAX_ROWS as usize));
    in_file("So quy.csv", &text, |path| {
        let mut s = Session::new();
        s.locale = Locale::ViVn;
        let r = s.execute("file.open", json!({"path": path})).unwrap();
        let said = warnings(&r);
        assert!(["1,048,579", "1,048,576", " 3 "].iter().all(|n| said.contains(n)), "{r}");
        assert!(!said.contains("damaged") && r["repaired"].is_null(), "{r}");
        assert!(said.lines().all(|w| boxes(&s).contains(w)), "said in a message box: {}", boxes(&s));
        assert_eq!(r["title"], json!("So quy (một phần).xlsx"));
        assert_eq!(s.execute("cell.get", json!({"cell": format!("A{MAX_ROWS}")})).unwrap()["value"], json!(1.0));
        // Save asks where to, so it can't write over the file.
        s.execute("cell.set", json!({"cell": "A1", "input": "2"})).unwrap();
        s.execute("file.save", json!({})).unwrap();
        assert!(s.doc().unwrap().path.is_none());
        assert!(s.ui_requests.iter().any(|q| matches!(q, UiRequest::Dialog(d, _) if d == "saveAs")));

        // Imported and merged, it isn't cut in silence either.
        let r = s.execute("data.fromTextCsv", json!({"path": path})).unwrap();
        assert!(warnings(&r).contains("1,048,579") && boxes(&s).contains(&warnings(&r).replace('\n', "\n\n")), "{r}");
        let e = s.execute("file.mergeWorkbooks", json!({"paths": [path]})).unwrap_err().to_string();
        assert!(e.contains("more than one sheet"), "{e}");
    });
}

#[test]
fn text_wider_than_a_sheet_is_cut_with_a_warning_and_text_that_fits_is_not() {
    // The data is far past the last column, with blank fields before it.
    let past = |n: usize| format!("a{}x\nb\n", "\t".repeat(MAX_COLS as usize + n));
    let blank = format!("a{}\nb\n", "\t".repeat(MAX_COLS as usize + 50));
    let full = format!("a{}x\nb\n", "\t".repeat(MAX_COLS as usize - 1));
    for (text, cut) in [(past(0), true), (past(90), true), (blank, false), (full, false)] {
        for name in ["wide.tsv", "wide.txt"] {
            in_file(name, &text, |path| {
                let mut s = Session::new();
                let r = s.execute("file.open", json!({"path": path})).unwrap();
                assert_eq!(warnings(&r).contains("XFD"), cut, "{r}");
                assert_eq!(s.doc().unwrap().path.is_none(), cut);
                assert_eq!(r["title"] != json!(name), cut, "{r}");
                let r = s.execute("data.getData", json!({"path": path, "delimiter": "\t"})).unwrap();
                assert_eq!(warnings(&r).contains("XFD"), cut, "{r}");
            });
        }
    }
}

/// A page whose only table is `rows` rows of `cells`, with `extra` as its last row.
fn page(rows: usize, cells: &str, extra: &str) -> String {
    format!("<html><body><table>{}{extra}</table></body></html>", format!("<tr>{cells}").repeat(rows))
}

/// A web page's table is a sheet too: rows past the sheet, or past the most cells read from a
/// page, are said and the page on disk is safe from Save.
#[test]
fn a_web_pages_long_table_opens_apart_from_its_file_and_says_so() {
    let past_rows = page(MAX_ROWS as usize, "<td>1", "<tr><td>7<tr><td>8");
    let past_cells = page(600_000, &"<td>1".repeat(10), "<tr><td>7");
    for (text, rows, names) in [(past_rows, "1,048,578", &["Bao cao.html", "Bao cao.xls"][..]), (past_cells, "600,001", &["Bao cao.htm"])] {
        for name in names {
            in_file(name, &text, |path| {
                let mut s = Session::new();
                let r = s.execute("file.open", json!({"path": path})).unwrap();
                assert!(warnings(&r).contains(rows), "{r}");
                assert!(boxes(&s).contains(rows), "{}", boxes(&s));
                assert_eq!((&r["title"], &r["truncated"]), (&json!("Bao cao (part).xlsx"), &json!(true)));
                assert!(s.doc().unwrap().path.is_none());
                // As many rows as it says it opened, each of them whole.
                let (all, left) = (r["leftOut"]["rows"].as_u64().unwrap(), r["leftOut"]["rowsLeftOut"].as_u64().unwrap());
                let used = s.doc().unwrap().wb.sheet(0).unwrap().used_range().unwrap();
                assert_eq!(u64::from(used.end.row) + 1, all - left);
                let last = s.doc().unwrap().wb.sheet(0).unwrap().value(used.end);
                assert_ne!(last, gridcraft_engine::core::Value::Empty);
            });
        }
        let mut s = Session::new();
        s.new_workbook();
        match s.execute("data.fromWeb", json!({"html": text})) {
            Ok(r) => assert!(warnings(&r).contains(rows) && boxes(&s).contains(rows), "{r}"),
            Err(e) => assert!(text.len() > 16 << 20 && e.to_string().contains("too large"), "{e}"),
        }
    }
}

/// Bigger than the clipboard's limit, a page is still a page, and one that fits says nothing.
#[test]
fn a_web_page_that_fits_opens_whole() {
    let wide = format!("<td>{}", "x".repeat(200));
    for text in [page(90_000, &wide, ""), page(MAX_ROWS as usize, "<td>1", "<tr><td> <tr>")] {
        in_file("trang.html", &text, |path| {
            let mut s = Session::new();
            let r = s.execute("file.open", json!({"path": path})).unwrap();
            assert_eq!((&r["warnings"], &r["title"]), (&json!([]), &json!("trang.xlsx")));
            let used = s.doc().unwrap().wb.sheet(0).unwrap().used_range().unwrap();
            assert_eq!((used.end.row as usize + 1, used.end.col), (text.matches("<tr><td>").count() - usize::from(text.contains("<td> ")), 0));
        });
    }
    let past = format!("<table><tr>{}<td>x<tr><td>b</table>", "<td>".repeat(MAX_COLS as usize));
    in_file("rong.html", &past, |path| {
        let r = Session::new().execute("file.open", json!({"path": path})).unwrap();
        assert!(warnings(&r).contains("XFD"), "{r}");
    });
}
