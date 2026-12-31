//! NexusOffice: the selected cells as a picture, to paste into a letter or a chat or to save as a
//! PNG or JPEG file. The cells are painted by the grid's own code into a context without a
//! window, so the picture shows them as the sheet does (fonts, conditional formats, charts and
//! pictures on them), at 100% whatever the zoom, without the headings and the selection.
//! [`raster`] turns the triangles into pixels, so it works with no graphics card: the command line
//! uses it too.

use gridcraft_engine::core::RangeRef;
use gridcraft_engine::model::SheetViewMode;
use serde_json::{Value as Json, json};

use crate::SheetApp;
use crate::file_dialogs::AfterPick;
use crate::grid::{Geo, QuadrantPaint, paint_quadrant};

mod raster;

/// Most pixels a picture may have (256 MB unpacked).
const MAX_PIXELS: f64 = 64_000_000.0;
/// Longest side of a picture.
const MAX_SIDE: f64 = 16_384.0;
/// Pixels per sheet pixel when the command doesn't say: a sharp picture on today's screens.
const DEFAULT_SCALE: f32 = 2.0;
/// JPEG quality: text stays clean.
const JPEG_QUALITY: u8 = 92;

/// The range to draw: `range`, or the selection. Whole rows and columns end where the sheet's
/// content does.
fn wanted(app: &SheetApp, params: &Json) -> Result<RangeRef, String> {
    let d = app.session.active().ok_or("no workbook open")?;
    let range = match params.get("range").and_then(Json::as_str) {
        Some(text) => RangeRef::parse(text).ok_or_else(|| format!("not a range: `{text}`"))?,
        None => d.selection.current(),
    };
    if !(range.is_full_rows() || range.is_full_cols()) {
        return Ok(range);
    }
    let used = d.wb.active().and_then(gridcraft_engine::model::Sheet::used_range);
    used.and_then(|u| range.intersection(&u)).ok_or_else(|| "The selected rows or columns are empty.".into())
}

fn scale(params: &Json) -> Result<f32, String> {
    let Some(v) = params.get("scale").filter(|v| !v.is_null()) else { return Ok(DEFAULT_SCALE) };
    v.as_f64().filter(|s| (0.5..=4.0).contains(s)).map(|s| s as f32).ok_or_else(|| "The picture's scale must be between 0.5 and 4.".into())
}

impl SheetApp {
    /// The cells of `range` on the active sheet as a picture, `scale` pixels to a sheet pixel.
    pub fn picture_of(&mut self, range: RangeRef, scale: f32) -> Result<image::RgbaImage, String> {
        // A selected chart's source outlines and handles are not part of the picture.
        let selected = self.selected_object.take();
        let picture = crate::nexus_fonts::apart(|| paint(self, range, scale));
        self.selected_object = selected;
        picture
    }

    /// `ui.copyPicture`: puts the picture on the system clipboard at the next frame.
    pub(crate) fn copy_picture(&mut self, params: &Json) -> Result<Json, String> {
        let picture = self.picture_of(wanted(self, params)?, scale(params)?)?;
        let (w, h) = picture.dimensions();
        self.picture_to_copy = Some(egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], picture.as_raw()));
        // Paste now means this picture, not the cells copied before it.
        self.session.clipboard = None;
        let said = self.ui.language.tr("Copied as a picture ({width} × {height} pixels).");
        self.toast = Some((said.replace("{width}", &w.to_string()).replace("{height}", &h.to_string()), crate::clock::now_ms()));
        Ok(json!({"width": w, "height": h}))
    }

    /// `ui.savePicture`: writes the picture to `path`, by its extension; with no path it asks for
    /// one. The browser downloads it.
    pub(crate) fn save_picture(&mut self, params: &Json) -> Result<Json, String> {
        let name = "Picture.png";
        let path = match params.get("path").and_then(Json::as_str).filter(|p| !p.is_empty()) {
            Some(path) => path.to_string(),
            None => {
                let request = crate::FileDialogRequest::Save { name: name.into(), types: vec!["png".into(), "jpg".into()] };
                if self.ask_file(request, AfterPick::SavePicture) {
                    return Ok(Json::Null);
                }
                match &self.services.pick_save {
                    Some(pick) => match pick(name) {
                        Some(path) if format_of(&path).is_err() => format!("{path}.png"),
                        Some(path) => path,
                        None => return Ok(Json::Null),
                    },
                    None if self.services.download.is_some() => name.to_string(),
                    // No one to ask where: never into whatever folder the program runs in.
                    None => return Err("Save the picture as .png or .jpg.".into()),
                }
            }
        };
        let format = format_of(&path)?;
        let picture = self.picture_of(wanted(self, params)?, scale(params)?)?;
        let bytes = encode(&picture, format)?;
        match &self.services.download {
            Some(download) => download(&path, &bytes),
            None => gridcraft_engine::io::write_file(&path, &bytes).map_err(|e| e.to_string())?,
        }
        Ok(json!({"path": path, "width": picture.width(), "height": picture.height(), "bytes": bytes.len()}))
    }

    /// Hands a copied picture to the window's clipboard. Called every frame from `logic`.
    pub(crate) fn publish_picture(&mut self, ctx: &egui::Context) {
        if let Some(picture) = self.picture_to_copy.take() {
            ctx.copy_image(picture);
        }
    }
}

