//! NexusOffice: Page Setup, everything about the printed page in one window: Page (orientation,
//! paper, scaling), Margins, Header/Footer, and Sheet (print area, repeated rows and columns,
//! gridlines, headings, page order).
//!
//! The window sends only what the person saw or changed ([`params`]), as one
//! `pageLayout.pageSetup`: one undo step. A page setting nobody touched stays as the file has it.

use gridcraft_engine::cmd::print::{self, HfContext, PrintJob, PrintOptions};
use gridcraft_engine::core::{CellRef, Locale, RangeRef};
use gridcraft_engine::model::{Orientation, PrintSettings};
use serde_json::{Value as Json, json};

use super::show::{form_fields, ok_cancel};
use super::{Dialog, Field, SheetApp};
use crate::nexus_form as form;
use crate::nexus_i18n::t;
use crate::nexus_print_picture::Shown;
use crate::theme::Tokens;

mod codes;

/// The height under the tabs: what Header/Footer, the tallest one, takes.
const TAB_H: f32 = 392.0;
/// The window's title, tabs, buttons and edges, and a little room around it.
const AROUND_TAB: f32 = 190.0;
const CM_PER_INCH: f64 = 2.54;
/// The six margins, in the order the sheet keeps them.
const MARGINS: [&str; 6] = ["left", "right", "top", "bottom", "header", "footer"];
const TABS: [(&str, &str); 4] = [("Page", "Page Setup|Page"), ("Margins", "Margins"), ("HeaderFooter", "Header/Footer"), ("Sheet", "Sheet")];
/// The text of the header and the footer. `header` and `footer` alone are their margins.
const TEXTS: [&str; 2] = ["headerText", "footerText"];

/// The papers offered in `region`, the usual ones there first. The B sizes are the JIS ones; the
/// ISO ones are named so.
pub(crate) fn papers(region: Locale) -> Vec<&'static str> {
    let mut papers = vec![
        "Letter",
        "Legal",
        "Tabloid",
        "Executive",
        "A3",
        "A4",
        "A5",
        "A6",
        "B4",
        "B5",
        "B6",
        "Japanese Postcard",
        "Japanese Double Postcard",
        "Japanese Envelope #3",
        "Japanese Envelope #4",
        "Japanese Envelope Kaku #2",
        "Japanese Envelope Kaku #3",
        "B4 (ISO)",
        "B5 (ISO)",
        "B6 (ISO)",
    ];
    if region == Locale::ViVn {
        papers.retain(|p| !matches!(*p, "A4" | "A5" | "A3"));
        papers.splice(0..0, ["A4", "A5", "A3"]);
    }
    papers
}

fn settings(app: &SheetApp) -> PrintSettings {
    app.session.active().and_then(|d| d.wb.active()).map(|s| s.print.clone()).unwrap_or_default()
}

/// Opens on `tab`, the margins when none is asked for (Custom Margins…, File › Print).
pub(super) fn open(app: &SheetApp, tab: &str) -> Dialog {
    let tab = TABS.iter().map(|(id, _)| *id).find(|id| *id == tab).unwrap_or("Margins");
    let mut d = Dialog::form("pageSetup", "Page Setup", "pageLayout.pageSetup", Vec::new(), json!({}));
    d.tab = tab.to_owned();
    // The header's left box is the first; writing starts in the middle one.
    d.list_index = 1;
    show_tab(app, &mut d);
    d
}

