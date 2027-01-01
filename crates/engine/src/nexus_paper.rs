//! NexusOffice: the paper a new sheet starts on follows the regional format: A4 in Vietnam. A
//! sheet read from a file keeps the file's paper.

use std::sync::Arc;

use gridcraft_core::Locale;
use gridcraft_model::{Sheet, Workbook};

use crate::DocState;

/// The paper a sheet starts on where `locale` is used.
fn usual(locale: Locale) -> &'static str {
    match locale {
        Locale::ViVn => "A4",
        Locale::EnUs => "Letter",
    }
}

/// `sheet`, just made, on the paper used where `locale` is.
pub(crate) fn on_usual_paper(mut sheet: Sheet, locale: Locale) -> Sheet {
    sheet.print.paper = usual(locale).to_owned();
    sheet
}

/// Every sheet of a workbook just made, on the paper used where its locale is.
pub(crate) fn all_on_usual_paper(wb: &mut Workbook) {
    all_on_paper_of(wb, wb.locale);
}

/// Every sheet of a workbook read from a file that has no paper to say (a CSV file, a web page), on
/// the paper used where `locale` is.
pub(crate) fn all_on_paper_of(wb: &mut Workbook, locale: Locale) {
    let paper = usual(locale);
    for sheet in wb.sheets.iter_mut().filter(|sheet| sheet.print.paper != paper) {
        Arc::make_mut(sheet).print.paper = paper.to_owned();
    }
}

/// The empty workbook an app starts with is made before the region is known: it goes to that
/// region's paper too, as long as nothing was put in it.
pub(crate) fn follow_region(d: &mut DocState, locale: Locale) {
    let untouched = d.path.is_none() && !d.is_dirty() && d.wb.sheets.iter().all(|sheet| sheet.used_range().is_none());
    if d.wb.locale == locale || !untouched {
        return;
    }
    let mut wb = (*d.wb).clone();
    wb.locale = locale;
    all_on_usual_paper(&mut wb);
    d.wb = Arc::new(wb);
    d.saved = d.wb.clone();
}
