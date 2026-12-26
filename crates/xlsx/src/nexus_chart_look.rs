//! NexusOffice: the look of a chart as it is drawn here, written into its part: the colours of its
//! series and points, light gridlines, the axis line, grey text and a light frame. What a part
//! doesn't say, spreadsheet software makes up from its own defaults, which look different. (The
//! numbers are those of `gridcraft-chart`; a test in `gridcraft-engine` holds the two together.)

use craft_drawingml::xmlx;
use craft_xml::{El, Local, Node};
use gridcraft_model::{Chart, ChartKind, Color, LineDash, Theme, Trendline, Workbook};

const GRID: &str = "D9D9D9";
const AXIS: &str = "BFBFBF";
const TEXT: &str = "595959";
const STOCK: &str = "404040";
/// Tints of the series beyond the six accents, in thousandths.
const TINTS: [i16; 6] = [0, 400, -250, 600, -500, 200];
/// The width of a trendline, in points.
const TREND_WIDTH: f32 = 1.25;
/// Most points given a colour of their own.
const MAX_POINTS: usize = 2000;
/// A line with more points than this is drawn without markers.
const MAX_MARKED: usize = 500;

/// The colour series or point `i` is drawn in when it has none of its own.
pub(crate) fn auto_color(i: usize) -> Color {
    Color::Theme(4 + (i % 6) as u8, TINTS.get((i / 6) % TINTS.len()).copied().unwrap_or(0))
}

/// Whether a series read from a file has the colour it is drawn in anyway.
pub(crate) fn usual_color(c: &Color, i: usize, kind: ChartKind) -> bool {
    i < 6 && *c == auto_color(i) || kind == ChartKind::Stock && Color::from_hex(STOCK).as_ref() == Some(c)
}

/// The chart with the colours it is drawn in. A stock chart's lines have none.
pub(crate) fn colored(ch: &Chart) -> Chart {
    let mut ch = ch.clone();
    if ch.kind != ChartKind::Stock || !(3..=4).contains(&ch.series.len()) {
        for (i, s) in ch.series.iter_mut().enumerate() {
            s.color.get_or_insert_with(|| auto_color(i));
        }
    }
    ch
}

/// `c` as DrawingML: an accent stays one, so the chart follows the workbook's theme.
pub(crate) fn color(c: &Color, theme: &Theme) -> Option<String> {
    match c {
        Color::Theme(i @ 4..=9, 0) => Some(format!("<a:schemeClr val=\"accent{}\"/>", i - 3)),
        c => crate::drawing::srgb(c, theme),
    }
}

fn rgb(hex: &str) -> String {
    format!("<a:srgbClr val=\"{hex}\"/>")
}

fn fill(color: &str) -> String {
    format!("<a:solidFill>{color}</a:solidFill>")
}

fn ln(width: u32, color: &str) -> String {
    format!("<a:ln w=\"{width}\">{}</a:ln>", fill(color))
}

/// A piece of a chart part as a tree.
fn piece(xml: &str) -> Option<El> {
    let root = format!("<x xmlns:c=\"{}\" xmlns:a=\"{}\">{xml}</x>", craft_drawingml::ns::NS_C, craft_drawingml::ns::NS_A);
    xmlx::parse(root.as_bytes()).ok()?.elements().next().cloned()
}

fn sp_pr(inner: &str) -> Option<El> {
    piece(&format!("<c:spPr>{inner}</c:spPr>"))
}

/// The children of a series, of an axis, of a group and of the others, in the order of the schema.
/// (One list each for all kinds of series and groups: where two kinds share elements, they share
/// their order.)
pub(crate) const SERIES: &[&str] = &[
    "idx",
    "order",
    "tx",
    "spPr",
    "invertIfNegative",
    "pictureOptions",
    "marker",
    "explosion",
    "dPt",
    "dLbls",
    "trendline",
    "errBars",
    "cat",
    "val",
    "xVal",
    "yVal",
    "smooth",
    "bubbleSize",
    "bubble3D",
    "shape",
    "extLst",
];
pub(crate) const AXES: &[&str] = &[
    "axId",
    "scaling",
    "delete",
    "axPos",
    "majorGridlines",
    "minorGridlines",
    "title",
    "numFmt",
    "majorTickMark",
    "minorTickMark",
    "tickLblPos",
    "spPr",
    "txPr",
    "crossAx",
    "crosses",
    "crossesAt",
    "crossBetween",
    "auto",
    "lblAlgn",
    "lblOffset",
    "baseTimeUnit",
    "majorUnit",
    "majorTimeUnit",
    "minorUnit",
    "minorTimeUnit",
    "tickLblSkip",
    "tickMarkSkip",
    "noMultiLvlLbl",
    "dispUnits",
    "extLst",
];
pub(crate) const GROUP: &[&str] = &[
    "barDir",
    "scatterStyle",
    "radarStyle",
    "grouping",
    "varyColors",
    "ser",
    "dLbls",
    "dropLines",
    "hiLowLines",
    "upDownBars",
    "gapWidth",
    "overlap",
    "serLines",
    "bubble3D",
    "bubbleScale",
    "showNegBubbles",
    "sizeRepresents",
    "firstSliceAng",
    "holeSize",
    "marker",
    "axId",
    "extLst",
];
pub(crate) const SPACE: &[&str] = &[
    "date1904",
    "lang",
    "roundedCorners",
    "AlternateContent",
    "style",
    "clrMapOvr",
    "pivotSource",
    "protection",
    "chart",
    "spPr",
    "txPr",
    "externalData",
    "printSettings",
    "userShapes",
    "extLst",
];

