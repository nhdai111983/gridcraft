//! NexusOffice: Pictures › Place in Cell and Place over Cells ask with the system's file dialog
//! at once. The dialog with a box for a path is only for a host that has no file dialog.

use serde_json::{Value as Json, json};

use crate::file_dialogs::{AfterPick, FileDialogRequest};
use crate::{SheetApp, dialogs};

const DIALOG: &str = "insertPicture";

/// Where the picture goes, kept from the moment the person asked: the selection may move while
/// the file dialog is open.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Target {
    placement: Json,
    at: String,
    view: Option<(u64, usize)>,
}

/// Opens the dialog `name`, or for a picture the system's file dialog.
pub(crate) fn open(app: &mut SheetApp, name: &str, params: Json) {
    if name != DIALOG {
        app.open_dialog(name, params);
        return;
    }
    let target = Target {
        placement: params.get("placement").cloned().unwrap_or(json!("overCells")),
        at: app.session.active().map(|d| d.selection.active.a1()).unwrap_or_default(),
        view: app.view_key(),
    };
    let request = FileDialogRequest::Open { purpose: "picture".into() };
    if app.ask_file(request, AfterPick::PlacePicture(target.clone())) {
        return;
    }
    // The upstream layout keeps its window with Browse… and a description.
    if app.wps
        && let Some(pick) = &app.services.pick_picture
    {
        if let Some(path) = pick() {
            place(app, &path, &target);
        }
        return;
    }
    app.open_dialog(DIALOG, params);
    dialogs::start_picture_choice(app);
}

/// Puts the picture file `path` where it was asked for.
pub(crate) fn place(app: &mut SheetApp, path: &str, target: &Target) {
    if app.view_key() != target.view {
        let title = app.ui.language.tr("Pictures").to_owned();
        app.message = Some((title, "Return to the original worksheet to insert this picture, or cancel and choose another cell.".into()));
        return;
    }
    let name = std::path::Path::new(path).file_name().and_then(std::ffi::OsStr::to_str).unwrap_or_default();
    app.run_or_alert("insert.picture", json!({"path": path, "alt": name, "placement": target.placement, "at": target.at}));
}
