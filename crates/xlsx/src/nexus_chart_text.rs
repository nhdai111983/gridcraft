//! NexusOffice: the font sizes a chart part gives its text (`c:txPr`, a title's runs), read into
//! [`ChartFontSizes`] and written back. A size the file doesn't give stays `None`.

use gridcraft_model::ChartFontSizes;

use crate::xml::El;

/// Points from a `sz` attribute (hundredths of a point).
fn points(el: &El) -> Option<f32> {
    let hundredths = el.attr("sz")?.trim().parse::<f32>().ok()?;
    (hundredths.is_finite() && (100.0..=40_000.0).contains(&hundredths)).then_some(hundredths / 100.0)
}

/// The size a paragraph's text is given: its first run's, else the paragraph's default.
fn paragraph(p: &El) -> Option<f32> {
    p.kids("r").find_map(|r| r.child("rPr").and_then(points)).or_else(|| p.path(&["pPr", "defRPr"]).and_then(points))
}

/// The size `c:txPr` gives the text of `el`.
fn text_size(el: &El) -> Option<f32> {
    el.kids("txPr").flat_map(|t| t.kids("p")).find_map(paragraph)
}

fn title_size(title: &El) -> Option<f32> {
    title.path(&["tx", "rich"]).and_then(|rich| rich.kids("p").find_map(paragraph)).or_else(|| text_size(title))
}

/// The sizes in the chart part `root`, whose axes are `x` (categories) and `y` (values). What the
/// chart sets for all of its text holds for each part without a size of its own, the title apart.
pub(crate) fn read(root: Option<&El>, x: Option<&El>, y: Option<&El>) -> ChartFontSizes {
    let Some(root) = root else { return ChartFontSizes::default() };
    let all = text_size(root);
    let chart = root.child("chart");
    let groups = chart.and_then(|c| c.child("plotArea")).into_iter().flat_map(|p| p.children.iter()).filter(|g| g.name.ends_with("Chart"));
    let labels = groups.flat_map(|g| g.child("dLbls").into_iter().chain(g.kids("ser").filter_map(|s| s.child("dLbls")))).find_map(text_size);
    let axis_title = [x, y].into_iter().flatten().filter_map(|a| a.child("title")).find_map(title_size);
    // The sizes text is drawn at anyway say nothing (the writer puts them where a chart has none).
    let own = |size: Option<f32>, usual: f32| size.filter(|s| *s != usual);
    ChartFontSizes {
        title: own(chart.and_then(|c| c.child("title")).and_then(title_size), 14.0),
        axis_title: own(axis_title.or(all), 10.0),
        categories: own(x.and_then(text_size).or(all), 10.0),
        values: own(y.and_then(text_size).or(all), 10.0),
        legend: own(chart.and_then(|c| c.child("legend")).and_then(text_size).or(all), 10.0),
        labels: own(labels.or(all), 10.0),
        origin: Default::default(),
    }
}

/// `a:defRPr` with `size`, or without one.
pub(crate) fn def_rpr(size: Option<f32>) -> String {
    match size.filter(|s| s.is_finite() && *s >= 1.0) {
        Some(s) => format!("<a:defRPr sz=\"{}\"/>", (s.min(400.0) * 100.0).round() as u32),
        None => "<a:defRPr/>".into(),
    }
}

/// `c:txPr` with `size`; nothing without one.
pub(crate) fn tx_pr(size: Option<f32>) -> String {
    if size.is_none() {
        return String::new();
    }
    format!("<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr>{}</a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>", def_rpr(size))
}

#[cfg(test)]
mod tests {
    use gridcraft_model::{Chart, ChartFontSizes, Workbook};

    fn read_back(xml: &str) -> Chart {
        crate::chart::read_chart(&crate::xml::parse(xml.as_bytes()).unwrap()).unwrap()
    }

    /// A column chart with both axes, as small as a file can have it.
    fn column_chart() -> Chart {
        let axis = |tag: &str, id: u8, pos: &str| {
            format!("<c:{tag}><c:axId val=\"{id}\"/><c:axPos val=\"{pos}\"/><c:crossAx val=\"{}\"/></c:{tag}>", 3 - id)
        };
        read_back(&format!(
            "<c:chartSpace xmlns:c=\"http://schemas.openxmlformats.org/drawingml/2006/chart\"><c:chart><c:plotArea><c:barChart><c:barDir val=\"col\"/><c:ser><c:idx val=\"0\"/><c:order val=\"0\"/><c:val><c:numRef><c:f>Sheet1!$A$1:$A$3</c:f></c:numRef></c:val></c:ser><c:axId val=\"1\"/><c:axId val=\"2\"/></c:barChart>{}{}</c:plotArea><c:legend><c:legendPos val=\"b\"/></c:legend></c:chart></c:chartSpace>",
            axis("catAx", 1, "b"),
            axis("valAx", 2, "l")
        ))
    }

    /// Every size survives being written and read; a chart without sizes gets none.
    #[test]
    fn sizes_in_the_file_are_read_and_written_back() {
        let wb = Workbook::new();
        let mut chart = column_chart();
        chart.title = Some("Doanh thu".into());
        chart.x_title = Some("Quý".into());
        chart.font_sizes = ChartFontSizes {
            title: Some(18.0),
            axis_title: Some(11.0),
            categories: Some(8.0),
            values: Some(9.5),
            legend: Some(12.0),
            labels: Some(7.0),
            ..Default::default()
        };
        let xml = crate::chart::write_chart(&wb, 0, &chart, "a.xlsx");
        assert_eq!(read_back(&xml).font_sizes, chart.font_sizes, "{xml}");
        chart.font_sizes = ChartFontSizes::default();
        let xml = crate::chart::write_chart(&wb, 0, &chart, "a.xlsx");
        assert_eq!(read_back(&xml).font_sizes, ChartFontSizes::default(), "{xml}");
    }

    /// A size for the whole chart holds for the parts without their own.
    #[test]
    fn the_charts_own_size_holds_where_a_part_has_none() {
        let wb = Workbook::new();
        let mut chart = column_chart();
        chart.font_sizes.values = Some(16.0);
        let xml =
            crate::chart::write_chart(&wb, 0, &chart, "a.xlsx").replace("</c:chartSpace>", &format!("{}</c:chartSpace>", super::tx_pr(Some(8.0))));
        let sizes = read_back(&xml).font_sizes;
        assert_eq!((sizes.categories, sizes.legend, sizes.values, sizes.title), (Some(8.0), Some(8.0), Some(16.0), None));
    }
}
