//! NexusOffice: the look of the newer charts (`cx:chartSpace`) as they are drawn here.

use gridcraft_model::{ChartKind, Series, Workbook};

use crate::xml::El;

/// The colours of a waterfall: up, down.
pub(crate) const WATERFALL: [&str; 2] = ["<a:srgbClr val=\"3E9B5F\"/>", "<a:srgbClr val=\"D64F45\"/>"];
/// The line of a box, of its whiskers, its median and its mean.
pub(crate) const BOX_LINE: &str = "<a:ln w=\"15875\"><a:solidFill><a:srgbClr val=\"404040\"/></a:solidFill></a:ln>";
/// The `cs:dataPoint` of a chart style that paints each kind of point in a colour of the colour
/// part.
pub(crate) const PAINTED_POINT: &str = concat!(
    "<cs:dataPoint><cs:lnRef idx=\"0\"/><cs:fillRef idx=\"1\"><cs:styleClr val=\"auto\"/></cs:fillRef><cs:effectRef idx=\"0\"/>",
    "<cs:fontRef idx=\"minor\"><a:schemeClr val=\"tx1\"/></cs:fontRef>",
    "<cs:spPr><a:solidFill><a:schemeClr val=\"phClr\"/></a:solidFill></cs:spPr></cs:dataPoint>"
);

/// The last point of a waterfall when its name says it is the total, as it is drawn.
pub(crate) fn total(wb: &Workbook, si: usize, s: &Series) -> Option<usize> {
    let names = crate::chart::ref_values(wb, si, s.categories.as_deref()?)?;
    let last = names.last()?.display().to_lowercase();
    (last.contains("total") || last.starts_with("tổng")).then_some(names.len() - 1)
}

/// Whether the labels of a treemap or sunburst show its values. (Its names don't count: they are
/// always drawn.) `None` for the other kinds.
pub(crate) fn shows_values(kind: ChartKind, series: &[&El]) -> Option<bool> {
    let shows = |s: &&El| s.path(&["dataLabels", "visibility"]).is_some_and(|v| v.flag("value", false));
    matches!(kind, ChartKind::Treemap | ChartKind::Sunburst).then(|| series.iter().any(shows))
}
