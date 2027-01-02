//! NexusOffice: a text file with letters past ASCII starts with the UTF-8 byte order mark, so that
//! spreadsheet programs on Windows don't read it in the system's code page.

use gridcraft_core::Locale;
use gridcraft_engine::Session;
use serde_json::{Value as Json, json};

const MARK: &[u8] = b"\xEF\xBB\xBF";

fn session(cell: &str) -> Session {
    let mut s = Session::new();
    s.new_workbook();
    s.set_locale(Locale::ViVn);
    s.execute("range.setValues", json!({"range": "A1", "values": [[cell, 5]]})).unwrap();
    s
}

/// What `command` writes to a file called `name`.
fn written(s: &mut Session, command: &str, name: &str, more: Json) -> Vec<u8> {
    let dir = std::env::temp_dir().join(format!("nexus-csv-mark-{}-{command}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    let mut params = more;
    params["path"] = json!(path.to_str().unwrap());
    s.execute(command, params).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
    bytes
}

fn bytes(s: &mut Session, format: &str) -> Vec<u8> {
    let saved = s.execute("file.saveBytes", json!({"format": format})).unwrap();
    gridcraft_engine::io::base64_decode(saved["base64"].as_str().unwrap()).unwrap()
}

fn open(name: &str, file: &[u8]) -> Session {
    let mut s = Session::new();
    s.set_locale(Locale::ViVn);
    s.execute("file.open", json!({"name": name, "base64": gridcraft_engine::io::base64_encode(file)})).unwrap();
    s
}

fn first_cell(s: &mut Session) -> Json {
    s.execute("cell.get", json!({"cell": "A1"})).unwrap()["value"].clone()
}

#[test]
fn every_way_to_write_a_text_file_marks_vietnamese_and_leaves_ascii_alone() {
    for (text, mark) in [("Nguyễn", MARK), ("Nguyen", b"".as_slice())] {
        let want = |rest: &str| [mark, format!("{text}{rest}\r\n").as_bytes()].concat();
        let mut s = session(text);
        assert_eq!(written(&mut s, "file.exportCsv", "a.csv", json!({})), want(";5"));
        assert_eq!(written(&mut s, "file.exportCsv", "b.csv", json!({"values": true})), want(",5"));
        assert_eq!(bytes(&mut s, "csv"), want(";5"));
        assert_eq!(bytes(&mut s, "tsv"), want("\t5"));
        assert_eq!(written(&mut s, "file.saveAs", "c.txt", json!({})), want("\t5"));
        assert_eq!(written(&mut s, "file.saveAs", "d.csv", json!({})), want(";5"));
    }
}

#[test]
fn a_mark_is_read_as_no_text_and_written_once() {
    for name in ["a.csv", "a.tsv", "a.txt"] {
        let sep = if name == "a.csv" { ";" } else { "\t" };
        let format = if name == "a.csv" { "csv" } else { "tsv" };
        // ASCII with a mark keeps it, ASCII without stays without, and Vietnamese gains one for good.
        for (had, text, has) in [(MARK, "Nguyen", MARK), (b"", "Nguyen", b""), (MARK, "Nguyễn", MARK), (b"", "Nguyễn", MARK)] {
            let body = format!("{text}{sep}5\r\n");
            let mut file = [had, body.as_bytes()].concat();
            for _ in 0..2 {
                let mut s = open(name, &file);
                assert_eq!(first_cell(&mut s), json!(text), "{name}");
                file = bytes(&mut s, format);
                assert_eq!(file, [has, body.as_bytes()].concat(), "{name}");
            }
        }
    }
}

#[test]
fn copied_text_has_no_mark() {
    let mut s = session("Nguyễn");
    s.execute("selection.set", json!({"range": "A1:B1"})).unwrap();
    let copied = s.execute("edit.copy", json!({})).unwrap();
    assert!(copied.to_string().contains("Nguyễn") && !copied.to_string().contains('\u{feff}'), "{copied}");
}
