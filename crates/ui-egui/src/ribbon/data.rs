use super::controls::{act, control_keytip, group, keytip, menu_items, sep, stack};
use super::{Icon, SheetApp, Ui, big_button, json, keytip_table, small_button};

pub(super) fn data(app: &mut SheetApp, ui: &mut Ui) {
    group(ui, app, "Get & Transform Data", |ui, app| {
        let gd = big_button(ui, Icon::Folder, "Get Data\n(Text/CSV)", "Import a text or CSV file", false);
        control_keytip(app, ui, &gd, "data.getData");
        if gd.clicked() {
            app.open_dialog("open", json!({}));
        }
        let web = big_button(ui, Icon::Link, "From\nWeb", "Import a table from a web page", false);
        control_keytip(app, ui, &web, "data.fromWeb");
        if web.clicked() {
            app.open_dialog("fromWeb", json!({}));
        }
    });
    sep(ui);
    group(ui, app, "Sort & Filter", |ui, app| {
        stack(ui, |ui| {
            let __k = small_button(ui, Icon::SortAsc, "", "Sort A to Z", false);
            control_keytip(app, ui, &__k, "data.sortAscending");
            if __k.clicked() {
                act(app, "data.sortAscending", json!({}));
            }
            let __k = small_button(ui, Icon::SortDesc, "", "Sort Z to A", false);
            control_keytip(app, ui, &__k, "data.sortDescending");
            if __k.clicked() {
                act(app, "data.sortDescending", json!({}));
            }
        });
        let __k = big_button(ui, Icon::SortFilter, "Sort", "Custom Sort", false);
        control_keytip(app, ui, &__k, "dialog:sort");
        if __k.clicked() {
            app.open_dialog("sort", json!({}));
        }
        let __k = big_button(ui, Icon::Filter, "Filter", "Filter", false);
        // On while the sheet has an AutoFilter, or the table at the active cell shows its
        // filter buttons: what clicking it turns off.
        let filtering = app.session.active().is_some_and(|d| {
            d.wb.active().is_some_and(|sh| sh.autofilter.is_some() || sh.table_at(d.selection.active).is_some_and(|t| t.filter_button))
        });
        if filtering {
            let t = super::Tokens::get(ui.ctx());
            ui.painter().rect_stroke(__k.rect, 5.0, egui::Stroke::new(1.0, t.separator), egui::StrokeKind::Inside);
        }
        crate::widgets::mark_toggle(ui, &__k, "Filter", filtering);
        control_keytip(app, ui, &__k, "data.filter");
        if __k.clicked() {
            act(app, "data.filter", json!({}));
        }
        stack(ui, |ui| {
            let __k = small_button(ui, Icon::Eraser, "Clear", "Clear Filter", false);
            control_keytip(app, ui, &__k, "data.clearFilter");
            if __k.clicked() {
                act(app, "data.clearFilter", json!({}));
            }
            let __k = small_button(ui, Icon::Redo, "Reapply", "Reapply", false);
            control_keytip(app, ui, &__k, "data.reapply");
            if __k.clicked() {
                act(app, "data.reapply", json!({}));
            }
            let __k = small_button(ui, Icon::Filter, "Advanced", "Advanced Filter", false);
            control_keytip(app, ui, &__k, "dialog:advancedFilter");
            if __k.clicked() {
                app.open_dialog("advancedFilter", json!({}));
            }
        });
    });
    sep(ui);
    group(ui, app, "Data Tools", |ui, app| {
        let __k = big_button(ui, Icon::TextColumns, "Text to\nColumns", "Text to Columns", false);
        control_keytip(app, ui, &__k, "dialog:textToColumns");
        if __k.clicked() {
            app.open_dialog("textToColumns", json!({}));
        }
        let __k = big_button(ui, Icon::FillDown, "Flash\nFill", "Flash Fill", false);
        control_keytip(app, ui, &__k, "edit.flashFill");
        if __k.clicked() {
            act(app, "edit.flashFill", json!({}));
        }
        let __k = big_button(ui, Icon::Duplicates, "Remove\nDuplicates", "Remove Duplicates", false);
        control_keytip(app, ui, &__k, "dialog:removeDuplicates");
        if __k.clicked() {
            app.open_dialog("removeDuplicates", json!({}));
        }
        // NexusOffice: the command had no window, so nobody could use it.
        if big_button(ui, Icon::Consolidate, "Consolidate", "Consolidate", false).clicked() {
            app.open_dialog("consolidate", json!({}));
        }
        let dv = big_button(ui, Icon::Validation, "Data\nValidation", "Data Validation", true);
        for sequence in keytip_table::group_extension(app.keytips.prefix().unwrap_or_default(), &["data.validation", "data.circleInvalid"]) {
            keytip(app, ui, sequence, dv.rect.center_bottom());
        }
        egui::Popup::menu(&dv).show(|ui| {
            menu_items(
                app,
                ui,
                &[
                    ("Data Validation…", "dialog:dataValidation", json!({})),
                    ("Circle Invalid Data", "data.circleInvalid", json!({})),
                    ("Clear Validation", "data.validation", json!({"clear": true})),
                ],
            );
        });
    });
    sep(ui);
    group(ui, app, "Forecast", |ui, app| {
        let wi = big_button(ui, Icon::Calc, "What-If\nAnalysis", "What-If Analysis", true);
        for sequence in
            keytip_table::group_extension(app.keytips.prefix().unwrap_or_default(), &["dialog:goalSeek", "data.scenarioManager", "dialog:dataTable"])
        {
            keytip(app, ui, sequence, wi.rect.center_bottom());
        }
        egui::Popup::menu(&wi).show(|ui| {
            menu_items(
                app,
                ui,
                &[
                    ("Goal Seek…", "dialog:goalSeek", json!({})),
                    ("Scenario Manager…", "data.scenarioManager", json!({})),
                    ("Data Table…", "dialog:dataTable", json!({})),
                ],
            );
        });
        if big_button(ui, Icon::ChartLine, "Forecast\nSheet", "Forecast Sheet", false).clicked() {
            app.open_dialog("forecastSheet", json!({}));
        }
    });
    sep(ui);
    group(ui, app, "Outline", |ui, app| {
        stack(ui, |ui| {
            let __k = small_button(ui, Icon::Group, "Group", "Group", false);
            control_keytip(app, ui, &__k, "data.group");
            if __k.clicked() {
                act(app, "data.group", json!({}));
            }
            let __k = small_button(ui, Icon::Ungroup, "Ungroup", "Ungroup", false);
            control_keytip(app, ui, &__k, "data.ungroup");
            if __k.clicked() {
                act(app, "data.ungroup", json!({}));
            }
            let __k = small_button(ui, Icon::Subtotal, "Subtotal", "Subtotal", false);
            control_keytip(app, ui, &__k, "dialog:subtotal");
            if __k.clicked() {
                app.open_dialog("subtotal", json!({}));
            }
        });
        stack(ui, |ui| {
            if small_button(ui, Icon::Plus, "Show Detail", "Show Detail", false).clicked() {
                act(app, "data.showDetail", json!({}));
            }
            if small_button(ui, Icon::Minus, "Hide Detail", "Hide Detail", false).clicked() {
                act(app, "data.hideDetail", json!({}));
            }
            if small_button(ui, Icon::Settings, "Settings", "Outline Settings", false).clicked() {
                app.open_dialog("outlineSettings", json!({}));
            }
        });
    });
    sep(ui);
    group(ui, app, "Analysis", |ui, app| {
        if big_button(ui, Icon::ChartBar, "Data\nAnalysis", "Data Analysis", false).clicked() {
            app.open_dialog("analysisToolPak", json!({}));
        }
    });
    sep(ui);
    group(ui, app, "Solver", |ui, app| {
        if big_button(ui, Icon::Function, "Solver", "Solver", false).clicked() {
            app.open_dialog("solver", json!({}));
        }
    });
}