/// The fields of the shown tab, starting from the sheet's settings unless changed already.
fn show_tab(app: &SheetApp, d: &mut Dialog) {
    let print = settings(app);
    let mut seed = |key: &str, value: Json| {
        d.values.entry(key).or_insert(value);
    };
    d.fields = match d.tab.as_str() {
        "Margins" => {
            // Centimetres in a Vietnamese region; the sheet keeps inches.
            let cm = app.ui.regional_format() == Locale::ViVn;
            let scale = if cm { CM_PER_INCH } else { 1.0 };
            for (key, inches) in MARGINS.iter().zip(print.margins) {
                // Without the noise of the stored single precision: 0.1, not 0.10000000149.
                seed(key, json!((f64::from(inches) * scale * 1e4).round() / 1e4));
            }
            if cm {
                seed("unitCm", json!(true));
            }
            let labels = if cm {
                ["Left margin (cm):", "Right margin (cm):", "Top margin (cm):", "Bottom margin (cm):", "Header (cm):", "Footer (cm):"]
            } else {
                ["Left margin (in):", "Right margin (in):", "Top margin (in):", "Bottom margin (in):", "Header (in):", "Footer (in):"]
            };
            MARGINS.into_iter().zip(labels).map(|(key, label)| Field::Number { key, label }).collect()
        }
        "Sheet" => {
            seed("printArea", json!(print.print_area.map(|r: RangeRef| r.a1()).unwrap_or_default()));
            seed("titleRows", json!(print.title_rows.map(|(a, b)| format!("${}:${}", a + 1, b + 1)).unwrap_or_default()));
            seed("titleCols", json!(print.title_cols.map(|(a, b)| format!("${}:${}", column(a), column(b))).unwrap_or_default()));
            vec![
                Field::Ref { key: "printArea", label: "Print area:" },
                Field::Ref { key: "titleRows", label: "Rows to repeat at the top:" },
                Field::Ref { key: "titleCols", label: "Columns to repeat at the left:" },
                Field::Choice {
                    key: "pageOrder",
                    label: "Page order",
                    options: vec![("downThenOver", "Down, then over"), ("overThenDown", "Over, then down")],
                },
            ]
        }
        _ => Vec::new(),
    };
    if matches!(d.tab.as_str(), "Margins" | "Sheet") {
        d.values.entry("pageOrder").or_insert(json!(print.page_order.id()));
    }
}

fn column(col: u32) -> String {
    CellRef::new(0, col).a1().trim_end_matches('1').to_string()
}

/// Header & Footer opened by its own name: the same window on that tab. Its values are the two
/// texts, as `pageLayout.headerFooter` takes them.
pub(super) fn open_header_footer(app: &SheetApp) -> Dialog {
    let print = settings(app);
    let mut d = open(app, "HeaderFooter");
    d.values.insert("header".into(), json!(print.header));
    d.values.insert("footer".into(), json!(print.footer));
    d
}

/// Texts set as `header` and `footer` ([`open_header_footer`], a script) move to their own keys,
/// which leaves those two to the margins.
fn separate_texts(values: &mut serde_json::Map<String, Json>) {
    for (key, text) in MARGINS[4..].iter().zip(TEXTS) {
        if values.get(*key).is_some_and(Json::is_string)
            && let Some(value) = values.remove(*key)
        {
            values.entry(text).or_insert(value);
        }
    }
}

/// What `pageLayout.pageSetup` takes. The margins are in inches by now.
pub(super) fn params(params: &mut Json) {
    let Some(values) = params.as_object_mut() else { return };
    separate_texts(values);
    let margins: serde_json::Map<String, Json> = MARGINS.iter().filter_map(|key| Some(((*key).to_owned(), values.remove(*key)?))).collect();
    if TEXTS.iter().any(|text| values.contains_key(*text)) {
        for (key, text) in MARGINS[4..].iter().zip(TEXTS) {
            if let Some(value) = values.remove(text) {
                values.insert((*key).to_owned(), value);
            }
        }
        values.insert("margins".into(), Json::Object(margins));
    } else {
        values.extend(margins);
    }
    // Either a percentage or a number of pages.
    match values.remove("fit").and_then(|fit| fit.as_bool()) {
        Some(true) => {
            values.remove("scale");
        }
        Some(false) => {
            values.remove("fitWidth");
            values.remove("fitHeight");
        }
        None => {}
    }
}

/// The window: its tabs, the shown one's fields, OK and Cancel.
pub(super) fn show(app: &mut SheetApp, ui: &mut egui::Ui, d: &mut Dialog, confirm: &mut bool, open: &mut bool) {
    ui.horizontal(|ui| {
        for (tab, label) in TABS {
            if ui.selectable_label(d.tab == tab, t(ui, label)).clicked() {
                d.tab = tab.to_owned();
            }
        }
    });
    ui.separator();
    if d.tab == "Margins" {
        separate_texts(&mut d.values);
    }
    show_tab(app, d);
    // One height for the four tabs: the window doesn't jump, nor the tabs move from under the
    // pointer. What a short window has no room for is scrolled to.
    let room = ui.ctx().content_rect().height() - AROUND_TAB;
    let height = TAB_H.min(room.max(form::ROW_H));
    let beside = shows_page(app, ui.ctx());
    ui.horizontal_top(|ui| {
        let width = ui.available_width() - if beside { PAGE_W + PAGE_GAP } else { 0.0 };
        egui::ScrollArea::vertical()
            .id_salt(d.tab.clone())
            .max_width(width)
            .max_height(height)
            .min_scrolled_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| ui.vertical(|ui| tab(app, ui, d)));
        if beside {
            ui.add_space(PAGE_GAP - ui.spacing().item_spacing.x);
            page_beside(app, ui, d, height);
        }
    });
    ok_cancel(ui, confirm, open);
}

