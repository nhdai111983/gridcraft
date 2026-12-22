//! NexusOffice: a number format that makes a number longer than its column widens the column, so
//! the grid paints the number and not `####`.

use gridcraft_engine::Session;
use serde_json::json;

#[test]
fn formatted_numbers_are_painted_in_full() {
    let mut s: Session = crate::support::blank_session();
    for (cell, input) in [("E2", "46000"), ("D2", "35000"), ("C2", "123456789"), ("B2", "=1000000*3")] {
        s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
    }
    s.execute("selection.set", json!({"range": "H20"})).unwrap();
    let mut h = crate::support::harness(s, 4);
    for (command, params) in [
        ("home.numberFormat", json!({"range": "E2", "code": "dd/mm/yyyy"})),
        ("home.comma", json!({"range": "D2"})),
        ("home.accounting", json!({"range": "C2"})),
        ("home.numberFormat", json!({"range": "B2", "code": "#,##0.0000"})),
    ] {
        h.state_mut().run(command, params).unwrap();
    }
    h.run_steps(4);
    let painted =
        |start: &str| h.output().shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text().trim().starts_with(start)));
    for text in ["09/12/2025", "35,000.00", "3,000,000.0000"] {
        assert!(painted(text), "{text} is painted");
    }
    assert!(!painted("##"), "nothing is cut to ####");
}
