//! The Home ribbon's font name and number format boxes read like input fields: their text starts
//! at the left edge, not in the middle of the box.

use egui::os::OperatingSystem;
use egui_kittest::kittest::Queryable as _;
use gridcraft_engine::Session;
use gridcraft_ui_egui::SheetApp;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, SheetApp>;

fn harness(session: Session) -> Harness {
    crate::common::os_harness(session, OperatingSystem::Nix)
}

fn blank() -> Session {
    let mut s = Session::new();
    s.new_workbook();
    s
}

/// Where `label` is painted inside the button that carries it, as a share of the button's width:
/// 0 at the left edge, 0.5 in the middle.
fn label_position(h: &Harness, label: &str) -> Result<f32, String> {
    let rect = h.get_by_role_and_label(egui::accesskit::Role::Button, label).rect();
    let text = h
        .output()
        .shapes
        .iter()
        .find_map(|shape| match &shape.shape {
            egui::Shape::Text(text) if text.galley.text() == label && rect.contains(text.pos) => Some(text),
            _ => None,
        })
        .ok_or_else(|| format!("`{label}` was not painted inside its button"))?;
    let centre = text.pos.x + text.galley.rect.width() / 2.0;
    Ok((centre - rect.left()) / rect.width())
}

#[test]
fn font_name_box_starts_its_text_at_the_left() -> Result<(), String> {
    for name in ["Arial", "Times New Roman"] {
        let mut session = blank();
        session.execute("home.fontName", json!({"name": name})).map_err(|e| e.to_string())?;
        let h = harness(session);
        let at = label_position(&h, name)?;
        assert!(at < 0.5, "{name} sits at {at:.2} of its box, not left of the middle");
    }
    Ok(())
}

#[test]
fn number_format_box_starts_its_text_at_the_left() -> Result<(), String> {
    let h = harness(blank());
    let at = label_position(&h, "General")?;
    assert!(at < 0.5, "General sits at {at:.2} of its box, not left of the middle");
    Ok(())
}