/// The room the printed page takes beside the tabs.
pub(super) const PAGE_W: f32 = 236.0;
const PAGE_GAP: f32 = 16.0;

/// The window's width with no page beside the tabs.
const WIDTH: f32 = 540.0;

/// Whether the printed page shows beside the tabs: the host can draw it, and there is room.
fn shows_page(app: &SheetApp, ctx: &egui::Context) -> bool {
    app.services.page_picture.is_some() && ctx.content_rect().width() >= WIDTH + PAGE_GAP + PAGE_W + 40.0
}

/// The window's width.
pub(super) fn width(app: &SheetApp, ctx: &egui::Context) -> f32 {
    if shows_page(app, ctx) { WIDTH + PAGE_GAP + PAGE_W } else { WIDTH }
}

/// The first page as it prints with what the window says now.
fn page_beside(app: &mut SheetApp, ui: &mut egui::Ui, d: &Dialog, height: f32) {
    let print = settings(app);
    let paper = d.values.get("paper").and_then(Json::as_str).unwrap_or(&print.paper);
    let (short, long) = print::paper_size(paper);
    let landscape = d.values.get("orientation").map_or(print.orientation == Orientation::Landscape, |o| o == "landscape");
    let size = if landscape { egui::vec2(long, short) } else { egui::vec2(short, long) };
    // Under the page is its number.
    let scale = (PAGE_W / size.x).min((height - form::ROW_H).max(1.0) / size.y);
    let pixels = (size.x * scale * ui.ctx().pixels_per_point()).round().clamp(1.0, 4096.0) as u32;
    let (Some(draw), Some(doc)) = (app.services.page_picture.as_mut(), app.session.active()) else { return };
    let job = PrintJob::new(doc, json!({"sheets": "active"})).with_setup(super::show::build_params(d));
    let shown = app.setup_preview.show(ui.ctx(), draw, job, (0, pixels), true);
    let tokens = Tokens::get(ui.ctx());
    ui.allocate_ui_with_layout(egui::vec2(PAGE_W, height), egui::Layout::top_down(egui::Align::Center), |ui| {
        ui.set_min_size(egui::vec2(PAGE_W, height));
        let (rect, response) = ui.allocate_exact_size(size * scale, egui::Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(rect, 2.0, tokens.paper);
        let say = |text: &str| {
            let job = egui::text::LayoutJob::simple(text.to_owned(), crate::theme::ui_font(12.0), tokens.text_dim, rect.width() - 16.0);
            let text = painter.layout_job(job);
            painter.galley(rect.center() - text.size() / 2.0, text, tokens.text_dim);
        };
        let mut name = t(ui, "Preview").to_owned();
        match &shown {
            Shown::Picture { texture, pages } => {
                let whole = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0));
                painter.image(texture.id(), fit(texture.size_vec2(), rect), whole, egui::Color32::WHITE);
                let number = t(ui, "Page {page} of {pages}").replace("{page}", "1").replace("{pages}", &pages.to_string());
                name = format!("{name}: {number}");
                ui.label(number);
            }
            Shown::Building => say(t(ui, "Building the page…")),
            Shown::Failed => say(t(ui, "The page can't be shown.")),
        }
        painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.0, tokens.input_border), egui::StrokeKind::Inside);
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, &name));
    });
}

/// `size` as large as `room` has place for, in its middle: the page before a turn of the paper keeps its
/// shape until the new one is there.
fn fit(size: egui::Vec2, room: egui::Rect) -> egui::Rect {
    let scale = (room.width() / size.x.max(1.0)).min(room.height() / size.y.max(1.0));
    egui::Rect::from_center_size(room.center(), size * scale)
}