fn rank(order: &[&str], name: &str) -> usize {
    order.iter().position(|o| *o == name).unwrap_or(order.len())
}

/// Puts `new` into `e` in place of its elements of that name, where the schema has them.
pub(crate) fn put(e: &mut El, order: &[&str], name: &str, new: impl IntoIterator<Item = El>) {
    e.children.retain(|n| !matches!(n, Node::El(x) if x.local() == name));
    let mine = rank(order, name);
    let at = e.children.iter().position(|n| matches!(n, Node::El(x) if rank(order, x.local()) > mine)).unwrap_or(e.children.len());
    e.children.splice(at..at, new.into_iter().map(Node::El));
}

fn set_val(e: &mut El, name: &str, v: &str) {
    if let Some(c) = e.child_mut(Local(name)) {
        c.set_attr("val", v);
    }
}

/// Dresses a chart part `xml` made for `ch` (whose series all have their colour).
pub(crate) fn dress(xml: String, ch: &Chart, wb: &Workbook) -> String {
    let Ok(mut root) = xmlx::parse(xml.as_bytes()) else { return xml };
    if dress_tree(&mut root, ch, wb).is_none() {
        return xml;
    }
    crate::nexus_chart_origin::document(&root)
}

fn dress_tree(root: &mut El, ch: &Chart, wb: &Workbook) -> Option<()> {
    let frame = format!("{}{}", fill("<a:schemeClr val=\"bg1\"/>"), ln(9525, &rgb(GRID)));
    put(root, SPACE, "spPr", sp_pr(&frame));
    let text = piece(&format!(
        "<c:txPr><a:bodyPr/><a:lstStyle/><a:p><a:pPr><a:defRPr>{}</a:defRPr></a:pPr><a:endParaRPr lang=\"en-US\"/></a:p></c:txPr>",
        fill(&rgb(TEXT))
    ));
    put(root, SPACE, "txPr", text);
    let chart = root.child_mut(Local("chart"))?;
    if let Some(t) = chart.child_mut(Local("title")) {
        title(t, 1400);
    }
    let plot = chart.child_mut(Local("plotArea"))?;
    let has = |plot: &El, name: &str| plot.child(Local(name)).is_some();
    let radar = has(plot, "radarChart");
    let values = has(plot, "scatterChart") || has(plot, "bubbleChart");
    for e in plot.elements_mut() {
        match e.local() {
            "catAx" | "valAx" => axis(e, radar, values),
            "dTable" => e.push(sp_pr(&format!("<a:noFill/>{}", ln(9525, &rgb(AXIS))))?),
            name if name.ends_with("Chart") => group(e, ch, wb),
            _ => {}
        }
    }
    plot.push(sp_pr("<a:noFill/><a:ln><a:noFill/></a:ln>")?);
    Some(())
}

/// A title in the colour, size and weight it is drawn in.
fn title(t: &mut El, size: u32) {
    let Some(rich) = t.child_mut(Local("tx")).and_then(|t| t.child_mut(Local("rich"))) else { return };
    for p in rich.elements_mut().filter(|e| e.local() == "p") {
        let Some(d) = p.child_mut(Local("pPr")).and_then(|p| p.child_mut(Local("defRPr"))) else { continue };
        if !d.has_attr("sz") {
            d.set_attr("sz", size);
        }
        d.set_attr("b", 0);
        d.children = piece(&fill(&rgb(TEXT))).map(Node::El).into_iter().collect();
    }
}

fn axis(e: &mut El, radar: bool, values: bool) {
    let hidden = e.child_attr(Local("delete"), "val") == Some("1");
    let category = e.local() == "catAx";
    if let Some(t) = e.child_mut(Local("title")) {
        title(t, 1000);
    }
    if let Some(g) = e.child_mut(Local("majorGridlines")) {
        g.children = sp_pr(&ln(9525, &rgb(GRID))).map(Node::El).into_iter().collect();
    }
    set_val(e, "majorTickMark", "none");
    if hidden {
        return;
    }
    // The labels stand at the edge of the plot, not at the axis: bars below zero don't cross them.
    // (Those of a secondary axis stand at the other edge.)
    if !radar && e.child_attr(Local("crosses"), "val") != Some("max") {
        set_val(e, "tickLblPos", "low");
    }
    let line = match (radar, category || values) {
        // The spokes.
        (true, _) => ln(9525, &rgb(GRID)),
        (false, true) => ln(9525, &rgb(AXIS)),
        (false, false) => "<a:ln><a:noFill/></a:ln>".into(),
    };
    put(e, AXES, "spPr", sp_pr(&line));
}

