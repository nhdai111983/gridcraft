//! NexusOffice: the tiles of File › Home and File › New: a blank workbook and the ready-made ones,
//! each with a picture of its first sheet (`nexus_file_page`).

use gridcraft_engine::core::{CellRef, RangeRef};
use gridcraft_engine::{Session, core::Locale};

use super::{Language, NavColors, Outcome, SheetApp, Tokens, Ui, json, theme, vec2};
use crate::nexus_file_page as page;

/// A tile's picture.
const TILE: egui::Vec2 = vec2(168.0, 112.0);
/// How much of a sheet's width a picture shows, in points of the sheet at 100%: all that is used,
/// within these.
const SHOWN: std::ops::RangeInclusive<f32> = 480.0..=1000.0;

/// The File page's look in this app's theme.
pub(super) fn look(t: &Tokens) -> page::Look {
    let nav = NavColors::of(t);
    page::Look {
        text: t.text,
        off: t.text_disabled,
        selected: nav.selected,
        selected_text: nav.marker,
        bar: nav.marker,
        hover: nav.hover,
        line: t.ribbon_border,
        link: t.accent,
        regular: theme::ui_font,
        bold: theme::ui_bold,
        rtl: false,
    }
}

/// A ready-made workbook: the `file.new` sample, its name and its group.
struct Ready {
    id: &'static str,
    name: &'static str,
    group: &'static str,
}

/// The ready-made workbooks. A Vietnamese interface offers the Vietnamese ones (payroll, quotation,
/// receivables…); upstream's samples are in English, in dollars.
fn ready(lang: Language) -> Vec<Ready> {
    if lang.code() == "vi" {
        gridcraft_engine::nexus_templates_vi::CATALOG.iter().map(|t| Ready { id: t.id, name: t.name, group: t.group }).collect()
    } else {
        gridcraft_engine::sample::SAMPLES.iter().map(|&(id, name)| Ready { id, name, group: "Templates" }).collect()
    }
}

/// The first sheet of the workbook `file.new` makes from `sample` (a blank one for `None`), as
/// wide as [`SHOWN`] says, `wide` pixels across.
fn first_sheet(sample: Option<&str>, lang: Language, pinned: bool, wide: u32) -> Option<egui::ColorImage> {
    let mut session = Session::new();
    if lang.code() == "vi" {
        session.locale = Locale::ViVn;
    }
    session.execute("file.new", sample.map_or(json!({}), |s| json!({"sample": s}))).ok()?;
    let mut app = SheetApp::new(session, crate::Services::default());
    app.ui.language = lang;
    if pinned {
        app.use_prepared_fonts();
    }
    let sheet = app.session.active()?.wb.active()?;
    let used = sheet.used_range().map_or(0, |r| r.end.col + 1);
    let width = (0..used.min(60)).map(|c| sheet.col_width(c)).sum::<f32>().clamp(*SHOWN.start(), *SHOWN.end());
    let shown = vec2(width, width * TILE.y / TILE.x);
    // Whole columns and rows, up to the ones that reach the picture's far sides.
    let reach = |least: f32, most: u32, size: &dyn Fn(u32) -> f32| {
        let mut sum = 0.0;
        (0..most).find(|&i| {
            sum += size(i);
            sum >= least
        })
    };
    let col = reach(shown.x, 60, &|c| sheet.col_width(c))?;
    let row = reach(shown.y, 200, &|r| sheet.row_height(r))?;
    let picture = app.picture_of(RangeRef::new(CellRef::new(0, 0), CellRef::new(row, col)), 1.0).ok()?;
    // The far column may stick out: every picture is cut to the same part of its sheet.
    let (w, h) = (picture.width().min(shown.x as u32), picture.height().min(shown.y as u32));
    let part = image::imageops::crop_imm(&picture, 0, 0, w, h).to_image();
    let high = (f64::from(wide) * f64::from(h) / f64::from(w.max(1))).round() as u32;
    let small = image::imageops::resize(&part, wide, high.max(1), image::imageops::FilterType::Triangle);
    Some(egui::ColorImage::from_rgba_unmultiplied([small.width() as usize, small.height() as usize], small.as_raw()))
}

/// One tile; a click makes the workbook and leaves the File page.
fn tile(app: &mut SheetApp, ui: &mut Ui, out: &mut Outcome, sample: Option<&'static str>, name: &str) {
    let (t, lang, pinned) = (Tokens::get(ui.ctx()), app.ui.language, app.prepared_fonts());
    let wide = (TILE.x * ui.ctx().pixels_per_point()).round().clamp(1.0, 2048.0) as u32;
    let key = format!("sheet:{}:{}:{wide}", sample.unwrap_or_default(), lang.code());
    let picture = page::picture(ui.ctx(), &key, || Box::new(move || first_sheet(sample, lang, pinned, wide)));
    if page::tile(ui, &look(&t), TILE, name, t.grid_bg, picture.as_ref()).clicked() {
        app.run_or_alert("file.new", sample.map_or(json!({}), |s| json!({"sample": s})));
        out.close = true;
    }
}

/// Home: a blank workbook and as many ready-made ones as one row holds. True when all of them were
/// asked for.
pub(super) fn one_row(app: &mut SheetApp, ui: &mut Ui, out: &mut Outcome) -> bool {
    let (lang, look) = (app.ui.language, look(&Tokens::get(ui.ctx())));
    let all = page::section(ui, &look, lang.tr("New"), Some(lang.tr("See all templates ›")));
    let fit = page::in_a_row(ui.available_width(), TILE.x);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = page::GAP;
        tile(app, ui, out, None, lang.tr("Blank workbook"));
        for r in ready(lang).into_iter().take(fit - 1) {
            tile(app, ui, out, Some(r.id), lang.tr(r.name));
        }
    });
    all
}

/// New: a blank workbook, then every ready-made one under its group.
pub(super) fn all(app: &mut SheetApp, ui: &mut Ui, out: &mut Outcome) {
    let (lang, look) = (app.ui.language, look(&Tokens::get(ui.ctx())));
    tile(app, ui, out, None, lang.tr("Blank workbook"));
    let list = ready(lang);
    for (i, first) in list.iter().enumerate() {
        if list.iter().take(i).any(|r| r.group == first.group) {
            continue;
        }
        ui.add_space(20.0);
        page::section(ui, &look, lang.tr(first.group), None);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(page::GAP, 14.0);
            for r in list.iter().filter(|r| r.group == first.group) {
                tile(app, ui, out, Some(r.id), lang.tr(r.name));
            }
        });
    }
}
