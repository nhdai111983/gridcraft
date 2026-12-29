use super::controls::{act, anchor_keytip, control_keytip, group, invoke, popup_command, sep, stack};
use super::{
    Icon, Sense, SheetApp, Stroke, StrokeKind, Tokens, Ui, big_button, big_split_button, icons, json, small_button, small_toggle_button, vec2,
};
use crate::nexus_i18n::t as tx;

/// Draws the Insert tab: PivotTable, Table, Pictures, Shapes, Icons, charts, slicer, sparklines, form controls (button, slider, spin button), checkbox, links, comments, text box, header/footer and symbols.
pub(super) fn insert(app: &mut SheetApp, ui: &mut Ui) {
    group(ui, app, "Tables", |ui, app| {
        let __k = big_button(ui, Icon::PivotTable, "PivotTable", "PivotTable", false);
        control_keytip(app, ui, &__k, "insert.pivotTable");
        if __k.clicked() {
            act(app, "insert.pivotTable", json!({}));
        }
        let __k = big_button(ui, Icon::Table, "Table", "Table", false);
        control_keytip(app, ui, &__k, "insert.table");
        if __k.clicked() {
            act(app, "insert.table", json!({}));
        }
    });
    sep(ui);
    group(ui, app, "Illustrations", |ui, app| {
        let pic = big_button(ui, Icon::Picture, "Pictures", "Insert a picture", true);
        anchor_keytip(app, ui, &pic, &["insert.picture"]);
        // NexusOffice: the Screenshot key tip (N, S, C) opens this menu, which holds Screen Clipping.
        let forced = invoke(app, "insert.screenshot");
        let (pic_label, pic_enabled) = (crate::nexus_i18n::t(ui, "Pictures"), ui.is_enabled());
        pic.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, pic_enabled, pic_label));
        egui::Popup::menu(&pic).open_memory(popup_command(forced, pic.clicked())).show(|ui| {
            for (label, placement) in [("Place in Cell", "cell"), ("Place over Cells", "overCells")] {
                if ui.button(crate::nexus_i18n::t(ui, label)).clicked() {
                    crate::nexus_place_picture::open(app, "insertPicture", json!({"placement": placement}));
                    ui.close();
                }
            }
            // NexusOffice: Screenshot, as a screen clipping, in this menu: the Insert tab has no
            // room for another button at 1400 px.
            ui.separator();
            if ui.button(crate::nexus_i18n::t(ui, "Screen Clipping")).clicked() {
                act(app, "insert.screenshot", json!({}));
                ui.close();
            }
        });
        let shapes = big_button(ui, Icon::Shapes, "Shapes", "Shapes", true);
        anchor_keytip(app, ui, &shapes, &["insert.shape"]);
        egui::Popup::menu(&shapes).show(|ui| {
            for (label, kind) in [
                ("Rectangle", "rectangle"),
                ("Rounded Rectangle", "roundedRectangle"),
                ("Oval", "ellipse"),
                ("Triangle", "triangle"),
                ("Line", "line"),
                ("Arrow", "arrow"),
                ("Text Box", "textBox"),
            ] {
                if ui.button(crate::nexus_i18n::t(ui, label)).clicked() {
                    crate::objects::insert_shape(app, kind);
                }
            }
            // NexusOffice: a list, process, cycle… drawn as shapes, in this menu: the Insert tab
            // has no room for another button at 1400 px.
            ui.separator();
            if ui.button(crate::nexus_i18n::t(ui, "Diagram…")).clicked() {
                app.open_dialog("diagram", json!({}));
                ui.close();
            }
        });
        let icn = big_button(ui, Icon::Theme, "Icons", "Insert an icon", true);
        anchor_keytip(app, ui, &icn, &["insert.icons"]);
        egui::Popup::menu(&icn).show(|ui| {
            ui.set_width(260.0);
            egui::Grid::new("icon_lib").show(ui, |ui| {
                for (i, (name, icon)) in icons::LIBRARY.iter().enumerate() {
                    let (r, resp) = ui.allocate_exact_size(vec2(36.0, 36.0), Sense::click());
                    if resp.hovered() {
                        ui.painter().rect_filled(r, 4.0, Tokens::get(ui.ctx()).hover);
                    }
                    icons::paint(ui.painter(), r.shrink(6.0), *icon, Tokens::get(ui.ctx()).text);
                    if resp.on_hover_text(tx(ui, name)).clicked() {
                        act(app, "insert.icons", json!({"name": name}));
                        ui.close();
                    }
                    if (i + 1) % 6 == 0 {
                        ui.end_row();
                    }
                }
            });
        });
    });
    sep(ui);
    group(ui, app, "Charts", |ui, app| {
        let __k = big_button(ui, Icon::Chart, "Recommended\nCharts", "Recommended Charts", false);
        control_keytip(app, ui, &__k, "insert.recommendedCharts");
        if __k.clicked() {
            // Menu-style: with no chart type, run_or_alert opens the Insert Chart dialog.
            act(app, "insert.recommendedCharts", json!({}));
        }
        stack(ui, |ui| {
            ui.horizontal(|ui| {
                for (icon, tip, cid, subs) in [
                    (
                        Icon::ChartBar,
                        "Column or Bar",
                        "insert.chart.column",
                        vec![
                            ("Clustered Column", "column", ""),
                            ("Stacked Column", "column", "stacked"),
                            ("100% Stacked Column", "column", "stacked100"),
                            ("Clustered Bar", "bar", ""),
                            ("Stacked Bar", "bar", "stacked"),
                            ("100% Stacked Bar", "bar", "stacked100"),
                        ],
                    ),
                    (
                        Icon::ChartLine,
                        "Line or Area",
                        "insert.chart.line",
                        vec![
                            ("Line", "line", ""),
                            ("Line with Markers", "line", "markers"),
                            ("Stacked Line", "line", "stacked"),
                            ("Area", "area", ""),
                            ("Stacked Area", "area", "stacked"),
                            ("100% Stacked Area", "area", "stacked100"),
                        ],
                    ),
                    (Icon::ChartPie, "Pie or Doughnut", "insert.chart.pie", vec![("Pie", "pie", ""), ("Doughnut", "doughnut", "")]),
                ] {
                    let r = small_button(ui, icon, "", tip, true);
                    control_keytip(app, ui, &r, cid);
                    let forced_c = invoke(app, cid);
                    egui::Popup::menu(&r).open_memory(popup_command(forced_c, r.clicked())).show(|ui| {
                        for (label, k, s) in &subs {
                            if ui.button(crate::nexus_i18n::t(ui, label)).clicked() {
                                act(app, "insert.chart", json!({"type": k, "subtype": s}));
                            }
                        }
                    });
                }
            });
            ui.horizontal(|ui| {
                for (icon, tip, cid, subs) in [
                    (
                        Icon::ChartScatter,
                        "Scatter or Bubble",
                        "insert.chart.scatter",
                        vec![("Scatter", "scatter", ""), ("Scatter with Lines", "scatter", "lines"), ("Bubble", "bubble", "")],
                    ),
                    (Icon::Chart, "Statistic", "insert.chart.statistic", vec![("Histogram", "histogram", ""), ("Box & Whisker", "boxWhisker", "")]),
                    (
                        Icon::Theme,
                        "Hierarchy & more",
                        "insert.chart.hierarchy",
                        vec![
                            ("Treemap", "treemap", ""),
                            ("Sunburst", "sunburst", ""),
                            ("Waterfall", "waterfall", ""),
                            ("Funnel", "funnel", ""),
                            ("Radar", "radar", ""),
                            ("Stock", "stock", ""),
                            ("Combo", "combo", ""),
                        ],
                    ),
                ] {
                    let r = small_button(ui, icon, "", tip, true);
                    control_keytip(app, ui, &r, cid);
                    let forced_c = invoke(app, cid);
                    egui::Popup::menu(&r).open_memory(popup_command(forced_c, r.clicked())).show(|ui| {
                        for (label, k, s) in &subs {
                            if ui.button(crate::nexus_i18n::t(ui, label)).clicked() {
                                act(app, "insert.chart", json!({"type": k, "subtype": s}));
                            }
                        }
                    });
                }
            });
        });
    });
    sep(ui);
    group(ui, app, "Filters", |ui, app| {
        if big_button(ui, Icon::Filter, "Slicer", "Insert a slicer to filter a table", false).clicked() {
            act(app, "insert.slicer", json!({}));
        }
        // NexusOffice: a slicer of months over a date column. Upstream's ribbon is as wide as
        // 1400 px allows, so it shows on the WPS strip, which folds groups that don't fit.
        if crate::nexus_wps::compact(ui)
            && big_button(ui, Icon::Calendar, "Timeline", "Insert a timeline to filter a table by months", false).clicked()
        {
            act(app, "insert.timeline", json!({}));
        }
    });
    sep(ui);
    group(ui, app, "Sparklines", |ui, app| {
        let sp = big_button(ui, Icon::Sparkline, "Sparklines", "Sparklines", true);
        anchor_keytip(app, ui, &sp, &["dialog:sparkline"]);
        egui::Popup::menu(&sp).show(|ui| {
            for (label, kind) in [("Line", "line"), ("Column", "column"), ("Win/Loss", "winLoss")] {
                if ui.button(crate::nexus_i18n::t(ui, label)).clicked() {
                    app.open_dialog("sparkline", json!({"type": kind}));
                }
            }
        });
    });
    sep(ui);
    group(ui, app, "Form Controls", |ui, app| {
        // Form controls: draw a button, slider or spin button on the sheet (a click places it at its
        // default size). Their key tips run the command at the active cell.
        use gridcraft_engine::model::ControlKind;
        let placing = app.grid.placing;
        stack(ui, |ui| {
            for (icon, kind, label, tip, id) in [
                (Icon::Button, ControlKind::Button, "Button", "Draw a button that runs a macro or a command", "insert.button"),
                (Icon::Slider, ControlKind::Slider, "Slider", "Draw a slider that sets a whole number in a linked cell", "insert.slider"),
                (Icon::Spin, ControlKind::Spin, "Spin Button", "Draw a spin button that steps a whole number in a linked cell", "insert.spinButton"),
            ] {
                let on = placing == Some(kind);
                let r = small_toggle_button(ui, icon, label, tip, on);
                control_keytip(app, ui, &r, id);
                if r.clicked() {
                    app.grid.placing = if placing == Some(kind) { None } else { Some(kind) };
                    app.selected_object = None;
                }
            }
        });
    });
    sep(ui);
    group(ui, app, "Controls", |ui, app| {
        // Cell Controls.
        if big_button(ui, Icon::Checkbox, "Checkbox", "Insert checkboxes in the selected cells", false).clicked() {
            act(app, "insert.checkbox", json!({}));
        }
    });
    sep(ui);
    group(ui, app, "Links", |ui, app| {
        let __k = big_button(ui, Icon::Link, "Link", "Insert Link", false);
        control_keytip(app, ui, &__k, "dialog:insertLink");
        if __k.clicked() {
            app.open_dialog("insertLink", json!({}));
        }
        let __k = big_button(ui, Icon::Comment, "Comment", "New Comment", false);
        control_keytip(app, ui, &__k, "dialog:comment");
        if __k.clicked() {
            app.open_dialog("comment", json!({"threaded": true}));
        }
    });
    sep(ui);
    group(ui, app, "Text", |ui, app| {
        let __k = big_button(ui, Icon::TextBox, "Text\nBox", "Text Box", false);
        control_keytip(app, ui, &__k, "insert.textBox");
        if __k.clicked() {
            act(app, "insert.textBox", json!({}));
        }
        // Two lines like its neighbours, so the Insert tab stays as wide as before; the translated label is split, the catalog key is one line.
        let label = app.ui.language.tr("Decorative Text").replacen(' ', "\n", 1);
        let wa = big_button(ui, Icon::WordArt, &label, "Decorative Text", true);
        anchor_keytip(app, ui, &wa, &["insert.wordArt"]);
        // Menu invocation shows the style gallery; the command itself never opens a dialog.
        egui::Popup::menu(&wa).show(|ui| crate::wordart::gallery(app, ui));
        let __k = big_button(ui, Icon::PageLayout, "Header &\nFooter", "Header & Footer", false);
        control_keytip(app, ui, &__k, "dialog:headerFooter");
        if __k.clicked() {
            // NexusOffice: Page Setup on its Header/Footer tab. In Page Layout view a click on the
            // page's margin still edits the header in place.
            app.open_dialog("headerFooter", json!({}));
        }
        // NexusOffice ships the WPS strip, which folds groups that don't fit into its "…" panel.
        // Upstream's ribbon is already as wide as 1400 px allows (Equation must stay in view), so
        // there the signature line is reached through the command (`insert.signatureLine`).
        if crate::nexus_wps::compact(ui) {
            let __k = big_button(ui, Icon::Pen, "Signature\nLine", "Signature Line", false);
            control_keytip(app, ui, &__k, "dialog:signatureLine");
            if __k.clicked() {
                app.open_dialog("signatureLine", json!({}));
            }
        }
        // Symbols: Equation, then Symbol.
    });
    sep(ui);
    group(ui, app, "Symbols", |ui, app| {
        let (eq, eq_menu) = big_split_button(ui, Icon::Equation, "Equation", "Insert an equation, or pick one from the gallery");
        control_keytip(app, ui, &eq, "dialog:equation");
        if eq.clicked() {
            app.open_dialog("equation", json!({}));
        }
        egui::Popup::menu(&eq_menu).show(|ui| {
            ui.set_width(300.0);
            if ui.add(egui::Button::new(app.ui.language.tr("Insert New Equation...")).frame(false).min_size(vec2(290.0, 24.0))).clicked() {
                app.open_dialog("equation", json!({}));
                ui.close();
            }
            ui.separator();
            if let Some(latex) = crate::equation::gallery(ui) {
                act(app, "insert.equation", json!({"latex": latex}));
                ui.close();
            }
        });
        let sym = big_button(ui, Icon::Symbol, "Symbol", "Symbol", true);
        control_keytip(app, ui, &sym, "insert.symbol");
        // Opened by its key tip too (Alt+I, S): the gallery picks the symbol, nothing is inserted before.
        let forced = invoke(app, "insert.symbol");
        egui::Popup::menu(&sym).open_memory(popup_command(forced, sym.clicked())).show(|ui| {
            ui.set_width(260.0);
            ui.horizontal_wrapped(|ui| {
                for ch in [
                    "€", "£", "¥", "©", "®", "™", "±", "≠", "≤", "≥", "÷", "×", "∞", "µ", "α", "β", "π", "Σ", "Ω", "°", "•", "…", "→", "←", "↑", "↓",
                    "✓", "★", "½", "¼",
                ] {
                    // No bundled face has ✓: the button paints a code-drawn check instead of a tofu box.
                    if crate::widgets::glyph_button(ui, ch.chars().next().unwrap_or('?'), &format!("Insert {ch}")).clicked() {
                        act(app, "insert.symbol", json!({"char": ch}));
                    }
                }
            });
        });
    });
}

