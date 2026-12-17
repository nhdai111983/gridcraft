use super::controls::{act, anchor_keytip, control_keytip, group, invoke, menu_items, sep, stack};
use super::{Icon, SheetApp, Stroke, StrokeKind, Tokens, Ui, big_button, json, small_button};

pub(super) fn review(app: &mut SheetApp, ui: &mut Ui) {
    group(ui, app, "Proofing", |ui, app| {
        let __k = big_button(ui, Icon::Spell, "Spelling", "Spelling (F7)", false);
        control_keytip(app, ui, &__k, "dialog:spelling");
        if __k.clicked() {
            app.open_dialog("spelling", json!({}));
        }
        let __k = big_button(ui, Icon::Calc, "Workbook\nStatistics", "Workbook Statistics", false);
        control_keytip(app, ui, &__k, "statistics");
        if __k.clicked() {
            app.open_dialog("statistics", json!({}));
        }
        let __k = big_button(ui, Icon::Validation, "Check\nAccessibility", "Check Accessibility", false);
        control_keytip(app, ui, &__k, "dialog:accessibility");
        if __k.clicked() {
            app.open_dialog("accessibility", json!({}));
        }
    });
    sep(ui);
    // NexusOffice: cells typed in the old TCVN3 and VNI fonts to Unicode.
    group(ui, app, "Language", |ui, app| {
        let __k = big_button(ui, Icon::Find, "Convert\nEncoding", "Convert Vietnamese Encoding", false);
        if __k.clicked() {
            let id = gridcraft_engine::cmd::nexus_vn_encoding::ID;
            match app.run(id, json!({})) {
                Ok(out) if out.get("cells").and_then(serde_json::Value::as_u64) == Some(0) => {
                    crate::nexus_announce::say(app, "No text in TCVN3 or VNI fonts was found.");
                }
                Ok(_) => crate::nexus_announce::say(app, "Vietnamese text converted to Unicode"),
                Err(_) => act(app, id, json!({})),
            }
        }
    });
    sep(ui);
    group(ui, app, "Comments", |ui, app| {
        let __k = big_button(ui, Icon::Comment, "New\nComment", "New Comment", false);
        control_keytip(app, ui, &__k, "dialog:comment");
        if __k.clicked() {
            app.open_dialog("comment", json!({"threaded": true}));
        }
        let __k = big_button(ui, Icon::Delete, "Delete", "Delete Comment", false);
        control_keytip(app, ui, &__k, "review.deleteComment");
        if __k.clicked() {
            act(app, "review.deleteComment", json!({}));
        }
        stack(ui, |ui| {
            for (icon, label, tip, id) in
                [(Icon::Left, "Previous", "Previous Comment", "review.previousComment"), (Icon::Right, "Next", "Next Comment", "review.nextComment")]
            {
                if small_button(ui, icon, label, tip, false).clicked() {
                    act(app, id, json!({}));
                    app.grid.ensure_visible = true;
                }
            }
        });
        let shown = app.session.comments_pane;
        let r = big_button(ui, Icon::Comment, "Show\nComments", "Comments pane", false);
        if shown {
            ui.painter().rect_stroke(r.rect, 5.0, Stroke::new(2.0, Tokens::get(ui.ctx()).accent), StrokeKind::Inside);
        }
        if r.clicked() {
            act(app, "review.showComments", json!({"on": !shown}));
            if app.session.comments_pane {
                app.grid.pane = None;
            }
        }
        let notes = big_button(ui, Icon::Note, "Notes", "Notes", true);
        anchor_keytip(app, ui, &notes, &["review.nextComment"]);
        egui::Popup::menu(&notes).show(|ui| {
            menu_items(
                app,
                ui,
                &[
                    ("New Note", "dialog:comment", json!({"threaded": false})),
                    ("Show/Hide Note", "review.showNote", json!({})),
                    ("Show All Notes", "review.showAllNotes", json!({})),
                    ("-", "", json!({})),
                    ("Convert to Comments", "review.convertToComments", json!({})),
                ],
            );
        });
    });
    sep(ui);
    // NexusOffice: Review › Show Changes, in the WPS strip (what NexusOffice ships; it folds
    // groups that don't fit). Upstream's ribbon reaches it through the command search.
    if crate::nexus_wps::compact(ui) {
        group(ui, app, "Changes", |ui, app| {
            let __k = big_button(ui, Icon::Clock, "Show\nChanges", "Show Changes", false);
            control_keytip(app, ui, &__k, "review.showChanges");
            if __k.clicked() || invoke(app, "review.showChanges") {
                app.grid.pane = Some("changes".into());
            }
        });
        sep(ui);
    }
    group(ui, app, "Protect", |ui, app| {
        let protected = app.active_sheet_protected();
        let __k = big_button(ui, Icon::Lock, if protected { "Unprotect\nSheet" } else { "Protect\nSheet" }, "Protect Sheet", false);
        control_keytip(app, ui, &__k, "dialog:protectSheet");
        if __k.clicked() {
            app.open_dialog("protectSheet", json!({}));
        }
        let __k = big_button(ui, Icon::Book, "Protect\nWorkbook", "Protect Workbook structure", false);
        control_keytip(app, ui, &__k, "review.protectWorkbook");
        if __k.clicked() {
            crate::backstage::protect_workbook(app);
        }
        if big_button(ui, Icon::Validation, "Allow Edit\nRanges", "Allow Edit Ranges", false).clicked() {
            app.open_dialog("allowEditRanges", json!({}));
        }
    });
}