/// The shown tab's own part of the window.
fn tab(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog) {
    match d.tab.as_str() {
        "Page" => page(app, ui, d),
        "HeaderFooter" => header_footer(app, ui, d),
        "Sheet" => {
            form_fields(app, ui, d);
            let print = settings(app);
            ui.label(egui::RichText::new(t(ui, "Print")).strong());
            tick(ui, d, "gridlines", "Gridlines", print.gridlines);
            tick(ui, d, "headings", "Row and column headings", print.headings);
        }
        _ => {
            form_fields(app, ui, d);
            let print = settings(app);
            ui.label(egui::RichText::new(t(ui, "Center on page")).strong());
            tick(ui, d, "centerH", "Horizontally", print.center_h);
            tick(ui, d, "centerV", "Vertically", print.center_v);
        }
    }
}

/// A check box that is the sheet's own setting, `now`, until it is clicked.
fn tick(ui: &mut egui::Ui, d: &mut Dialog, key: &str, label: &str, now: bool) {
    let mut on = d.values.get(key).and_then(Json::as_bool).unwrap_or(now);
    if ui.checkbox(&mut on, t(ui, label)).changed() {
        d.values.insert(key.into(), json!(on));
    }
}

/// Page: orientation, paper and scaling.
fn page(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let print = settings(app);
    ui.label(egui::RichText::new(t(ui, "Page Layout|Orientation")).strong());
    let landscape = d.values.get("orientation").map_or(print.orientation == Orientation::Landscape, |o| o == "landscape");
    ui.horizontal(|ui| {
        for (label, id) in [("Portrait", "portrait"), ("Landscape", "landscape")] {
            if ui.radio(landscape == (id == "landscape"), t(ui, label)).clicked() {
                d.values.insert("orientation".into(), json!(id));
            }
        }
    });
    let current = d.values.get("paper").and_then(Json::as_str).unwrap_or(&print.paper).to_owned();
    let label = ui.label(egui::RichText::new(t(ui, "Paper Size")).strong());
    craft_ui::ComboBox::from_id_salt("nexus_paper")
        .icon(crate::nexus_combo::chevron)
        .selected_text(t(ui, &current))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for paper in papers(app.ui.regional_format()) {
                if ui.selectable_label(paper == current, t(ui, paper)).clicked() {
                    d.values.insert("paper".into(), json!(paper));
                }
            }
        })
        .response
        .labelled_by(label.id);
    scaling(ui, d, &print);
}

fn whole(d: &Dialog, key: &str, now: u16) -> u16 {
    d.values.get(key).and_then(Json::as_f64).map_or(now, |n| n.clamp(0.0, 32767.0) as u16)
}

/// A percentage, or as many pages wide and tall as the person says (0 is as many as it takes).
fn scaling(ui: &mut egui::Ui, d: &mut Dialog, print: &PrintSettings) {
    let (wide, tall) = print.fit_to.unwrap_or((1, 1));
    let was = (
        d.values.get("fit").and_then(Json::as_bool).unwrap_or(print.fit_to.is_some()),
        whole(d, "scale", print.scale),
        whole(d, "fitWidth", wide),
        whole(d, "fitHeight", tall),
    );
    let (mut fit, mut scale, mut wide, mut tall) = was;
    ui.label(egui::RichText::new(t(ui, "Scaling")).strong());
    let any = t(ui, "Automatic").to_owned();
    ui.horizontal(|ui| {
        ui.radio_value(&mut fit, false, t(ui, "Percent of normal size"));
        let r = ui.add_enabled(!fit, egui::DragValue::new(&mut scale).range(10..=400).suffix("%").update_while_editing(true));
        r.accessible_name(t(ui, "Percent of normal size"));
    });
    ui.horizontal(|ui| {
        ui.radio_value(&mut fit, true, t(ui, "Fit to"));
        for (pages, label) in [(&mut wide, "pages wide"), (&mut tall, "pages tall")] {
            let any = any.clone();
            let field = egui::DragValue::new(pages)
                .range(0..=999)
                .update_while_editing(true)
                .custom_formatter(move |n, _| if n < 1.0 { any.clone() } else { format!("{n:.0}") });
            ui.add_enabled(fit, field).accessible_name(t(ui, label));
            ui.label(t(ui, label));
        }
    });
    if fit {
        ui.label(egui::RichText::new(t(ui, "0 pages: as many as needed.")).small());
    }
    let now = (fit, scale, wide, tall);
    if now != was {
        for (key, value) in [("fit", json!(fit)), ("scale", json!(scale)), ("fitWidth", json!(wide)), ("fitHeight", json!(tall))] {
            d.values.insert(key.into(), value);
        }
    }
}

/// The most characters a header or a footer holds, its codes included.
const MOST: usize = 255;

