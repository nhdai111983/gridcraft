//! NexusOffice: number boxes of the dialogs, written the region's way.

use gridcraft_engine::core::Locale;

/// `field` with at most two decimals, and in a Vietnamese region a decimal comma. Typing takes a
/// comma or a point: a point before the last three digits is no thousands mark in these boxes
/// (margins, sizes, counts).
pub(super) fn localized(field: egui::DragValue<'_>, region: Locale) -> egui::DragValue<'_> {
    if region != Locale::ViVn {
        return field.max_decimals(2);
    }
    field.max_decimals(2).custom_formatter(|n, _| shown(n)).custom_parser(typed)
}

fn shown(n: f64) -> String {
    let text = format!("{n:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0".into() } else { text.replace('.', ",") }
}

fn typed(text: &str) -> Option<f64> {
    text.trim().replace(',', ".").parse().ok().filter(|n: &f64| n.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_number_reads_back_as_it_is_shown() {
        for n in [0.0, 3.0, 1.78, -0.5, 120.25] {
            assert_eq!(typed(&shown(n)), Some(n), "{}", shown(n));
        }
        assert!(shown(1.778).contains(',') && !shown(1.778).contains('.'));
        assert_eq!(typed("1.5"), typed("1,5"), "either mark is taken");
        assert_eq!(typed("1,2,3"), None);
    }
}
