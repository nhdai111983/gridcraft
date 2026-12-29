//! NexusOffice: how the status bar writes a selection's average, sum, minimum and maximum.
//!
//! They follow the active cell's number format. A cell without one shows a sum with the digits it
//! has and an average with two decimals at most; pointing at the figure shows all of its digits.

use gridcraft_engine::core::Value;
use gridcraft_engine::display;
use gridcraft_engine::model::Workbook;

const EVERY_DIGIT: &str = "#,##0.##########";

/// `value` as the status bar shows it. `code` is the active cell's number format.
pub(crate) fn shown(wb: &Workbook, code: &str, value: f64, average: bool) -> String {
    if !is_plain(code) {
        return display::format(&Value::Number(value), code, wb).text.trim().to_owned();
    }
    // An average too small for two decimals keeps its digits: `0` would be wrong.
    let short = average && (value == 0.0 || value.abs() >= 0.005);
    plain(wb, if short { "#,##0.##" } else { EVERY_DIGIT }, value)
}

/// `value` with all of its digits, for the tooltip. A date stays a date.
pub(crate) fn exact(wb: &Workbook, code: &str, value: f64, average: bool) -> String {
    let format = display::number_format(code);
    if format.is_date() {
        return shown(wb, code, value, average);
    }
    plain(wb, if format.is_percent() { "#,##0.##########%" } else { EVERY_DIGIT }, value)
}

fn is_plain(code: &str) -> bool {
    let format = display::number_format(code);
    format.is_general() || format.is_text()
}

/// An optional decimal leaves its separator after a whole number: `6,` in Vietnamese, `6,%`.
fn plain(wb: &Workbook, code: &str, value: f64) -> String {
    let point = display::locale(wb).decimal_separator();
    let text = display::format(&Value::Number(value), code, wb).text;
    match text.strip_suffix('%') {
        Some(number) => format!("{}%", number.trim_end_matches(point)),
        None => text.trim_end_matches(point).to_owned(),
    }
}