/// The box `index` of the six: the header's left, middle and right, then the footer's.
fn box_id(index: usize) -> egui::Id {
    egui::Id::unique("nexus_header_footer").with(index)
}

/// Header/Footer: three boxes for each, the fields to put in them, and how page 1 comes out.
fn header_footer(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog) {
    let print = settings(app);
    let lang = app.ui.language;
    let text = |d: &Dialog, part: usize| {
        let now = if part == 0 { &print.header } else { &print.footer };
        let set = [TEXTS[part], MARGINS[4 + part]].into_iter().find_map(|key| d.values.get(key).and_then(Json::as_str));
        set.unwrap_or(now).to_owned()
    };
    let mut full = false;
    for (part, title) in ["Header", "Footer"].into_iter().enumerate() {
        ui.label(egui::RichText::new(t(ui, title)).strong());
        let mut sections = print::split_header_footer(&text(d, part));
        let mut changed = false;
        ui.columns(3, |cols| {
            for (i, ((ui, section), side)) in cols.iter_mut().zip(&mut sections).zip(["Left", "Center", "Right"]).enumerate() {
                ui.spacing_mut().item_spacing.y = 4.0;
                let side = t(ui, side);
                ui.label(side);
                let mut shown = codes::readable(section, lang);
                let index = part * 3 + i;
                let field = ui.add(form::line(&mut shown).id(box_id(index)));
                let field = field.accessible_name(format!("{}: {side}", t(ui, title)));
                if field.has_focus() {
                    d.list_index = index;
                }
                if field.changed() {
                    *section = codes::stored(section, &shown, lang);
                    changed = true;
                }
            }
        });
        if changed {
            let joined = print::join_header_footer(&sections);
            if joined.chars().count() <= MOST {
                d.values.insert(TEXTS[part].into(), json!(joined));
            } else {
                full = true;
            }
        }
    }
    ui.label(t(ui, "Insert at the cursor:"));
    ui.horizontal_wrapped(|ui| {
        for (code, label) in codes::BUTTONS {
            if ui.add(form::button(t(ui, label))).clicked() {
                let (part, side) = (d.list_index / 3 % 2, d.list_index % 3);
                let mut sections = print::split_header_footer(&text(d, part));
                if let Some(section) = sections.get_mut(side) {
                    insert(ui.ctx(), box_id(part * 3 + side), section, code, lang);
                }
                let joined = print::join_header_footer(&sections);
                if joined.chars().count() <= MOST {
                    d.values.insert(TEXTS[part].into(), json!(joined));
                } else {
                    full = true;
                }
            }
        }
    });
    if full {
        ui.label(egui::RichText::new(t(ui, "A header or footer holds at most 255 characters.")).small());
    }
    let specs = [text(d, 0), text(d, 1)];
    // The printed page beside the tabs shows them in place.
    if !shows_page(app, ui.ctx()) || app.setup_preview.failed() {
        preview(app, ui, &specs);
        ui.label(egui::RichText::new(t(ui, crate::nexus_print_picture::SIMPLE)).small());
    }
}

/// Puts the field `code` in `section` where the caret of its box is, and the caret after it.
fn insert(ctx: &egui::Context, id: egui::Id, section: &mut String, code: char, lang: crate::i18n::Language) {
    let mut shown: Vec<char> = codes::readable(section, lang).chars().collect();
    let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
    let selected = state.cursor.char_range().map(|r| (usize::from(r.primary.index), usize::from(r.secondary.index)));
    let (a, b) = selected.unwrap_or((shown.len(), shown.len()));
    let (from, to) = (a.min(b).min(shown.len()), a.max(b).min(shown.len()));
    let name: Vec<char> = codes::name(code, lang).chars().collect();
    let caret = egui::text::CCursor::new(from + name.len());
    shown.splice(from..to, name);
    *section = codes::stored(section, &shown.into_iter().collect::<String>(), lang);
    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(caret)));
    state.store(ctx, id);
    ctx.memory_mut(|m| m.request_focus(id));
}

