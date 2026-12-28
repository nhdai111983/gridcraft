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
