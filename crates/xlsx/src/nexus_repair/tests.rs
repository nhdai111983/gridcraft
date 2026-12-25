//! Damaged packages, made in code: what can be read is opened, and every loss is named.

use gridcraft_core::{CellRef, Value};
use gridcraft_model::{Sheet, Workbook};

use super::{Loss, Repair, read_or_repair};
use crate::tests::{CT, ROOT_RELS, make_zip};
use crate::{ReadOptions, read_xlsx, write_xlsx};

const MAIN: &str = r#"xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// A row with a number, a formula and the shared string `r - 1`.
fn row(r: u32) -> String {
    format!(
        r#"<row r="{r}"><c r="A{r}"><v>{}</v></c><c r="B{r}"><f>A{r}*2</f><v>{}</v></c><c r="C{r}" t="s"><v>{}</v></c></row>"#,
        r * 10,
        r * 20,
        r - 1
    )
}

fn sheet(rows: u32) -> String {
    let body: String = (1..=rows).map(row).collect();
    format!(
        r#"<?xml version="1.0"?><worksheet {MAIN}><dimension ref="A1:C{rows}"/><sheetData>{body}</sheetData><mergeCells count="1"><mergeCell ref="E1:F1"/></mergeCells></worksheet>"#
    )
}

/// The parts of a good workbook with two sheets, `Thu` and `Chi`, of 20 rows each.
fn parts() -> Vec<(&'static str, String)> {
    let strings: String = (1..=20).map(|i| format!("<si><t>text {i}</t></si>")).collect();
    let rel = |id: &str, kind: &str, target: &str| format!(r#"<Relationship Id="{id}" Type="{REL}/{kind}" Target="{target}"/>"#);
    let links = [
        rel("rId1", "worksheet", "worksheets/sheet1.xml"),
        rel("rId2", "worksheet", "worksheets/sheet2.xml"),
        rel("rId3", "styles", "styles.xml"),
        rel("rId4", "sharedStrings", "sharedStrings.xml"),
    ]
    .concat();
    vec![
        ("[Content_Types].xml", CT.into()),
        ("_rels/.rels", ROOT_RELS.into()),
        (
            "xl/workbook.xml",
            format!(
                r#"<workbook {MAIN}><sheets><sheet name="Thu" sheetId="1" r:id="rId1"/><sheet name="Chi" sheetId="2" r:id="rId2"/></sheets></workbook>"#
            ),
        ),
        ("xl/_rels/workbook.xml.rels", format!(r#"<Relationships xmlns="{}">{links}</Relationships>"#, super::NS_RELS)),
        ("xl/worksheets/sheet1.xml", sheet(20)),
        ("xl/worksheets/sheet2.xml", sheet(20)),
        ("xl/styles.xml", format!("<styleSheet {MAIN}><cellXfs count=\"1\"><xf/></cellXfs></styleSheet>")),
        ("xl/sharedStrings.xml", format!("<sst {MAIN}>{strings}</sst>")),
    ]
}

fn package(parts: &[(&str, String)]) -> Vec<u8> {
    make_zip(&parts.iter().map(|(n, d)| (*n, d.as_bytes())).collect::<Vec<_>>())
}

/// The good package with one part changed, or left out for `None`.
fn with(part: &str, change: impl Fn(&str) -> Option<String>) -> Vec<u8> {
    let changed: Vec<_> = parts().into_iter().filter_map(|(n, d)| Some((n, if n == part { change(&d)? } else { d }))).collect();
    package(&changed)
}

fn open(bytes: &[u8]) -> (Workbook, Repair) {
    let (wb, _, repair) = read_or_repair(bytes, ReadOptions::default()).unwrap();
    (wb, repair.expect("the file was repaired"))
}

fn at(sheet: &Sheet, a1: &str) -> Value {
    sheet.value(CellRef::parse(a1).unwrap())
}

fn number(sheet: &Sheet, a1: &str) -> Option<f64> {
    match at(sheet, a1) {
        Value::Number(n) => Some(n),
        _ => None,
    }
}

/// Where `needle` starts in the zip's bytes.
fn find(bytes: &[u8], needle: &[u8]) -> usize {
    bytes.windows(needle.len()).position(|w| w == needle).unwrap()
}

#[test]
fn a_good_file_is_not_called_repaired() {
    for good in [package(&parts()), write_xlsx(&Workbook::new()).unwrap()] {
        let (_, _, repair) = read_or_repair(&good, ReadOptions::default()).unwrap();
        assert_eq!(repair, None);
    }
}

#[test]
fn a_sheet_cut_short_names_the_rows_it_lost() {
    let bytes = with("xl/worksheets/sheet1.xml", |d| Some(d[..d.find(r#"<c r="B8""#).unwrap()].to_string()));
    let (wb, repair) = open(&bytes);
    assert_eq!(number(&wb.sheets[0], "A8"), Some(80.0));
    assert_eq!(number(&wb.sheets[1], "A20"), Some(200.0));
    assert!(repair.losses.contains(&Loss::Rows { sheet: "Thu".into(), from: 8, to: Some(20) }), "{repair:?}");
    assert!(repair.losses.contains(&Loss::SheetExtras { sheet: "Thu".into() }), "{repair:?}");
    assert!(!repair.losses.iter().any(|l| l.sentence().contains("Chi")), "{repair:?}");
}

#[test]
fn rows_behind_a_break_are_read_and_keep_their_formulas() {
    let bytes = with("xl/worksheets/sheet1.xml", |d| Some(d.replace(&row(8), "<row r=\"8\"><c r=\"A8\" <<\u{1}")));
    let (wb, repair) = open(&bytes);
    let s = &wb.sheets[0];
    assert_eq!((number(s, "A7"), number(s, "A9")), (Some(70.0), Some(90.0)));
    assert!(s.cell(CellRef::parse("B9").unwrap()).is_some_and(|c| c.formula.is_some()));
    assert!(!s.merges.is_empty());
    assert_eq!(repair.losses, [Loss::Rows { sheet: "Thu".into(), from: 8, to: Some(8) }]);
}

#[test]
fn a_sheet_broken_before_its_rows_still_shows_them() {
    let bytes = with("xl/worksheets/sheet1.xml", |d| Some(d.replace("<sheetData>", "<cols><col min=\"1\"</worksheet><sheetData>")));
    let (wb, repair) = open(&bytes);
    assert_eq!(number(&wb.sheets[0], "A20"), Some(200.0));
    assert_eq!(repair.losses, [Loss::SheetExtras { sheet: "Thu".into() }]);
}

#[test]
fn lost_strings_name_the_cells_that_used_them() {
    let cut = with("xl/sharedStrings.xml", |d| Some(d[..d.find("text 6").unwrap()].to_string()));
    let (wb, repair) = open(&cut);
    assert_eq!(at(&wb.sheets[0], "C5"), Value::Text("text 5".into()));
    assert_eq!(repair.losses.len(), 2, "{repair:?}");
    assert!(repair.losses.contains(&Loss::Texts { sheet: "Chi".into(), cells: 15, first: "C6".into() }), "{repair:?}");

    let (_, repair) = open(&with("xl/sharedStrings.xml", |_| None));
    assert!(repair.losses.contains(&Loss::Texts { sheet: "Thu".into(), cells: 20, first: "C1".into() }), "{repair:?}");
}

#[test]
fn a_file_without_its_styles_or_relationships_opens() {
    let (wb, repair) = open(&with("xl/styles.xml", |_| None));
    assert_eq!(number(&wb.sheets[0], "A20"), Some(200.0));
    assert_eq!(repair.losses, [Loss::Formats]);

    let (wb, repair) = open(&with("xl/_rels/workbook.xml.rels", |_| None));
    assert_eq!(wb.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Thu", "Chi"]);
    assert_eq!(at(&wb.sheets[1], "C20"), Value::Text("text 20".into()));
    assert_eq!(repair.losses, [Loss::SheetNames]);

    let (wb, repair) = open(&with("xl/workbook.xml", |_| None));
    assert_eq!(wb.sheets.len(), 2);
    assert_eq!(number(&wb.sheets[1], "A20"), Some(200.0));
    assert_eq!(repair.losses, [Loss::SheetNames]);

    let (_, repair) = open(&with("xl/worksheets/sheet2.xml", |_| None));
    assert_eq!(repair.losses, [Loss::Sheet { sheet: "Chi".into() }]);
}

#[test]
fn a_zip_cut_short_opens_what_is_in_front_of_the_cut() {
    let good = package(&parts());
    // In the middle of the second sheet's data.
    let start = find(&good, b"xl/worksheets/sheet2.xml") + 24;
    let end = find(&good, b"xl/styles.xml");
    let (wb, repair) = open(&good[..(start + end) / 2]);
    assert_eq!(number(&wb.sheets[0], "A20"), Some(200.0));
    let kinds: Vec<_> = repair.losses.iter().map(Loss::kind).collect();
    for kind in ["rows", "texts", "formats"] {
        assert!(kinds.contains(&kind), "{kinds:?}");
    }
    // Only the zip's directory is missing: nothing is lost.
    let (wb, repair) = open(&good[..find(&good, b"PK\x01\x02")]);
    assert_eq!(at(&wb.sheets[1], "C20"), Value::Text("text 20".into()));
    assert_eq!(repair.losses, []);
}

#[test]
fn a_wrong_checksum_is_said_even_when_all_can_be_read() {
    let mut bytes = package(&parts());
    // The checksum of the first sheet, in the zip's directory and in front of the data.
    let name = b"xl/worksheets/sheet1.xml";
    let local = find(&bytes, name) - 30;
    let central = local + 30 + find(&bytes[local + 31..], name) + 1 - 46;
    bytes[local + 14] ^= 1;
    bytes[central + 16] ^= 1;
    let (wb, repair) = open(&bytes);
    assert_eq!(number(&wb.sheets[0], "A20"), Some(200.0));
    assert_eq!(repair.losses, [Loss::Unverified { sheet: "Thu".into() }]);
}

#[test]
fn what_is_no_workbook_keeps_its_error() {
    let none = |b: &[u8]| read_or_repair(b, ReadOptions::default()).is_err();
    assert!(none(b"") && none(b"PK\x03\x04garbage") && none(&make_zip(&[("content.xml", b"<document/>")])));
}

/// Wherever a file is cut or changed: no panic, and a value is never gone without a word.
#[test]
fn no_damage_passes_in_silence() {
    let good = package(&parts());
    let whole = |wb: &Workbook| {
        wb.sheets.len() == 2
            && wb.sheets.iter().all(|s| {
                (1..=20).all(|r| {
                    number(s, &format!("A{r}")) == Some(f64::from(r) * 10.0)
                        && number(s, &format!("B{r}")) == Some(f64::from(r) * 20.0)
                        && at(s, &format!("C{r}")) == Value::Text(format!("text {r}").into())
                })
            })
    };
    assert!(whole(&read_xlsx(&good).unwrap().0));
    let check = |bytes: &[u8], what: &str| {
        if let Ok((wb, report, repair)) = read_or_repair(bytes, ReadOptions::default()) {
            let said = repair.is_some_and(|r| !r.losses.is_empty()) || !report.warnings.is_empty();
            assert!(said || whole(&wb), "{what}: data lost without a word");
        }
    };
    for n in (0..good.len()).step_by(41) {
        check(&good[..n], &format!("cut at {n}"));
        let mut bytes = good.clone();
        bytes[n] ^= 0xFF;
        check(&bytes, &format!("byte {n} changed"));
    }
    // In the markup of a part, in a zip that is as it should be.
    for part in ["xl/worksheets/sheet1.xml", "xl/sharedStrings.xml", "xl/workbook.xml", "xl/_rels/workbook.xml.rels"] {
        let text = parts().into_iter().find(|(n, _)| *n == part).unwrap().1;
        for n in (0..text.len()).step_by(37) {
            check(&with(part, |d| Some(d[..n].to_string())), &format!("{part} cut at {n}"));
            // The next mark of markup is gone.
            if let Some(at) = text[n..].find(['<', '>', '"']).map(|p| p + n) {
                check(&with(part, |d| Some(format!("{}{}", &d[..at], &d[at + 1..]))), &format!("{part} without its mark at {at}"));
            }
            check(&with(part, |d| Some(format!("{}\0\0\0\0{}", &d[..n], &d[(n + 4).min(d.len())..]))), &format!("{part} with zeros at {n}"));
        }
    }
}

/// `package` with a number of one part's directory entry changed: `field` bytes into the entry.
fn with_entry(mut package: Vec<u8>, part: &str, field: usize, value: u32) -> Vec<u8> {
    let dir = find(&package, b"PK\x01\x02");
    let at = dir + find(&package[dir..], part.as_bytes()) - 46 + field;
    package[at..at + 4].copy_from_slice(&value.to_le_bytes());
    package
}

/// Each limit gives the error (or the warning) it gave before there was a repair, and a file that
/// is damaged as well is not repaired past a limit.
#[test]
fn a_limit_is_never_repaired() {
    let same = |bytes: &[u8], what: &str| {
        let plain = read_xlsx(bytes).map(|(_, r)| r.warnings).map_err(|e| e.to_string());
        let now = read_or_repair(bytes, ReadOptions::default());
        let repaired = now.as_ref().is_ok_and(|(_, _, r)| r.is_some());
        assert!(!repaired, "{what}: repaired");
        assert_eq!(now.map(|(_, r, _)| r.warnings).map_err(|e| e.to_string()), plain, "{what}");
        plain
    };
    let good = package(&parts());
    let sheet1 = "xl/worksheets/sheet1.xml";
    // A part's declared size, whatever part it is, and with other damage beside it.
    for part in [sheet1, "xl/sharedStrings.xml", "xl/workbook.xml", "xl/styles.xml"] {
        assert!(same(&with_entry(good.clone(), part, 24, 540_278_731), part).is_err(), "{part}");
    }
    let damaged = with("xl/worksheets/sheet2.xml", |d| Some(d[..d.len() / 2].to_string()));
    assert!(same(&with_entry(damaged, sheet1, 24, 540_278_731), "size and damage").is_err());
    let nameless = with_entry(with_entry(good.clone(), sheet1, 24, 540_278_731), "xl/workbook.xml", 46, u32::from_le_bytes(*b"xx/w"));
    assert!(same(&nameless, "size and no workbook").is_err());
    // More entries than a package may have.
    let empty = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    let mut z = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for i in 0..=crate::package::MAX_ENTRIES {
        z.start_file(format!("{i}"), empty).unwrap();
    }
    let crowd = z.finish().unwrap().into_inner();
    assert!(same(&crowd, "entries").is_err());
    // The same crowd without its directory has only the headers to be counted by.
    assert!(same(&crowd[..find(&crowd, b"PK\x01\x02")], "entries, cut").is_err());
    // More sheets than a workbook may have.
    let list: String = (1..=5000).map(|i| format!(r#"<sheet name="S{i}" sheetId="{i}" r:id="rId1"/>"#)).collect();
    let sheets = with("xl/workbook.xml", |_| Some(format!("<workbook {MAIN}><sheets>{list}</sheets></workbook>")));
    assert!(same(&sheets, "sheets").is_err());
    // Nested too deep: the sheet is left out with a warning.
    let deep = format!("<worksheet {MAIN}>{}{}</worksheet>", "<a>".repeat(400), "</a>".repeat(400));
    let warnings = same(&with(sheet1, |_| Some(deep.clone())), "nesting").unwrap();
    assert!(!warnings.is_empty());
}
