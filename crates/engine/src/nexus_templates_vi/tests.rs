use serde_json::{Value, json};

use crate::Session;

fn value(s: &mut Session, cell: &str) -> Value {
    s.execute("cell.get", json!({"cell": cell})).unwrap()["value"].clone()
}

fn number(s: &mut Session, cell: &str) -> f64 {
    let v = value(s, cell);
    v.as_f64().or_else(|| v.get("number").and_then(Value::as_f64)).unwrap_or_else(|| panic!("{cell}: {v}"))
}

fn text(s: &mut Session, cell: &str) -> String {
    let v = s.execute("cell.get", json!({"cell": cell})).unwrap();
    v["display"].as_str().or_else(|| v["value"].as_str()).unwrap_or_default().to_string()
}

/// Every listed template opens as a workbook named after it, with nothing to undo.
#[test]
fn every_template_opens() {
    let mut s = Session::new();
    let list = s.execute(super::super::cmd::nexus_templates::ID, json!({})).unwrap();
    let ids: Vec<String> = list["templates"].as_array().unwrap().iter().map(|t| t["id"].as_str().unwrap().to_string()).collect();
    assert_eq!(ids.len(), super::CATALOG.len());
    for id in ids {
        s.execute("file.new", json!({"sample": id})).unwrap_or_else(|e| panic!("{id}: {e}"));
        let want = super::title(&id).unwrap();
        assert_eq!(s.doc().unwrap().display_title(), want, "{id}");
        let undo = s.execute("history.list", json!({})).unwrap();
        assert!(undo["undo"].as_array().is_none_or(Vec::is_empty), "{id}: {undo}");
    }
}

/// The payroll adds up: take-home pay is gross minus the insurance shares, the total is the sum
/// of the rows, and the total reads back in words.
#[test]
fn the_payroll_adds_up_and_reads_in_words() {
    let mut s = Session::new();
    s.execute("file.new", json!({"sample": "vi.bangluong"})).unwrap();
    let gross = number(&mut s, "G9");
    let net = number(&mut s, "K9");
    assert!(net > 0.0 && net < gross, "{net} < {gross}");
    let total: f64 = (9..=13).map(|r| number(&mut s, &format!("K{r}"))).sum();
    assert!((number(&mut s, "K14") - total).abs() < 0.5);
    let head = s.execute("cell.get", json!({"cell": "B8"})).unwrap();
    assert_eq!(head["style"]["font"]["bold"], json!(true), "the header row is bold: {}", head["style"]);
    let words = text(&mut s, "D16");
    assert!(words.contains("đồng"), "{words}");
}

/// The quotation's grand total includes the tax on the goods.
#[test]
fn the_quotation_adds_the_tax() {
    let mut s = Session::new();
    s.execute("file.new", json!({"sample": "vi.baogia"})).unwrap();
    let goods = number(&mut s, "F16");
    let total = number(&mut s, "F18");
    assert!(total > goods && goods > 0.0, "{total} > {goods}");
    let rate = s.execute("cell.get", json!({"cell": "E17"})).unwrap();
    assert_eq!(rate["text"], "10%", "the rate reads as a rate");
}

/// The cash book carries the balance from line to line.
#[test]
fn the_cash_book_carries_the_balance() {
    let mut s = Session::new();
    s.execute("file.new", json!({"sample": "vi.sothuchi"})).unwrap();
    let last = number(&mut s, "F13");
    let closing = number(&mut s, "F14");
    assert!((last - closing).abs() < 0.5, "{last} = {closing}");
}

#[test]
fn an_unknown_name_is_no_template() {
    assert!(super::build("vi.nope").is_none());
}
