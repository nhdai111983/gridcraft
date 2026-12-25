//! NexusOffice: what typing a value into the grid does beyond storing it, as in Excel.
//!
//! QC-SHT-12: a formula typed into a General cell takes the number format of the first cell it
//! reads (`=SUM(B2:B5)` over `1.234,50` shows `2.001.979,25`, not `2001979`), for formulas
//! that keep their inputs' unit: SUM-like functions, rounding, and plain arithmetic.
//!
//! QC-SHT-10: typing a date or a formatted number, or a formula that takes its inputs' number
//! format (`=SUM(F4:F11)*8%`), into a
//! default-width column widens the column to show it, instead of leaving `#######`. A column
//! whose width someone set, here or in the file it came from, is left alone (it shows `###`: a
//! form laid out for print keeps its columns), and so are General numbers (they narrow to fewer digits instead) and
//! formulas that bring a format of their own (`=DATE(…)`). Giving numbers a number format they no longer fit
//! in widens the same way, formulas' results included.

use gridcraft_core::{CellRef, RangeRef, Value};
use gridcraft_formula::{BinOp, Expr, SheetSel};
use gridcraft_model::Workbook;

/// Functions whose result is in the unit of their first argument.
const KEEPS_UNIT: &[&str] = &[
    "SUM",
    "AVERAGE",
    "MIN",
    "MAX",
    "MEDIAN",
    "SUBTOTAL",
    "AGGREGATE",
    "ROUND",
    "ROUNDUP",
    "ROUNDDOWN",
    "ABS",
    "SUMIF",
    "SUMIFS",
    "AVERAGEIF",
    "AVERAGEIFS",
    "MINIFS",
    "MAXIFS",
];

/// Whether `e` gives a result in its inputs' unit (see [`KEEPS_UNIT`]).
fn keeps_unit(e: &Expr) -> bool {
    match e {
        Expr::Paren(x) | Expr::Unary(_, x) => keeps_unit(x),
        Expr::Ref(_) => true,
        Expr::Call(name, _) => KEEPS_UNIT.contains(&name.as_str()),
        Expr::Binary(op, a, b) => matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div) && (keeps_unit(a) || keeps_unit(b)),
        _ => false,
    }
}

/// Gives the formula just typed at `at` the number format of the first cell it reads, when the
/// cell is General and the formula keeps its inputs' unit. Returns whether it did.
pub(crate) fn inherit_number_format(wb: &mut Workbook, sheet: usize, at: CellRef) -> bool {
    let Some(sh) = wb.sheet(sheet) else { return false };
    let Some(cell) = sh.cell(at) else { return false };
    let Some(expr) = cell.formula.as_ref().and_then(|f| f.expr.clone()) else { return false };
    let style = cell.style;
    if !wb.styles.get(style).num_fmt.as_str().eq_ignore_ascii_case("General") || !keeps_unit(&expr) {
        return false;
    }
    let Some(first) = expr.references().into_iter().find(|r| r.sheet == SheetSel::Current).map(|r| r.range().start) else { return false };
    let code = wb.styles.get(sh.style_id(first)).num_fmt.as_str().to_string();
    if code.eq_ignore_ascii_case("General") || code == "@" {
        return false;
    }
    let derived = wb.styles.derive(style, |s| s.num_fmt = gridcraft_model::NumFmt::new(&code));
    let Some(sh) = wb.sheet_mut(sheet) else { return false };
    let Some(c) = sh.cells.get(at).cloned() else { return false };
    sh.set_cell(at, gridcraft_model::Cell { style: derived, ..c });
    true
}

/// Widest column this ever makes (Excel's 255 characters).
const MAX_WIDTH: f32 = 1785.0;

/// Widens column `at.col` of `sheet` in `wb` when the number or date just entered at `at`, typed
/// or calculated by the formula typed there, doesn't fit. Returns whether the width changed.
pub(crate) fn widen_for_entered(wb: &mut Workbook, sheet: usize, at: CellRef) -> bool {
    widen_for_number(wb, sheet, at, None)
}

/// Most cells one number-format command measures: past it a huge selection keeps its widths.
const MAX_MEASURED: usize = 100_000;

/// Widens the columns of `ranges` whose numbers, typed or calculated, no longer fit in their new
/// number format. `measure` is the front end's text width, when it has one.
pub(crate) fn widen_for_formatted_numbers(wb: &mut Workbook, sheet: usize, ranges: &[RangeRef], measure: Option<&crate::TextWidth>) {
    let Some(sh) = wb.sheet(sheet) else { return };
    let cells: Vec<CellRef> = ranges
        .iter()
        .flat_map(|r| sh.cells.iter_range(*r))
        .filter(|(at, cell)| matches!(cell.value, Value::Number(_)) && may_widen(sh, at.col))
        .map(|(at, _)| at)
        .take(MAX_MEASURED)
        .collect();
    for at in cells {
        widen_for_number(wb, sheet, at, measure);
    }
}

