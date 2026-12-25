//! Home › Conditional Formatting: the small windows of Highlight Cells Rules and Top/Bottom Rules,
//! and New Rule. Moved out of `dialogs.rs`; Duplicate Values, Top/Bottom and Above/Below Average
//! have one too, as in Excel (NexusOffice).

use gridcraft_engine::core::{CellRef, RangeRef};
use serde_json::{Map, Value as Json, json};

use super::Field::{Choice, Number, Text};
use super::{Dialog, RefPick};
use crate::SheetApp;

/// `params`: the rule's `type`, with `operator`, `bottom`, `percent` or `below`, and the `title`.
pub(super) fn open(app: &SheetApp, params: &Json) -> Dialog {
    let p = |k: &str| params.get(k).cloned().unwrap_or(Json::Null);
    let ty = p("type").as_str().unwrap_or("cellIs").to_string();
    let title = p("title").as_str().unwrap_or("Conditional Formatting").trim_end_matches('…').to_string();
    let mut fields = vec![];
    match ty.as_str() {
        "cellIs" => {
            fields.push(Text { key: "value", label: "Format cells that are (value):" });
            if p("operator").as_str() == Some("between") {
                fields.push(Text { key: "value2", label: "and:" });
            }
        }
        "containsText" => fields.push(Text { key: "text", label: "Format cells that contain the text:" }),
        "timePeriod" => fields.push(Choice {
            key: "period",
            label: "Format cells that contain a date occurring:",
            options: vec![
                ("yesterday", "Yesterday"),
                ("today", "Today"),
                ("tomorrow", "Tomorrow"),
                ("last7Days", "In the last 7 days"),
                ("lastWeek", "Last week"),
                ("thisWeek", "This week"),
                ("nextWeek", "Next week"),
                ("lastMonth", "Last month"),
                ("thisMonth", "This month"),
                ("nextMonth", "Next month"),
            ],
        }),
        // NexusOffice: these ran at once, with the first format and always ten.
        "duplicate" => fields.push(Choice {
            key: "type",
            label: "Format cells that contain:",
            options: vec![("duplicate", "Duplicate values"), ("unique", "Unique values")],
        }),
        "top10" => fields.push(Number { key: "rank", label: if p("percent") == json!(true) { "Percent:" } else { "Number of items:" } }),
        "aboveAverage" => {}
        _ => fields.push(Text { key: "formula", label: "Format values where this formula is true:" }),
    }
    fields.push(Choice {
        key: "preset",
        label: "with",
        options: vec![
            ("lightRedFillDarkRedText", "Light Red Fill with Dark Red Text"),
            ("yellowFillDarkYellowText", "Yellow Fill with Dark Yellow Text"),
            ("greenFillDarkGreenText", "Green Fill with Dark Green Text"),
            ("lightRedFill", "Light Red Fill"),
            ("redText", "Red Text"),
            ("redBorder", "Red Border"),
        ],
    });
    let mut d = Dialog::form("cfQuick", &title, "home.conditionalFormat", fields, json!({"preset": "lightRedFillDarkRedText", "period": "today"}));
    if ty == "expression" {
        let (sheet, applies_to) = app
            .session
            .active()
            .map(|doc| {
                (
                    doc.wb.active().map(|sh| sh.name.clone()).unwrap_or_default(),
                    doc.selection.ranges.iter().map(RangeRef::a1).collect::<Vec<_>>().join(","),
                )
            })
            .unwrap_or_default();
        d.pick = Some(RefPick { key: "formula", sheet, caret: 0, point: None, anchor: CellRef::new(0, 0), refocus: false, applies_to });
    }
    d.values.insert("type".into(), json!(ty));
    d.values.insert("operator".into(), p("operator"));
    if matches!(ty.as_str(), "top10" | "aboveAverage") {
        for key in ["bottom", "percent", "below"] {
            d.values.insert(key.into(), json!(p(key) == json!(true)));
        }
        d.values.insert("rank".into(), json!(10));
    }
    d
}

/// The parameters of `home.conditionalFormat` for the window's answers.
pub(super) fn params(d: &Dialog) -> Json {
    let mut rule: Map<String, Json> = d.values.clone();
    // The number field holds a decimal; a rank is a whole number, from 1 to Excel's limits.
    if let Some(rank) = rule.get("rank").and_then(Json::as_f64) {
        let most = if rule.get("percent") == Some(&json!(true)) { 100.0 } else { 1000.0 };
        rule.insert("rank".into(), json!(rank.round().clamp(1.0, most) as u64));
    }
    let mut v = json!({"rule": Json::Object(rule)});
    if let Some(pick) = d.pick.as_ref().filter(|pick| !pick.applies_to.is_empty() && !pick.sheet.is_empty()) {
        v["sheet"] = json!(pick.sheet.as_str());
        v["range"] = json!(pick.applies_to);
    }
    v
}

#[cfg(test)]
mod tests {
    use gridcraft_engine::model::CfRule;

    use super::*;
    use crate::dialogs::build_params;

    fn app() -> SheetApp {
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        SheetApp::new(session, Default::default())
    }

    /// The rule a Conditional Formatting window makes once `edit` has filled it in.
    fn rule(params: Json, edit: impl FnOnce(&mut Dialog)) -> CfRule {
        let mut app = app();
        let mut d = Dialog::open(&mut app, "cfQuick", params).unwrap();
        edit(&mut d);
        app.run(d.command.unwrap(), build_params(&d)).unwrap();
        app.session.active().and_then(|d| d.wb.active()).unwrap().cond_formats[0].rule.clone()
    }

    #[test]
    fn top_and_duplicate_rules_take_what_their_windows_say() {
        let bottom = rule(json!({"type": "top10", "bottom": true, "title": "Bottom 10 Items"}), |d| {
            d.values.insert("rank".into(), json!(3.0));
        });
        assert!(matches!(bottom, CfRule::Top10 { bottom: true, percent: false, rank: 3, .. }), "{bottom:?}");
        let below = rule(json!({"type": "aboveAverage", "below": true, "title": "Below Average"}), |_| ());
        assert!(matches!(below, CfRule::AboveAverage { below: true, .. }), "{below:?}");
        let unique = rule(json!({"type": "duplicate", "title": "Duplicate Values"}), |d| {
            d.values.insert("type".into(), json!("unique"));
        });
        assert!(matches!(unique, CfRule::Unique { .. }), "{unique:?}");
    }
}
