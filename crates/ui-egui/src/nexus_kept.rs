//! NexusOffice: choices a dialog opens with again next time, in this window and after a restart
//! (`UiState::kept_choices`). Only how the user works is kept (whether case counts), never what
//! belongs to one workbook (the text searched for, searching every sheet).

use serde_json::{Map, Value as Json};

use crate::dialogs::Dialog;

const KEPT: &[(&str, &[&str])] = &[("find", &["matchCase", "wholeCell", "findMarks", "replaceMarks"])];

fn keys(name: &str) -> &'static [&'static str] {
    KEPT.iter().find(|(d, _)| *d == name).map_or(&[], |(_, k)| *k)
}

/// Fills in what the dialog doesn't say yet.
pub(crate) fn fill(d: &mut Dialog, kept: &Map<String, Json>) {
    for k in keys(d.name()) {
        if let Some(v) = kept.get(&format!("{}.{k}", d.name())).filter(|v| v.is_boolean())
            && !d.values.contains_key(*k)
        {
            d.values.insert((*k).into(), v.clone());
        }
    }
}

/// Keeps the dialog's choices as they are now.
pub(crate) fn keep(d: &Dialog, kept: &mut Map<String, Json>) {
    for k in keys(d.name()) {
        if let Some(v) = d.values.get(*k).filter(|v| v.is_boolean()) {
            kept.insert(format!("{}.{k}", d.name()), v.clone());
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use egui_kittest::kittest::{NodeT, Queryable};
    use serde_json::json;

    use crate::SheetApp;

    /// "cong van" finds "Công văn", and turning "Match diacritics" on is still so the next time
    /// the dialog opens, after a restart too.
    #[test]
    fn find_ignores_marks_until_told_and_remembers_it() {
        let mut session = gridcraft_engine::Session::new();
        session.new_workbook();
        session.execute("range.setValues", json!({"range": "B3", "values": [["Công văn đến"]]})).unwrap();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(1366.0, 768.0)).with_max_steps(64).build_ui_state(
            |ui, app: &mut SheetApp| {
                app.logic(&ui.ctx().clone());
                app.ui(ui);
            },
            SheetApp::new(session, crate::Services::default()),
        );
        h.run_steps(4);
        h.state_mut().open_dialog("find", json!({}));
        h.run_steps(3);
        h.state_mut().dialog.as_mut().unwrap().values.insert("what".into(), json!("cong van"));
        h.run_steps(2);
        h.get_by_label("Find Next").click();
        h.run_steps(3);
        assert_eq!(h.state().session.active().unwrap().selection.active.a1(), "B3");
        h.get_by_label("Match diacritics").click();
        h.run_steps(3);
        h.get_all_by_label("Close").last().unwrap().click();
        h.run_steps(3);
        assert!(h.state().dialog.is_none());

        let saved = serde_json::to_value(&h.state().ui).unwrap();
        h.state_mut().ui = serde_json::from_value(saved).unwrap();
        h.state_mut().open_dialog("find", json!({}));
        h.run_steps(3);
        assert_eq!(h.get_by_label("Match diacritics").accesskit_node().toggled(), Some(egui::accesskit::Toggled::True));
        assert_eq!(h.state().dialog.as_ref().unwrap().values["what"], "", "the text is not kept");
    }
}