/// Whether column `col` has a width of the app's own choosing: a width set by hand (or read from
/// the file) stays, and so does a hidden column.
fn may_widen(sh: &gridcraft_model::Sheet, col: u32) -> bool {
    sh.cols.get(&col).is_none_or(|c| !c.hidden && (c.size.is_none() || c.widened))
}

/// Widens column `at.col` when the number at `at` doesn't fit in it.
fn widen_for_number(wb: &mut Workbook, sheet: usize, at: CellRef, measure: Option<&crate::TextWidth>) -> bool {
    let Some(sh) = wb.sheet(sheet) else { return false };
    if !sh.cell(at).is_some_and(|c| matches!(c.value, Value::Number(_))) {
        return false;
    }
    if !may_widen(sh, at.col) || sh.merge_at(at).is_some_and(|m| !m.is_single()) {
        return false;
    }
    let style = wb.styles.get(sh.style_id(at));
    // General shows fewer digits instead; shrunk and repeated numbers always fit.
    if style.num_fmt.as_str().eq_ignore_ascii_case("General") || style.align.shrink || style.align.h == gridcraft_model::HAlign::Fill {
        return false;
    }
    let text = crate::display::value_text(wb, sh, at);
    let estimate = crate::cmd::format::approx_text_width(&text, style.font.size, style.font.bold);
    let width = measure.map_or(estimate, |m| m(&text, &style.font, false).max(estimate));
    let need = width + 6.0 + style.align.indent as f32 * 9.0;
    if !need.is_finite() || need <= sh.col_width(at.col) {
        return false;
    }
    let Some(sh) = wb.sheet_mut(sheet) else { return false };
    let e = sh.cols.entry(at.col).or_default();
    e.size = Some(need.clamp(8.0, MAX_WIDTH).ceil());
    e.widened = true;
    true
}

/// A label a PivotTable writes on the sheet, in the language of the workbook's region as Excel's
/// follow the system's.
pub(crate) fn pivot_word(locale: gridcraft_core::Locale, en: &'static str) -> &'static str {
    if locale != gridcraft_core::Locale::ViVn {
        return en;
    }
    match en {
        "Row Labels" => "Nhãn hàng",
        "Column Labels" => "Nhãn cột",
        "Grand Total" => "Tổng cộng",
        "Total" => "Tổng",
        "Values" => "Giá trị",
        "choose fields" => "chọn trường",
        "Chart Title" => "Tiêu đề biểu đồ",
        _ => en,
    }
}

/// The label Subtotal writes for a group (`An Total`, `Tổng của An` in a Vietnamese region), or
/// for the whole list.
pub(crate) fn subtotal_label(locale: gridcraft_core::Locale, what: &str, group: Option<&str>) -> String {
    if locale != gridcraft_core::Locale::ViVn {
        return group.map_or_else(|| format!("Grand {what}"), |g| format!("{g} {what}"));
    }
    let (of, all) = match what {
        "Count" => ("Số lượng", "Tổng số lượng"),
        "Average" => ("Trung bình", "Trung bình chung"),
        "Max" => ("Lớn nhất", "Lớn nhất chung"),
        "Min" => ("Nhỏ nhất", "Nhỏ nhất chung"),
        "Product" => ("Tích", "Tích chung"),
        _ => ("Tổng", "Tổng cộng"),
    };
    group.map_or_else(|| all.to_string(), |g| format!("{of} của {g}"))
}

/// A value field's automatic name (`Sum of Sales`, `Tổng của Doanh thu` in a Vietnamese region).
pub(crate) fn pivot_value_name(locale: gridcraft_core::Locale, func: gridcraft_model::PivotFunc, field: &str) -> String {
    use gridcraft_model::PivotFunc as F;
    if locale != gridcraft_core::Locale::ViVn {
        return format!("{} of {field}", crate::pivot::func_caption(func));
    }
    let what = match func {
        F::Sum => "Tổng",
        F::Count | F::CountNumbers => "Số lượng",
        F::Average => "Trung bình",
        F::Max => "Lớn nhất",
        F::Min => "Nhỏ nhất",
        F::Product => "Tích",
        F::DistinctCount => "Số giá trị khác nhau",
        F::StdDev | F::StdDevP => "Độ lệch chuẩn",
        F::Var | F::VarP => "Phương sai",
    };
    format!("{what} của {field}")
}

/// The column headers a forecast sheet writes: the timeline's and the values' when the data has
/// none, then the forecast's and its two bounds' for the value column `of`.
pub(crate) fn forecast_words(locale: gridcraft_core::Locale) -> [&'static str; 5] {
    match locale {
        gridcraft_core::Locale::ViVn => ["Mốc thời gian", "Giá trị", "Dự báo", "Cận dưới tin cậy", "Cận trên tin cậy"],
        _ => ["Timeline", "Values", "Forecast", "Lower Confidence Bound", "Upper Confidence Bound"],
    }
}

/// The word new table headers are named with (`Column1`; `Cột1` in a Vietnamese region, as
/// Excel names them in the system's language).
pub(crate) fn column_word(locale: gridcraft_core::Locale) -> &'static str {
    match locale {
        gridcraft_core::Locale::ViVn => "Cột",
        _ => "Column",
    }
}

