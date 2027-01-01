//! NexusOffice: a PDF whose text the standard fonts can't show is drawn with embedded ones.

use gridcraft_core::Value;
use gridcraft_model::Workbook;
use gridcraft_pdf::nexus_faces::{Embedding, embedding, needs_embedding, watching};
use icu_normalizer::ComposingNormalizerBorrowed;

use super::SheetLayout;

/// Draws with the standard fonts when they have every letter, else with embedded faces.
///
/// The cells are looked through first, which spares a Vietnamese workbook a drawing for nothing.
/// Whatever else prints (headers, charts, notes, equations) is caught as it is drawn.
pub(super) fn render<R>(wb: &Workbook, layouts: &[SheetLayout], draw: impl Fn() -> R) -> R {
    if !cells_need_embedding(wb, layouts) {
        let (drawn, lacking) = watching(&draw);
        if !lacking {
            return drawn;
        }
    }
    let with = Embedding {
        fallback: epaint_default_fonts::UBUNTU_LIGHT,
        compose: |text| ComposingNormalizerBorrowed::new_nfc().normalize(text).into_owned(),
        folders: None,
    };
    embedding(with, draw)
}

fn cells_need_embedding(wb: &Workbook, layouts: &[SheetLayout]) -> bool {
    layouts
        .iter()
        .filter_map(|layout| wb.sheet(layout.sheet))
        .any(|sheet| sheet.cells.iter().any(|(_, cell)| matches!(&cell.value, Value::Text(text) if needs_embedding(text))))
}
