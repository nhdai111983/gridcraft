use egui::{Align, Layout};
use gridcraft_engine::model::CfRule;

use super::{Json, SheetApp, json};
use crate::icons::Icon;
use crate::nexus_i18n::{t, tf};

/// The list scrolls inside the dialog: a sheet read from a file can carry thousands of rules, and
/// a list laid out in full made the window as tall as all of them (issue #3321).
const LIST_HEIGHT: f32 = 360.0;

/// What a rule is, in the words of the Conditional Formatting menu.
fn kind_of(rule: &CfRule) -> &'static str {
    match rule {
        CfRule::CellIs { .. } => "Cell Value",
        CfRule::Expression { .. } => "Formula",
        CfRule::ContainsText { .. } => "Text that Contains",
        CfRule::NotContainsText { .. } => "Text that Does Not Contain",
        CfRule::BeginsWith { .. } => "Text that Begins With",
        CfRule::EndsWith { .. } => "Text that Ends With",
        CfRule::Blanks { .. } => "Blank Cells",
        CfRule::NoBlanks { .. } => "Non-Blank Cells",
        CfRule::Errors { .. } => "Cells with Errors",
        CfRule::NoErrors { .. } => "Cells without Errors",
        CfRule::Duplicate { .. } => "Duplicate Values",
        CfRule::Unique { .. } => "Unique Values",
        CfRule::Top10 { .. } => "Top or Bottom Values",
        CfRule::AboveAverage { below: false, .. } => "Above Average",
        CfRule::AboveAverage { below: true, .. } => "Below Average",
        CfRule::TimePeriod { .. } => "A Date Occurring",
        CfRule::ColorScale { .. } => "Color Scales",
        CfRule::DataBar { .. } => "Data Bars",
        CfRule::IconSet { .. } => "Icon Sets",
    }
}

pub(super) fn manage_rules(app: &mut SheetApp, ui: &mut egui::Ui) {
    // Read the rules in place: running `home.manageRules` for them each frame copied and
    // serialised every rule and journaled a step 60 times a second.
    let count = app.session.active().and_then(|d| d.wb.active()).map_or(0, |sh| sh.cond_formats.len());
    if count == 0 {
        ui.label(t(ui, "There are no conditional formatting rules on this sheet."));
        return;
    }
    let mut action: Option<Json> = None;
    let row_height = ui.spacing().interact_size.y;
    egui::ScrollArea::vertical().max_height(LIST_HEIGHT).auto_shrink([false, true]).show_rows(ui, row_height, count, |ui, rows| {
        let Some(sh) = app.session.active().and_then(|d| d.wb.active()) else { return };
        for i in rows {
            let Some(cf) = sh.cond_formats.get(i) else { break };
            let kind = t(ui, kind_of(&cf.rule));
            let ranges = cf.ranges.iter().map(|r| r.a1()).collect::<Vec<_>>().join(",");
            let text = tf(ui, "{}. {}  applies to {}", &[&(i + 1).to_string(), kind, &ranges]);
            // The buttons stand in columns at the right edge; the rule takes the rest of its row.
            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), row_height), Layout::right_to_left(Align::Center), |ui| {
                if ui.button(t(ui, "Delete")).clicked() {
                    action = Some(json!({"delete": i}));
                }
                for (icon, tip, key) in [(Icon::Chevron, "Move Down", "moveDown"), (Icon::ChevronUp, "Move Up", "moveUp")] {
                    if crate::widgets::row_icon_button(ui, icon, tip).clicked() {
                        action = Some(json!({key: i}));
                    }
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| ui.add(egui::Label::new(text).truncate()));
            });
        }
    });
    if let Some(params) = action {
        app.run_or_alert("home.manageRules", params);
    }
}
