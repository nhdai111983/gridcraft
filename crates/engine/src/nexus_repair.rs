//! NexusOffice: what `file.open` says and does about a damaged workbook. The reading itself is
//! [`gridcraft_xlsx::read_or_repair`]; here its losses become warnings, a message and JSON.

use gridcraft_core::Locale;
pub use gridcraft_xlsx::{Loss, Repair};
use serde_json::{Value as Json, json};

/// Said first about a workbook that had to be repaired.
pub const REPAIRED: &str = "This file is damaged. What could be read is open as a new workbook; the damaged file was not changed.";
/// Said when a repair lost nothing.
pub const NOTHING_LOST: &str = "Nothing was found missing, but check the workbook before you rely on it.";
/// Most losses listed in the message; the command's result has them all.
const SHOWN: usize = 12;

/// The repair as warnings: what happened, then each loss.
pub(crate) fn warnings(repair: &Repair) -> Vec<String> {
    let mut out = vec![REPAIRED.to_string()];
    if repair.losses.is_empty() {
        out.push(NOTHING_LOST.into());
    }
    out.extend(repair.losses.iter().map(Loss::sentence));
    out
}

/// The message box of a repaired workbook, a paragraph for each loss.
pub fn message(repair: &Repair) -> String {
    let mut all = warnings(repair);
    let more = all.len().saturating_sub(SHOWN + 1);
    if more > 0 {
        all.truncate(SHOWN + 1);
        all.push(format!("{more} more losses are not listed here."));
    }
    all.join("\n\n")
}

/// `So quy (repaired).xlsx`: a workbook of its own, with no file yet. `template` is the name in the
/// interface's language, with `{name}` in it; without one the regional format decides.
pub(crate) fn title(name: &str, template: Option<&str>, locale: Locale) -> String {
    named(name, template, if locale == Locale::ViVn { "{name} (đã sửa)" } else { "{name} (repaired)" })
}

/// The file name of a new workbook made from the file `name`, by `template` or, without one, `own`.
pub(crate) fn named(name: &str, template: Option<&str>, own: &str) -> String {
    let stem = std::path::Path::new(name).file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Book");
    format!("{}.xlsx", template.filter(|t| t.contains("{name}")).unwrap_or(own).replace("{name}", stem))
}

/// The losses for programs: `kind`, the sheet, the rows or cells, and the sentence.
pub(crate) fn lost(repair: &Repair) -> Json {
    let one = |l: &Loss| {
        let mut o = json!({"kind": l.kind(), "text": l.sentence()});
        match l {
            Loss::Sheet { sheet } | Loss::SheetExtras { sheet } | Loss::Unverified { sheet } => o["sheet"] = json!(sheet),
            Loss::Rows { sheet, from, to } => {
                o["sheet"] = json!(sheet);
                o["from"] = json!(from);
                o["to"] = json!(to);
            }
            Loss::Texts { sheet, cells, first } => {
                o["sheet"] = json!(sheet);
                o["cells"] = json!(cells);
                o["first"] = json!(first);
            }
            Loss::Part { part } => o["part"] = json!(part),
            Loss::TextsUnverified | Loss::SheetNames | Loss::Formats => {}
        }
        o
    };
    repair.losses.iter().map(one).collect()
}

#[cfg(test)]
mod tests {
    use serde_json::{Value as Json, json};

    use crate::{Session, UiRequest};

    /// A saved workbook of 400 rows whose file is cut in the middle of the rows' data.
    fn damaged() -> Vec<u8> {
        let mut s = Session::new();
        s.execute("file.new", json!({})).unwrap();
        for r in 1..=400 {
            s.execute("cell.set", json!({"cell": format!("A{r}"), "input": format!("{}", (r * 7919) % 10007)})).unwrap();
        }
        let bytes = crate::io::save_bytes(&s.doc().unwrap().wb, "a.xlsx").unwrap();
        let find = |what: &[u8]| bytes.windows(what.len()).position(|w| w == what).unwrap();
        let start = find(b"xl/worksheets/sheet1.xml");
        let packed = u32::from_le_bytes(bytes[start - 12..start - 8].try_into().unwrap()) as usize;
        bytes[..start + 24 + packed / 2].to_vec()
    }

    #[test]
    fn a_damaged_file_opens_as_a_new_workbook_that_says_what_is_lost() {
        let dir = std::env::temp_dir().join(format!("nexus-repair-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("So quy.xlsx");
        let bytes = damaged();
        std::fs::write(&path, &bytes).unwrap();
        let mut s = Session::new();
        s.locale = gridcraft_core::Locale::ViVn;
        let r = s.execute("file.open", json!({"path": path.to_str().unwrap()})).unwrap();

        assert_eq!(r["repaired"], json!(true), "{r}");
        assert_eq!(r["title"], json!("So quy (đã sửa).xlsx"));
        let rows = r["lost"].as_array().unwrap().iter().find(|l| l["kind"] == "rows").unwrap().clone();
        let from = rows["from"].as_u64().unwrap();
        assert!(from > 1 && from < 400, "{rows}");
        // The rows in front of the loss are there.
        let kept = s.execute("cell.get", json!({"cell": "A1"})).unwrap();
        assert!(kept.to_string().contains("7919"), "{kept}");
        // Said in a message box, and Save has no file: it can't write over the damaged one.
        assert!(
            s.ui_requests
                .iter()
                .any(|q| matches!(q, UiRequest::Message(m) if m.contains(super::REPAIRED) && m.contains(rows["text"].as_str().unwrap())))
        );
        s.execute("file.save", json!({})).unwrap();
        assert!(s.doc().unwrap().path.is_none());
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_good_file_is_not_repaired_and_a_damaged_one_is_not_merged() {
        let good = crate::io::save_bytes(&gridcraft_model::Workbook::new(), "a.xlsx").unwrap();
        let mut s = Session::new();
        let r = s.execute("file.open", json!({"name": "a.xlsx", "base64": crate::io::base64_encode(&good)})).unwrap();
        assert_eq!((&r["repaired"], &r["title"]), (&Json::Null, &json!("a.xlsx")));

        let path = std::env::temp_dir().join(format!("nexus-merge-{}.xlsx", std::process::id()));
        std::fs::write(&path, damaged()).unwrap();
        let e = s.execute("file.mergeWorkbooks", json!({"paths": [path.to_str().unwrap()]})).unwrap_err();
        assert!(e.to_string().contains("is damaged"), "{e}");
        std::fs::remove_file(&path).unwrap();
    }
}
