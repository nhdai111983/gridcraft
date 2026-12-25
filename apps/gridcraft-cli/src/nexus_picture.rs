//! NexusOffice: `picture`, cells of a workbook as a PNG or JPEG file, drawn without a window.

use gridcraft_engine::core::RangeRef;

use crate::{Args, activate_sheet, open};

pub fn run(args: &[String]) -> Result<(), String> {
    let a = Args::parse(args, &["range", "sheet", "scale"], &[])?;
    let input = a.pos(0, "<in>")?;
    let out = a.pos(1, "<out>")?;
    a.no_extra(2)?;
    let format = gridcraft_ui_egui::nexus_picture::format_of(out)?;
    let scale = match a.opt("scale") {
        None => 2.0,
        Some(s) => s.parse::<f32>().ok().filter(|s| (0.5..=4.0).contains(s)).ok_or("--scale must be between 0.5 and 4")?,
    };
    let mut s = open(input)?;
    activate_sheet(&mut s, a.opt("sheet"))?;
    let used = s.doc().map_err(|e| e.to_string())?.wb.active().and_then(gridcraft_engine::model::Sheet::used_range);
    let range = match a.opt("range") {
        Some(r) => RangeRef::parse(r).ok_or_else(|| format!("{r}: not a range"))?,
        None => used.ok_or("the sheet is empty")?,
    };
    let picture = gridcraft_ui_egui::SheetApp::new(s, Default::default()).picture_of(range, scale)?;
    let bytes = gridcraft_ui_egui::nexus_picture::encode(&picture, format)?;
    gridcraft_engine::io::write_file(out, &bytes).map_err(|e| e.to_string())?;
    eprintln!("wrote {out} ({} x {} pixels, {} bytes)", picture.width(), picture.height(), bytes.len());
    Ok(())
}