pub(super) fn draw(app: &mut SheetApp, ui: &mut Ui) {
    let tool = app.session.draw_tool.clone();
    group(ui, app, "Tools", |ui, app| {
        let __k = big_button(ui, Icon::Shapes, "Select\nObjects", "Select and move ink and shapes", false);
        control_keytip(app, ui, &__k, "draw.lasso");
        if __k.clicked() {
            act(app, "draw.lasso", json!({}));
        }
    });
    sep(ui);
    group(ui, app, "Pens", |ui, app| {
        // NexusOffice: black first, as the suite's other applications offer their pens.
        for (label, color) in [("Pen\nBlack", "#000000"), ("Pen\nRed", "#D13B2F"), ("Pen\nBlue", "#1F5FC9"), ("Highlighter", "#F2E33A")] {
            let on = tool == "pen" && app.session.draw_color.eq_ignore_ascii_case(color);
            let ink = crate::theme::parse_hex(color).unwrap_or_default();
            let icon = if label == "Highlighter" { Icon::Marker(ink) } else { Icon::InkPen(ink) };
            let r = big_button(ui, icon, label, "Draw with ink", false);
            if on {
                ui.painter().rect_stroke(r.rect, 5.0, Stroke::new(2.0, Tokens::get(ui.ctx()).accent), StrokeKind::Inside);
            }
            if r.clicked() {
                let width = if label == "Highlighter" { 12.0 } else { 2.0 };
                act(app, "draw.pen", json!({"on": !on, "color": color, "width": width}));
            }
        }
        let er = big_button(ui, Icon::Eraser, "Eraser", "Erase ink strokes", false);
        if tool == "eraser" {
            ui.painter().rect_stroke(er.rect, 5.0, Stroke::new(2.0, Tokens::get(ui.ctx()).accent), StrokeKind::Inside);
        }
        if er.clicked() {
            act(app, "draw.eraser", json!({}));
        }
    });
    sep(ui);
    group(ui, app, "Convert", |ui, app| {
        let __k = big_button(ui, Icon::Shapes, "Ink to\nShape", "Convert the last ink stroke to a shape", false);
        control_keytip(app, ui, &__k, "draw.inkToShape");
        if __k.clicked() {
            act(app, "draw.inkToShape", json!({}));
        }
    });
}