/// How many pages the workbook's shown sheet prints on, counted again only when it changed.
fn page_count(app: &SheetApp, ctx: &egui::Context) -> usize {
    let Some(doc) = app.session.active() else { return 1 };
    let key = (doc.uid, doc.revision, doc.wb.active_sheet());
    let id = egui::Id::unique("nexus_page_count");
    if let Some((known, pages)) = ctx.data(|data| data.get_temp::<((u64, u64, usize), usize)>(id))
        && known == key
    {
        return pages;
    }
    let pages = print::layouts(&doc.wb, &PrintOptions::default()).iter().map(|sheet| sheet.pages.len()).sum::<usize>().max(1);
    ctx.data_mut(|data| data.insert_temp(id, (key, pages)));
    pages
}

/// The top and the bottom of page 1 with the header and the footer written out.
fn preview(app: &SheetApp, ui: &mut egui::Ui, specs: &[String; 2]) {
    let Some(doc) = app.session.active() else { return };
    let (date, time) = print::hf_date_time(&doc.wb);
    let context = HfContext {
        page: 1,
        pages: page_count(app, ui.ctx()),
        sheet: doc.wb.active().map(|s| s.name.clone()).unwrap_or_default(),
        file: doc.display_title(),
        path: doc.path.clone().unwrap_or_default(),
        date,
        time,
    };
    ui.label(t(ui, "Preview"));
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 104.0), egui::Sense::hover());
    let tokens = Tokens::get(ui.ctx());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, 2.0, tokens.paper);
    painter.rect_stroke(rect, 2.0, egui::Stroke::new(1.0, tokens.input_border), egui::StrokeKind::Inside);
    let inner = rect.shrink2(egui::vec2(12.0, 8.0));
    let mut said = Vec::new();
    for (part, (spec, y)) in specs.iter().zip([inner.top(), inner.bottom()]).enumerate() {
        for (side, section) in print::expand_header_footer(spec, &context).iter().enumerate() {
            let text = section.text.trim();
            if text.is_empty() {
                continue;
            }
            said.push(text.to_owned());
            let (x, align) =
                [(inner.left(), egui::Align::Min), (inner.center().x, egui::Align::Center), (inner.right(), egui::Align::Max)][side.min(2)];
            let anchor = egui::Align2([align, if part == 0 { egui::Align::Min } else { egui::Align::Max }]);
            painter.text(egui::pos2(x, y), anchor, text, crate::theme::ui_font(12.0), tokens.text);
        }
    }
    // Where the cells are: lines, not cells, so nothing reads as the sheet's own data.
    for row in 0..4 {
        let y = inner.center().y - 15.0 + 10.0 * row as f32;
        painter.hline(inner.x_range(), y, egui::Stroke::new(1.0, tokens.separator));
    }
    let name = format!("{}: {}", t(ui, "Preview"), said.join(" · "));
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dialogs::build_params;

    fn app() -> SheetApp {
        let mut session = gridcraft_engine::Session::default();
        session.new_workbook();
        SheetApp::new(session, Default::default())
    }

    #[test]
    fn print_titles_names_the_repeated_rows_and_keeps_them() {
        let mut app = app();
        let mut d = Dialog::open(&mut app, "pageSetup", json!({"tab": "Sheet"})).unwrap();
        d.values.insert("titleRows".into(), json!("1:2"));
        d.values.insert("titleCols".into(), json!("$K:$L"));
        app.run(d.command.unwrap(), build_params(&d)).unwrap();
        let titles = |app: &SheetApp| app.session.active().and_then(|d| d.wb.active()).map(|s| (s.print.title_rows, s.print.title_cols)).unwrap();
        assert_eq!(titles(&app), (Some((0, 1)), Some((10, 11))));
        // Opened again and confirmed unchanged, they stay.
        let d = Dialog::open(&mut app, "pageSetup", json!({"tab": "Sheet"})).unwrap();
        app.run(d.command.unwrap(), build_params(&d)).unwrap();
        assert_eq!(titles(&app), (Some((0, 1)), Some((10, 11))));
    }

    /// `header` is a margin and a text: neither may take the other's place.
    #[test]
    fn a_header_text_and_the_header_margin_are_set_together() {
        let mut app = app();
        app.ui.region = Some(Locale::ViVn);
        let mut d = Dialog::open(&mut app, "pageSetup", json!({})).unwrap();
        d.values.insert("header".into(), json!(2.54));
        d.values.insert("headerText".into(), json!("&C&P"));
        app.run(d.command.unwrap(), build_params(&d)).unwrap();
        let print = settings(&app);
        assert_eq!(print.header, "&C&P");
        assert!((print.margins[4] - 1.0).abs() < 1e-4, "{:?}", print.margins);
        assert_eq!(print.footer, "");
    }
}