fn group(g: &mut El, ch: &Chart, wb: &Workbook) {
    let name = g.local().to_owned();
    let stock = name == "stockChart";
    let count = ch.series.len();
    for s in g.elements_mut().filter(|e| e.local() == "ser") {
        let Some(i) = s.child_attr(Local("idx"), "val").and_then(|v| v.parse::<usize>().ok()) else { continue };
        let own = ch.series.get(i).and_then(|s| s.color.as_ref()).and_then(|c| color(c, &wb.theme));
        if stock && count == 3 && i + 1 == count {
            // The close: a tick on the line from the low to the high.
            put(s, SERIES, "marker", marker("dash", 6, &rgb(STOCK), &ln(9525, &rgb(STOCK))));
        }
        let Some(own) = own.filter(|_| !stock) else { continue };
        trendlines(s, &own);
        let points = s.find(Local("ptCount")).and_then(|p| p.attr_u32("val")).unwrap_or(0) as usize;
        match (name.as_str(), ch.series_kind(i)) {
            ("lineChart", ChartKind::LineMarkers) => put(s, SERIES, "marker", marker("circle", 5, &own, &ln(9525, &rgb("FFFFFF")))),
            ("scatterChart", ChartKind::ScatterLines) if points <= MAX_MARKED => {
                put(s, SERIES, "marker", marker("circle", 5, &own, &ln(9525, &rgb("FFFFFF"))));
            }
            ("radarChart", _) => put(s, SERIES, "marker", piece("<c:marker><c:symbol val=\"none\"/></c:marker>")),
            ("bubbleChart", _) => {
                // The colour, seen through.
                let clear =
                    own.replacen("/>", "><a:alpha val=\"75000\"/>", 1) + if own.starts_with("<a:scheme") { "</a:schemeClr>" } else { "</a:srgbClr>" };
                put(s, SERIES, "spPr", sp_pr(&format!("{}{}", fill(&clear), ln(9525, &rgb("FFFFFF")))));
            }
            ("pieChart" | "doughnutChart", _) => {
                let n = values_of(s).min(MAX_POINTS);
                put(s, SERIES, "dPt", (0..n).filter_map(|j| slice(j, ch, wb)));
            }
            _ => {}
        }
    }
    if !stock {
        return;
    }
    if let Some(l) = g.child_mut(Local("hiLowLines")) {
        l.children = sp_pr(&ln(15875, &rgb(STOCK))).map(Node::El).into_iter().collect();
    }
    if count == 4 {
        let bar = |name: &str, c: &str| format!("<c:{name}><c:spPr>{}{}</c:spPr></c:{name}>", fill(&rgb(c)), ln(9525, &rgb(STOCK)));
        let bars = format!("<c:upDownBars><c:gapWidth val=\"100\"/>{}{}</c:upDownBars>", bar("upBars", "FFFFFF"), bar("downBars", STOCK));
        put(g, GROUP, "upDownBars", piece(&bars));
    }
}

fn marker(symbol: &str, size: u32, color: &str, line: &str) -> Option<El> {
    piece(&format!("<c:marker><c:symbol val=\"{symbol}\"/><c:size val=\"{size}\"/><c:spPr>{}{line}</c:spPr></c:marker>", fill(color)))
}

/// How many values a series has.
fn values_of(s: &El) -> usize {
    s.child(Local("val")).and_then(|v| v.find(Local("ptCount"))).and_then(|p| p.attr_u32("val")).unwrap_or(0) as usize
}

/// Slice `j` of a pie or a ring: every ring has the colours of the first series'.
fn slice(j: usize, ch: &Chart, wb: &Workbook) -> Option<El> {
    let own = if j == 0 { ch.series.first().and_then(|s| s.color) } else { None };
    let c = color(&own.unwrap_or_else(|| auto_color(j)), &wb.theme)?;
    piece(&format!("<c:dPt><c:idx val=\"{j}\"/><c:bubble3D val=\"0\"/><c:spPr>{}{}</c:spPr></c:dPt>", fill(&c), ln(19_050, &rgb("FFFFFF"))))
}

/// A trendline read from a file, without the look [`trendlines`] gives one that has none.
pub(crate) fn usual_trendline(mut t: Trendline, series: Option<&Color>, i: usize) -> Trendline {
    let color = series.copied().unwrap_or_else(|| auto_color(i));
    if t.color == Some(color) && t.width == Some(TREND_WIDTH) && t.dash == Some(LineDash::SysDash) {
        (t.color, t.width, t.dash) = (None, None, None);
    }
    t
}

/// A trendline without a look of its own is drawn dashed in its series' colour.
fn trendlines(s: &mut El, own: &str) {
    for t in s.elements_mut().filter(|e| e.local() == "trendline" && e.child(Local("spPr")).is_none()) {
        let line = format!("<a:ln w=\"{}\" cap=\"rnd\">{}<a:prstDash val=\"sysDash\"/></a:ln>", (TREND_WIDTH * 12_700.0) as u32, fill(own));
        put(t, &["name", "spPr", "trendlineType"], "spPr", sp_pr(&line));
    }
}