#[cfg(test)]
mod pivot_label_tests {
    use crate::Session;
    use serde_json::json;

    /// A report in a workbook with Vietnamese formats has Vietnamese labels, and a value field
    /// named after its function keeps following it.
    #[test]
    fn a_vietnamese_report_is_labelled_in_vietnamese() {
        let mut s = Session::new();
        s.new_workbook();
        std::sync::Arc::make_mut(&mut s.doc_mut().unwrap().wb).locale = gridcraft_core::Locale::ViVn;
        for (cell, input) in [("A1", "Vùng"), ("B1", "Tiền"), ("A2", "Bắc"), ("B2", "10"), ("A3", "Nam"), ("B3", "30")] {
            s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
        }
        s.execute("insert.pivotTable", json!({"source": "Sheet1!A1:B3"})).unwrap();
        s.execute("pivot.addField", json!({"field": "Vùng", "area": "rows"})).unwrap();
        s.execute("pivot.addField", json!({"field": "Tiền", "area": "values"})).unwrap();
        let shown = |s: &Session| -> Vec<String> {
            let wb = &s.doc().unwrap().wb;
            let sheet = wb.sheet(wb.active_sheet()).unwrap();
            sheet.cells.iter().map(|(c, _)| crate::display::cell_text(wb, sheet, c)).collect()
        };
        let labels = shown(&s);
        for want in ["Nhãn hàng", "Tổng của Tiền", "Tổng cộng"] {
            assert!(labels.iter().any(|l| l == want), "{want}: {labels:?}");
        }
        s.execute("pivot.valueSettings", json!({"index": 0, "func": "average"})).unwrap();
        assert!(shown(&s).iter().any(|l| l == "Trung bình của Tiền"), "{:?}", shown(&s));
    }

    /// A forecast sheet names its columns in the workbook's language.
    #[test]
    fn a_vietnamese_forecast_sheet_has_vietnamese_headers() {
        for (locale, want) in [
            (gridcraft_core::Locale::ViVn, ["Mốc thời gian", "Giá trị", "Dự báo(Giá trị)", "Cận dưới tin cậy(Giá trị)"]),
            (gridcraft_core::Locale::EnUs, ["Timeline", "Values", "Forecast(Values)", "Lower Confidence Bound(Values)"]),
        ] {
            let mut s = Session::new();
            s.new_workbook();
            std::sync::Arc::make_mut(&mut s.doc_mut().unwrap().wb).locale = locale;
            for i in 1..=6 {
                s.execute("cell.set", json!({"cell": format!("A{i}"), "input": i.to_string()})).unwrap();
                s.execute("cell.set", json!({"cell": format!("B{i}"), "input": (i * 10 + i % 2).to_string()})).unwrap();
            }
            s.execute("selection.set", json!({"range": "A1:B6"})).unwrap();
            s.execute("data.forecastSheet", json!({})).unwrap();
            let wb = &s.doc().unwrap().wb;
            let sheet = wb.sheet(wb.active_sheet()).unwrap();
            let headers: Vec<String> = (0..4).map(|col| crate::display::cell_text(wb, sheet, gridcraft_core::CellRef::new(0, col))).collect();
            assert_eq!(headers, want);
        }
    }

    /// Subtotal names its rows in the workbook's language too, and still adds the same figures.
    #[test]
    fn vietnamese_subtotals_are_labelled_in_vietnamese() {
        for (locale, want) in
            [(gridcraft_core::Locale::ViVn, ["Tổng của An", "Tổng cộng"]), (gridcraft_core::Locale::EnUs, ["An Total", "Grand Total"])]
        {
            let mut s = Session::new();
            s.new_workbook();
            std::sync::Arc::make_mut(&mut s.doc_mut().unwrap().wb).locale = locale;
            for (cell, input) in [("A1", "Tên"), ("B1", "Tiền"), ("A2", "An"), ("B2", "10"), ("A3", "An"), ("B3", "30")] {
                s.execute("cell.set", json!({"cell": cell, "input": input})).unwrap();
            }
            s.execute("data.subtotal", json!({"range": "A1:B3"})).unwrap();
            let wb = &s.doc().unwrap().wb;
            let sheet = wb.sheet(0).unwrap();
            let at = |a: &str| crate::display::cell_text(wb, sheet, gridcraft_core::CellRef::parse(a).unwrap());
            assert_eq!([at("A4"), at("A5")], want.map(String::from));
            assert_eq!([at("B4"), at("B5")], ["40", "40"].map(String::from));
        }
    }
}
