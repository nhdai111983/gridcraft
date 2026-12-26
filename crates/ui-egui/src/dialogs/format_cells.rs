use super::show::ok_cancel;
use super::{Dialog, Json, SheetApp, json, theme};
use crate::nexus_form as form;

/// Height of the list of number format codes: some nine rows, the last one cut to show there is more.
const CODES_H: f32 = 240.0;

/// Draws the six-tab Format Cells editor (number, alignment, font, border, fill, protection); the Number tab shows a sample preview, and the style draft updates.
pub(super) fn format_cells(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool) {
    // `d.tab` stays the English name (it is what `open_dialog` and tests pass); only the drawn
    // labels are translated. The Fill tab is keyed by context: the Alignment tab's "Fill" is a
    // different word in some languages.
    let lang = app.ui.language;
    ui.horizontal(|ui| {
        for (tab, key) in [
            ("Number", "Number"),
            ("Alignment", "Alignment"),
            ("Font", "Font"),
            ("Border", "Border"),
            ("Fill", "Format Cells|Fill"),
            ("Protection", "Protection"),
        ] {
            if ui.selectable_label(d.tab == tab, lang.tr(key)).clicked() {
                d.tab = tab.to_string();
            }
        }
    });
    ui.separator();
    let mut st: gridcraft_engine::model::Style = d.values.get("style").and_then(|v| serde_json::from_value(v.clone()).ok()).unwrap_or_default();
    let sample = app.session.active().and_then(|doc| doc.wb.active().map(|s| s.value(doc.selection.active))).unwrap_or_default();
    match d.tab.as_str() {
        "Number" => {
            // NexusOffice: codes are shown and typed in the regional format (`#.##0,00`,
            // `dd/mm/yyyy`) and stored en-US, as Excel's dialog shows the system's
            // (`nexus_region::CodeEdit`, kept across frames in the dialog's values).
            let region = app.ui.regional_format();
            let mut code = crate::nexus_region::CodeEdit::new(st.num_fmt.as_str(), region);
            if let (Some(shown), Some(stored)) = (d.values.get("codeShown").and_then(Json::as_str), d.values.get("codeStored").and_then(Json::as_str))
                && stored == code.stored
            {
                code.shown = shown.to_string();
            }
            ui.columns(2, |cols| {
                cols[0].label(egui::RichText::new(lang.tr("Category:")).strong());
                // As tall as the preview, the code field, its label and the list beside it.
                let height =
                    CODES_H + 24.0 + form::ROW_H + cols[0].text_style_height(&egui::TextStyle::Body) + 3.0 * cols[0].spacing().item_spacing.y;
                form::list(&mut cols[0], "categories", height, |ui| {
                    for name in crate::nexus_region::CATEGORIES {
                        let c = crate::nexus_region::category_code(region, name);
                        if form::choice(ui, code.stored == c, lang.tr(name)).clicked() {
                            code.pick(c, region);
                        }
                    }
                });
                cols[1].label(egui::RichText::new(lang.tr("Sample")).strong());
                let preview =
                    app.session.active().map(|doc| gridcraft_engine::display::format(&sample, &code.stored, &doc.wb).text).unwrap_or_default();
                // As tall with nothing to show, so the list under it stays in place.
                cols[1].allocate_ui_with_layout(
                    egui::vec2(cols[1].available_width(), 24.0),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.set_min_height(24.0);
                        ui.add(egui::Label::new(egui::RichText::new(preview).font(theme::ui_font(15.0))).truncate());
                    },
                );
                let label = cols[1].label(lang.tr("Type (custom format code):"));
                let typed = cols[1].add(form::line(&mut code.shown)).labelled_by(label.id);
                if typed.changed() {
                    code.edited(region);
                }
                form::list(&mut cols[1], "codes", CODES_H, |ui| {
                    for c in [
                        "0",
                        "0.00",
                        "#,##0",
                        "#,##0.00",
                        "#,##0;[Red]-#,##0",
                        "0%",
                        "0.00%",
                        "0.00E+00",
                        "# ?/?",
                        "m/d/yyyy",
                        "d-mmm-yy",
                        "mmmm d, yyyy",
                        "h:mm AM/PM",
                        "h:mm:ss",
                        "[h]:mm:ss",
                        "@",
                    ] {
                        if form::choice(ui, code.stored == c, &crate::nexus_region::show(c, region)).clicked() {
                            code.pick(c, region);
                        }
                    }
                });
            });
            st.num_fmt = gridcraft_engine::model::NumFmt::new(&code.stored);
            d.values.insert("codeStored".into(), json!(st.num_fmt.as_str()));
            d.values.insert("codeShown".into(), json!(code.shown));
        }
        "Alignment" => {
            use gridcraft_engine::model::{HAlign, ReadingOrder, VAlign};
            ui.label(egui::RichText::new(lang.tr("Horizontal")).strong());
            ui.horizontal_wrapped(|ui| {
                for (h, n) in [
                    (HAlign::General, "General"),
                    (HAlign::Left, "Left"),
                    (HAlign::Center, "Center"),
                    (HAlign::Right, "Right"),
                    (HAlign::Fill, "Fill"),
                    (HAlign::Justify, "Justify"),
                    (HAlign::CenterAcross, "Center Across Selection"),
                    (HAlign::Distributed, "Distributed"),
                ] {
                    ui.radio_value(&mut st.align.h, h, lang.tr(n));
                }
            });
            ui.label(egui::RichText::new(lang.tr("Vertical")).strong());
            ui.horizontal_wrapped(|ui| {
                for (v, n) in [
                    (VAlign::Top, "Top"),
                    (VAlign::Center, "Center"),
                    (VAlign::Bottom, "Bottom"),
                    (VAlign::Justify, "Justify"),
                    (VAlign::Distributed, "Distributed"),
                ] {
                    ui.radio_value(&mut st.align.v, v, lang.tr(n));
                }
            });
            ui.label(egui::RichText::new(lang.tr("Reading direction")).strong());
            ui.horizontal_wrapped(|ui| {
                for (order, name) in
                    [(ReadingOrder::Context, "Context"), (ReadingOrder::LeftToRight, "Left to right"), (ReadingOrder::RightToLeft, "Right to left")]
                {
                    let selected = st.align.reading_order.unwrap_or_default() == order;
                    if ui.radio(selected, lang.tr(name)).clicked() {
                        st.align.reading_order = Some(order);
                    }
                }
            });
            // NexusOffice: whole steps ("0", not "0.00"); an indent past the slider stays until moved.
            let mut indent = st.align.indent;
            if form::slider(ui, egui::Slider::new(&mut indent, 0..=15).text(lang.tr("Indent"))).changed() {
                st.align.indent = indent;
            }
            let mut rot = if st.align.rotation == 255 { 0.0 } else { st.align.rotation as f32 };
            // NexusOffice: only a move sets it. Stacked text (255) has no place on the slider, and
            // OK on any page of this window turned it level.
            if form::slider(ui, egui::Slider::new(&mut rot, -90.0..=90.0).text(lang.tr("Orientation (degrees)"))).changed() {
                st.align.rotation = rot as i16;
            }
            ui.checkbox(&mut st.align.wrap, lang.tr("Wrap text"));
            ui.checkbox(&mut st.align.shrink, lang.tr("Shrink to fit"));
        }
        "Font" => {
            craft_ui::ComboBox::from_label(lang.tr("Font")).icon(crate::nexus_combo::chevron).selected_text(st.font.name.clone()).show_ui(ui, |ui| {
                for f in crate::fonts::families() {
                    ui.selectable_value(&mut st.font.name, f.clone(), f.clone());
                }
            });
            form::slider(ui, egui::Slider::new(&mut st.font.size, 6.0..=72.0).text(lang.tr("Font Size")));
            ui.horizontal(|ui| {
                ui.checkbox(&mut st.font.bold, lang.tr("Bold"));
                ui.checkbox(&mut st.font.italic, lang.tr("Italic"));
                ui.checkbox(&mut st.font.strike, lang.tr("Strikethrough"));
            });
            use gridcraft_engine::model::{Underline, VertAlign};
            ui.horizontal(|ui| {
                for (u, n) in [
                    (Underline::None, "None"),
                    (Underline::Single, "Single"),
                    (Underline::Double, "Double"),
                    (Underline::SingleAccounting, "Single Accounting"),
                    (Underline::DoubleAccounting, "Double Accounting"),
                ] {
                    ui.radio_value(&mut st.font.underline, u, lang.tr(n));
                }
            });
            ui.horizontal(|ui| {
                ui.radio_value(&mut st.font.vert, VertAlign::Baseline, lang.tr("Normal"));
                ui.radio_value(&mut st.font.vert, VertAlign::Superscript, lang.tr("Superscript"));
                ui.radio_value(&mut st.font.vert, VertAlign::Subscript, lang.tr("Subscript"));
            });
            ui.label(lang.tr("Color:"));
            let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
            if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("Automatic")) {
                st.font.color =
                    if c == "none" { gridcraft_engine::model::Color::Auto } else { gridcraft_engine::model::Color::from_hex(&c).unwrap_or_default() };
            }
        }
        "Border" => {
            use gridcraft_engine::model::{BorderLine, BorderStyle};
            let line = BorderLine { style: BorderStyle::Thin, color: gridcraft_engine::model::Color::Auto };
            ui.horizontal(|ui| {
                if ui.button(lang.tr("None")).clicked() {
                    st.borders = Default::default();
                }
                if ui.button(lang.tr("Outline")).clicked() {
                    st.borders.top = line;
                    st.borders.bottom = line;
                    st.borders.left = line;
                    st.borders.right = line;
                }
            });
            // NexusOffice: a grid, so the line styles of every side stand under one another.
            egui::Grid::new("format_cells_borders").num_columns(8).show(ui, |ui| {
                for (n, slot) in [
                    ("Top", &mut st.borders.top),
                    ("Bottom", &mut st.borders.bottom),
                    ("Left", &mut st.borders.left),
                    ("Right", &mut st.borders.right),
                    ("Diagonal ↘", &mut st.borders.diag_down),
                    ("Diagonal ↗", &mut st.borders.diag_up),
                ] {
                    let n = lang.tr(n);
                    ui.label(format!("{n}:"));
                    for (s, label) in [
                        (BorderStyle::None, "none"),
                        (BorderStyle::Thin, "thin"),
                        (BorderStyle::Medium, "medium"),
                        (BorderStyle::Thick, "thick"),
                        (BorderStyle::Dashed, "dashed"),
                        (BorderStyle::Dotted, "dotted"),
                        (BorderStyle::Double, "double"),
                    ] {
                        let label = lang.tr(label);
                        let response = ui.selectable_label(slot.style == s, label);
                        let selected = slot.style == s;
                        response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), selected, format!("{n} {label}")));
                        if response.clicked() {
                            slot.style = s;
                        }
                    }
                    ui.end_row();
                }
            });
            let theme = app.session.active().map(|doc| &doc.wb.theme).cloned().unwrap_or_default();
            crate::border_preview::sample(ui, &st.borders, &theme);
        }
        "Fill" => {
            let colors = app.session.active().map(|doc| doc.wb.theme.colors).unwrap_or_default();
            ui.label(lang.tr("Background Color:"));
            if let Some(c) = crate::widgets::color_palette(ui, &colors, lang.tr("No Color")) {
                st.fill = if c == "none" {
                    Default::default()
                } else {
                    gridcraft_engine::model::Fill::solid(gridcraft_engine::model::Color::from_hex(&c).unwrap_or_default())
                };
            }
        }
        "Protection" => {
            ui.checkbox(&mut st.protection.locked, lang.tr("Locked"));
            ui.checkbox(&mut st.protection.hidden, lang.tr("Hidden"));
            ui.label(
                egui::RichText::new(
                    lang.tr("Locking cells or hiding formulas has no effect until you protect the worksheet (Review › Protect Sheet)."),
                )
                .small(),
            );
        }
        _ => {}
    }
    if let Ok(v) = serde_json::to_value(&st) {
        d.values.insert("style".into(), v);
    }
    let mut open = true;
    ok_cancel(ui, confirm, &mut open);
    if *confirm && let Some(style) = d.values.get("style").cloned() {
        app.run_or_alert("home.formatCells", json!({"style": style, "widenColumns": true}));
    }
    if !open {
        app.dialog = None;
        *confirm = true; // closes
    }
}