/// The picture format a file name asks for.
pub fn format_of(path: &str) -> Result<image::ImageFormat, String> {
    let ext = std::path::Path::new(path).extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    match ext.as_str() {
        "png" => Ok(image::ImageFormat::Png),
        "jpg" | "jpeg" => Ok(image::ImageFormat::Jpeg),
        _ => Err("Save the picture as .png or .jpg.".into()),
    }
}

/// The picture as a file.
pub fn encode(picture: &image::RgbaImage, format: image::ImageFormat) -> Result<Vec<u8>, String> {
    let mut out = std::io::Cursor::new(Vec::new());
    let done = if format == image::ImageFormat::Jpeg {
        // JPEG has no transparency; the sheet's white is under everything already.
        let rgb = image::DynamicImage::ImageRgba8(picture.clone()).into_rgb8();
        image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, JPEG_QUALITY).encode_image(&rgb)
    } else {
        picture.write_to(&mut out, format)
    };
    done.map_err(|e| format!("The picture couldn't be written: {e}"))?;
    Ok(out.into_inner())
}

fn paint(app: &SheetApp, range: RangeRef, scale: f32) -> Result<image::RgbaImage, String> {
    let d = app.session.active().ok_or("no workbook open")?;
    let wb = d.wb.clone();
    let si = wb.active_sheet();
    // The sheet by itself: at 100%, with nothing frozen and no headings or outline beside it.
    let mut sh = wb.sheet(si).ok_or("no workbook open")?.clone();
    (sh.zoom, sh.freeze, sh.show_headings, sh.show_outline_symbols, sh.view) = (100, None, false, false, SheetViewMode::Normal);
    let at_origin = Geo::new(&sh, egui::Rect::from_min_size(egui::Pos2::ZERO, egui::Vec2::splat(1.0)), egui::Vec2::ZERO);
    let cells = at_origin.range_rect(&sh, range);
    let size = cells.size();
    if size.x < 1.0 || size.y < 1.0 {
        return Err("The selected cells are all hidden.".into());
    }
    let (w, h) = (f64::from(size.x * scale).round(), f64::from(size.y * scale).round());
    if w > MAX_SIDE || h > MAX_SIDE || w * h > MAX_PIXELS {
        return Err(format!("The selection is too large for a picture ({w} × {h} pixels). Select fewer cells."));
    }
    let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
    let geo = Geo::new(&sh, rect, cells.min.to_vec2());

    let ctx = egui::Context::default();
    ctx.set_fonts(app.picture_fonts());
    crate::theme::apply(&ctx, false);
    crate::i18n::set_current(&ctx, app.ui.language);
    crate::nexus_region::set_current(&ctx, app.ui.formula_locale());
    let mut input = egui::RawInput { screen_rect: Some(rect), max_texture_side: Some(8192), ..Default::default() };
    input.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(scale);
    let mut out = ctx.run_ui(input, |ui| {
        let tokens = crate::theme::Tokens::get(ui.ctx());
        let painter = ui.ctx().layer_painter(egui::LayerId::background()).with_clip_rect(rect);
        painter.rect_filled(rect, 0.0, tokens.grid_bg);
        let mirror_from = painter.add(egui::Shape::Noop);
        let mut cf = gridcraft_engine::cf::CfCache::new();
        paint_quadrant(QuadrantPaint {
            painter: &painter,
            geo: &geo,
            workbook: &wb,
            sheet_index: si,
            sheet: &sh,
            rows: (range.start.row, range.end.row),
            cols: (range.start.col, range.end.col),
            cf: &mut cf,
            tokens: &tokens,
            active_row: None,
            active_col: None,
        });
        let objects = crate::chartview::paint_objects(app, &painter, &geo, &wb, si, &sh);
        if geo.rtl {
            let mirror_to = painter.add(egui::Shape::Noop);
            crate::grid::mirror_painted(ui.ctx(), painter.layer_id(), mirror_from.0..mirror_to.0, &geo, &objects);
        }
    });
    let textures = raster::Textures::of(&out.textures_delta);
    out.textures_delta.clear();
    let primitives = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
    Ok(raster::draw(&primitives, &textures, out.pixels_per_point, [w as u32, h as u32]))
}

#[cfg(test)]
mod font_tests {
    use gridcraft_engine::Session;
    use gridcraft_engine::core::{CellRef, RangeRef};

    use crate::fonts::role_key;
    use crate::nexus_fonts::{apart, is_bound, set_bound};

    /// File › Home draws other workbooks in the background: the fonts the open workbook's cells
    /// are drawn in stay bound, and stay bound to it alone. The open workbook's list is one apart
    /// here too: other tests write the app's own at any time.
    #[test]
    fn a_picture_leaves_the_apps_bound_fonts_alone() {
        let cell = role_key("A Font Of The Open Workbook", false, false);
        let kept = apart(|| {
            set_bound(vec![cell.clone(), crate::theme::CELL.to_owned()]);
            let mut session = Session::new();
            session.new_workbook();
            let mut app = crate::SheetApp::new(session, crate::Services::default());
            app.use_prepared_fonts();
            let picture = app.picture_of(RangeRef::new(CellRef::new(0, 0), CellRef::new(3, 3)), 1.0);
            assert!(picture.is_ok(), "a picture was made");
            (is_bound(&cell), is_bound(crate::theme::MONO))
        });
        assert_eq!(kept, (true, false), "the open workbook's font, and none of the picture's own");
        let own = apart(|| {
            let _ = crate::theme::pinned_font_definitions();
            is_bound(crate::theme::MONO)
        });
        assert!(own, "what the picture's fonts bind goes to the picture's list");
    }
}
