//! NexusOffice: a new workbook is signed by a person, not by the engine's English placeholder.

use crate::common::Harness;
use crate::support::{app_harness, blank_session};
use gridcraft_engine::Session;
use gridcraft_ui_egui::{Services, SheetApp, i18n::Language};

const PLACEHOLDER: &str = "Nexus Sheet User";

fn started(session: Session) -> Harness {
    let mut app = SheetApp::new(session, Services::default());
    app.ui.language = Language::Vi;
    app_harness(app, 3)
}

fn author(app: &SheetApp) -> &str {
    &app.session.active().unwrap().wb.props.author
}

#[test]
fn a_new_workbook_is_not_signed_by_the_placeholder() {
    let mut harness = started(blank_session());
    let app = harness.state_mut();
    let name = app.session.prefs.user_name.clone();
    assert!(!name.is_empty() && name != PLACEHOLDER, "{name}");
    assert_eq!(author(app), name, "the workbook the app started with");
    assert!(!app.session.active().unwrap().is_dirty(), "signing it is no edit");
    assert!(app.session.active().unwrap().undo.is_empty());
    app.session.new_workbook();
    assert_eq!(author(app), name, "and the next one");
}

#[test]
fn a_chosen_name_and_a_files_author_stay() {
    let mut session = Session::new();
    session.prefs.user_name = "Lan".into();
    session.new_workbook();
    let harness = started(session);
    let app = harness.state();
    assert_eq!((app.session.prefs.user_name.as_str(), author(app)), ("Lan", "Lan"));

    let mut session = blank_session();
    session.active_mut().unwrap().path = Some("cu.xlsx".into());
    assert_eq!(author(started(session).state()), PLACEHOLDER);
}
