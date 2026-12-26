//! NexusOffice: writing a chart back over the part it was read from ([`ChartOrigin`]). A chart that
//! wasn't edited goes back as it was, but for its data where the sheet has moved on. An edited one
//! is written anew and keeps the look its file gave each piece that is still there: the lines,
//! fills, fonts, markers and settings that a [`Chart`] doesn't hold.

use std::sync::Arc;

use craft_drawingml::xmlx;
use craft_xml::{El, Local, Node};
use gridcraft_model::{BesideChart, Chart, ChartOrigin, ChartPart};

use crate::nexus_chart_look::{AXES, GROUP, SERIES, SPACE, put};
use crate::package::Rel;
use crate::read::Ctx;
use crate::write::{Out, Rels};

/// Largest part kept.
const MAX_PART: usize = 8 << 20;
const OFFICE: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
/// What is kept beside a chart: the last segment of the relationship type, the type and the
/// content type.
const BESIDE: [(&str, &str, &str); 4] = [
    ("chartStyle", crate::chartex::REL_STYLE, crate::chartex::CT_STYLE),
    ("chartColorStyle", crate::chartex::REL_COLORS, crate::chartex::CT_COLORS),
    ("themeOverride", "", "application/vnd.openxmlformats-officedocument.themeOverride+xml"),
    ("chartUserShapes", "", "application/vnd.openxmlformats-officedocument.drawingml.chartshapes+xml"),
];

// ---------------------------------------------------------------- reading

/// The chart part `part` as it is, with what stands beside it.
pub(crate) fn read(cx: &mut Ctx<'_>, part: &str) -> ChartOrigin {
    ChartOrigin(read_part(cx, part).map(Arc::new))
}

fn text(cx: &mut Ctx<'_>, part: &str) -> Option<String> {
    let bytes = cx.pkg.read(part).ok()??;
    if bytes.len() > MAX_PART {
        return None;
    }
    // Another encoding, or the namespaces of a strict file, can't be put into the files written here.
    let text = String::from_utf8(bytes.to_vec()).ok()?;
    (!text.contains("http://purl.oclc.org/ooxml/")).then_some(text)
}

fn read_part(cx: &mut Ctx<'_>, part: &str) -> Option<ChartPart> {
    let xml = text(cx, part)?;
    let mut beside = vec![];
    for Rel { id, kind, target, external } in cx.pkg.rels(part).unwrap_or_default().into_iter().take(64) {
        let known = BESIDE.iter().any(|(k, ..)| *k == kind);
        // One that points on would point at nothing.
        if !known || external || !cx.pkg.rels(&target).unwrap_or_default().is_empty() {
            continue;
        }
        beside.extend(text(cx, &target).map(|xml| BesideChart { id, kind, xml }));
    }
    Some(ChartPart { xml, beside })
}

// ---------------------------------------------------------------- writing

/// The part as text, with its declaration.
pub(crate) fn document(root: &El) -> String {
    let mut s = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n");
    root.write_xml(&mut s);
    s
}

/// A chart part to write and the parts beside it.
pub(crate) struct Written {
    pub xml: String,
    beside: Vec<BesideChart>,
}

/// The part for `ch`, given the one written anew: over the one it was read from, where there is
/// one.
pub(crate) fn over(ch: &Chart, made: String) -> Written {
    let new = |xml| Written { xml, beside: vec![] };
    let Some(part) = ch.font_sizes.origin.0.as_deref() else { return new(made) };
    let (Ok(mut old), Ok(gen_)) = (xmlx::parse(part.xml.as_bytes()), xmlx::parse(made.as_bytes())) else { return new(made) };
    let before = crate::xml::parse(part.xml.as_bytes()).ok();
    let newer = old.local() == "chartSpace" && old.prefix() == "cx";
    let Some(before) = before.and_then(|r| if newer { crate::chartex::read_chartex(&r) } else { crate::chart::read_chart(&r) }) else {
        return new(made);
    };
    let ids: Vec<&str> = part.beside.iter().map(|b| b.id.as_str()).collect();
    let mut changed = drop_lost(&mut old, &ids, 0);
    let beside = part.beside.clone();
    let usual = old.name == gen_.name;
    if same_but_data(&before, ch) {
        let fresh = usual.then(|| if newer { newer_data(&mut old, &gen_) } else { data(&mut old, &gen_) });
        match fresh {
            Some(Some(moved)) => {
                changed |= moved;
                return Written { xml: if changed { document(&old) } else { part.xml.clone() }, beside };
            }
            // Its elements have other prefixes: kept while its data is what it was.
            None if !newer && same_data(&before, ch) => return Written { xml: part.xml.clone(), beside },
            _ => {}
        }
    }
    if !usual {
        return new(made);
    }
    let mut now = gen_;
    graft(&mut now, &old, &before, ch, newer);
    Written { xml: document(&now), beside }
}

/// Writes the parts beside chart part `file` (number `n`) and their relationships.
pub(crate) fn write_beside(w: &Written, file: &str, n: u32, out: &mut Out) {
    if w.beside.is_empty() {
        return;
    }
    let mut list = String::new();
    for (k, b) in w.beside.iter().enumerate() {
        let Some((kind, ty, ct)) = BESIDE.iter().find(|(kind, ..)| *kind == b.kind) else { continue };
        let name = match *kind {
            "chartStyle" => format!("style{n}.xml"),
            "chartColorStyle" => format!("colors{n}.xml"),
            _ => format!("beside{n}_{k}.xml"),
        };
        out.part(&format!("xl/charts/{name}"), Some(ct), b.xml.clone().into_bytes());
        let ty = if ty.is_empty() { format!("{OFFICE}/{kind}") } else { (*ty).to_owned() };
        list.push_str(&format!("<Relationship Id=\"{}\" Type=\"{ty}\" Target=\"{name}\"/>", crate::xml::esc_attr(&b.id)));
    }
    let empty = Rels::default().xml();
    let xml = match empty.strip_suffix("</Relationships>") {
        Some(head) => format!("{head}{list}</Relationships>"),
        None => return,
    };
    out.part(&format!("xl/charts/_rels/{file}.rels"), None, xml.into_bytes());
}

impl Written {
    pub(crate) fn has(&self, kind: &str) -> bool {
        self.beside.iter().any(|b| b.kind == kind)
    }
}

/// Takes out what points at a part that isn't kept: a linked workbook, a picture.
fn drop_lost(e: &mut El, ids: &[&str], depth: usize) -> bool {
    if depth > xmlx::MAX_DEPTH {
        return false;
    }
    let lost = |x: &El| x.attrs.iter().any(|(k, v)| k.starts_with("r:") && !ids.contains(&v.as_str()));
    let before = e.children.len();
    e.children.retain(|n| !matches!(n, Node::El(x) if lost(x) || x.local() == "blipFill" && x.descendants().any(lost)));
    let mut changed = e.children.len() != before;
    for c in e.elements_mut() {
        changed |= drop_lost(c, ids, depth + 1);
    }
    changed
}

/// The chart without what a sheet's changes alone can move: its place and its references.
fn still(ch: &Chart) -> Chart {
    let mut c = ch.clone();
    (c.id, c.anchor, c.source, c.by_rows) = (0, Default::default(), None, false);
    for s in &mut c.series {
        (s.name, s.categories, s.bubble_sizes) = (None, None, None);
        s.values.clear();
    }
    c
}

fn same_but_data(a: &Chart, b: &Chart) -> bool {
    still(a) == still(b)
}

fn same_data(a: &Chart, b: &Chart) -> bool {
    a.series == b.series
}

fn plot(root: &El) -> Option<&El> {
    root.child(Local("chart"))?.child(Local("plotArea"))
}

fn plot_mut(root: &mut El) -> Option<&mut El> {
    root.child_mut(Local("chart"))?.child_mut(Local("plotArea"))
}

fn is_group(e: &El) -> bool {
    e.local().ends_with("Chart")
}

/// The series of a chart part with the name of their group, in the order the reader has them.
fn series(root: &El) -> Vec<(&str, &El)> {
    let groups = plot(root).into_iter().flat_map(El::elements).filter(|e| is_group(e));
    let mut all: Vec<(&str, &El)> = groups.flat_map(|g| g.children(Local("ser")).map(|s| (g.local(), s))).collect();
    let order = |s: &El| s.child_attr(Local("order"), "val").and_then(|v| v.parse::<u32>().ok());
    if all.iter().all(|(_, s)| order(s).is_some()) {
        all.sort_by_key(|(_, s)| order(s));
    }
    all
}

/// Brings the data of `old` up to date with `now`, the same chart written anew. Whether anything
/// had to change; `None` when the two don't match.
fn data(old: &mut El, now: &El) -> Option<bool> {
    const DATA: [&str; 6] = ["tx", "cat", "val", "xVal", "yVal", "bubbleSize"];
    let now_series = series(now);
    let order: Vec<Option<String>> = series(old).iter().map(|(_, s)| s.child_attr(Local("idx"), "val").map(str::to_owned)).collect();
    if order.len() != now_series.len() {
        return None;
    }
    let mut changed = false;
    let mut seen = 0;
    for g in plot_mut(old)?.elements_mut().filter(|e| is_group(e)) {
        for s in g.elements_mut().filter(|e| e.local() == "ser") {
            let idx = s.child_attr(Local("idx"), "val").map(str::to_owned);
            let (_, new) = now_series.get(order.iter().position(|o| *o == idx)?)?;
            seen += 1;
            for name in DATA {
                let (Some(was), Some(is)) = (s.child_mut(Local(name)), new.child(Local(name))) else { continue };
                if same_source(was, is, matches!(name, "tx" | "cat")) {
                    continue;
                }
                let code = was.find(Local("formatCode")).cloned();
                *was = is.clone();
                if let (Some(code), Some(c)) = (code, find_mut(was, "formatCode", 0)) {
                    *c = code;
                }
                changed = true;
            }
        }
    }
    let link = |r: &El| r.child(Local("pivotSource")).and_then(|p| p.child_text(Local("name"))).map(|t| t.into_owned());
    if let (Some(a), Some(b)) = (link(old), link(now))
        && a != b
    {
        old.child_mut(Local("pivotSource"))?.child_mut(Local("name"))?.children = vec![Node::Text(b)];
        changed = true;
    }
    (seen == now_series.len()).then_some(changed)
}

fn find_mut<'a>(e: &'a mut El, name: &str, depth: usize) -> Option<&'a mut El> {
    if e.local() == name {
        return Some(e);
    }
    if depth > 8 {
        return None;
    }
    e.elements_mut().find_map(|c| find_mut(c, name, depth + 1))
}

/// Whether two data elements of a series name the same cells and hold the same points. Text the
/// file keeps for a cell may be written another way here (a date, a number's format): only text
/// that no number gives counts as another.
fn same_source(was: &El, is: &El, text: bool) -> bool {
    let formula = |e: &El| e.find(Local("f")).map(|f| crate::chart::chart_ref_from_file(&f.text()).replace('$', "").to_lowercase());
    if formula(was) != formula(is) {
        return false;
    }
    let kind = |e: &El| e.elements().next().map(|e| e.local().to_owned());
    let has_points = |e: &El| e.find(Local("ptCount")).is_some();
    if formula(was).is_some() && (kind(was) != kind(is) || !has_points(is)) {
        return true;
    }
    let points = |e: &El| -> Vec<(usize, String)> {
        let of = |p: &El| Some((p.attr("idx")?.parse().ok()?, p.child_text(Local("v"))?.into_owned()));
        let mut v: Vec<_> = e.descendants().filter(|p| p.local() == "pt").filter_map(of).collect();
        if v.is_empty() {
            v.extend(e.child_text(Local("v")).map(|t| (0, t.into_owned())));
        }
        v
    };
    let (a, b) = (points(was), points(is));
    let same = |x: &str, y: &str| match (x.trim().parse::<f64>(), y.trim().parse::<f64>()) {
        (Ok(x), Ok(y)) => (x - y).abs() <= 1e-9 * x.abs().max(y.abs()),
        _ => x == y || text && y.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')),
    };
    a.len() == b.len() && a.iter().zip(&b).all(|((i, x), (j, y))| i == j && same(x, y))
}

/// [`data`] for a newer part (`cx:chartSpace`), whose formulas are names this workbook defines
/// again.
fn newer_data(old: &mut El, now: &El) -> Option<bool> {
    let region = |r: &El| -> Option<Vec<El>> {
        let all = plot(r)?.child(Local("plotAreaRegion"))?.children(Local("series"));
        Some(all.filter(|s| s.attr("layoutId") != Some("paretoLine")).cloned().collect())
    };
    let (was, is) = (region(old)?, region(now)?);
    if was.len() != is.len() {
        return None;
    }
    let id = |s: &El| s.child_attr(Local("dataId"), "val").map(str::to_owned);
    let text = |e: &El| matches!(e.attr("type"), Some("cat" | "x"));
    for (a, b) in was.iter().zip(&is) {
        let (from, to) = (id(b)?, id(a)?);
        let new = now.child(Local("chartData"))?.children(Local("data")).find(|d| d.attr("id") == Some(&*from))?;
        let mut old_data = old.child_mut(Local("chartData"))?.elements_mut().filter(|d| d.local() == "data" && d.attr("id") == Some(&*to));
        for dim in old_data.next()?.elements_mut().filter(|d| d.local().ends_with("Dim")) {
            let source = new.elements().find(|d| text(d) == text(dim) && d.local().ends_with("Dim"));
            let f = source?.child(Local("f"))?.clone();
            dim.children = vec![Node::El(f)];
        }
    }
    // The names of the series, in their order.
    let mut tx = is.iter().map(|s| s.child(Local("tx")).cloned());
    let all = plot_mut(old)?.child_mut(Local("plotAreaRegion"))?;
    for s in all.elements_mut().filter(|s| s.local() == "series" && s.attr("layoutId") != Some("paretoLine")) {
        if let (Some(was), Some(Some(now))) = (s.child_mut(Local("tx")), tx.next()) {
            *was = now;
        }
    }
    // A formula elsewhere (a title's) names what is no longer there.
    let strange = plot(old)?.elements().filter(|e| e.local() == "axis").chain(old.child(Local("chart"))?.child(Local("title")));
    let strange = strange.flat_map(El::descendants).any(|e| e.local() == "f");
    (!strange).then_some(true)
}

// ---------------------------------------------------------------- the look of an edited chart

/// Gives `e` the elements `names` of `from`, where it has them.
fn take(e: &mut El, from: &El, order: &[&str], names: &[&str]) {
    for name in names {
        let own: Vec<El> = from.children(Local(name)).cloned().collect();
        if !own.is_empty() {
            put(e, order, name, own);
        }
    }
}

const TITLE: &[&str] = &["tx", "layout", "overlay", "spPr", "txPr", "extLst"];
const LEGEND: &[&str] = &["legendPos", "legendEntry", "layout", "overlay", "spPr", "txPr", "extLst"];
const NEWER_SERIES: &[&str] = &["tx", "spPr", "valueColors", "valueColorPositions", "dataPt", "dataLabels", "dataId", "layoutPr", "axisId", "extLst"];
const NEWER_AXIS: &[&str] = &[
    "catScaling",
    "valScaling",
    "title",
    "units",
    "majorGridlines",
    "minorGridlines",
    "majorTickMarks",
    "minorTickMarks",
    "tickLabels",
    "numFmt",
    "spPr",
    "txPr",
    "extLst",
];

/// A title of the old look; the old one itself while its text is the same.
fn graft_title(e: &mut El, old: &El, order: &[&str]) {
    let words = |t: &El| t.child(Local("title")).map(El::deep_text);
    let Some(from) = old.child(Local("title")) else { return };
    if e.child(Local("title")).is_none() {
        return;
    }
    if words(e) == words(old) {
        put(e, order, "title", [from.clone()]);
        return;
    }
    let find = |t: &El, name: &str| t.find(Local(name)).cloned();
    let (props, run) = (find(from, "pPr"), from.find(Local("r")).and_then(|r| r.child(Local("rPr"))).cloned());
    let Some(t) = e.child_mut(Local("title")) else { return };
    take(t, from, TITLE, &["layout", "overlay", "spPr", "txPr"]);
    let Some(rich) = t.child_mut(Local("tx")).and_then(|t| t.child_mut(Local("rich"))) else { return };
    for p in rich.elements_mut().filter(|p| p.local() == "p") {
        if let Some(props) = &props {
            put(p, &["pPr", "r"], "pPr", [props.clone()]);
        }
        for r in p.elements_mut().filter(|r| r.local() == "r") {
            put(r, &["rPr", "t"], "rPr", run.clone());
        }
    }
}

fn graft(now: &mut El, old: &El, before: &Chart, ch: &Chart, newer: bool) {
    // What the pieces taken over may name.
    for (k, v) in old.attrs.iter().filter(|(k, _)| k.starts_with("xmlns") || k == "mc:Ignorable") {
        if !now.has_attr(k) {
            now.set_attr(k, v);
        }
    }
    let mut look = vec!["lang", "roundedCorners", "clrMapOvr", "spPr", "txPr"];
    if before.style == ch.style {
        look.extend(["AlternateContent", "style"]);
    }
    take(now, old, SPACE, &look);
    let (Some(chart), Some(old)) = (now.child_mut(Local("chart")), old.child(Local("chart"))) else { return };
    graft_title(chart, old, &["title", "autoTitleDeleted", "plotArea"]);
    if let (Some(l), Some(from)) = (chart.child_mut(Local("legend")), old.child(Local("legend"))) {
        take(l, from, LEGEND, &["spPr", "txPr"]);
        if before.legend == ch.legend {
            take(l, from, LEGEND, &["legendEntry", "layout", "overlay"]);
        }
    }
    let (Some(plot), Some(old)) = (chart.child_mut(Local("plotArea")), old.child(Local("plotArea"))) else { return };
    take(plot, old, &["spPr"], &["spPr"]);
    if newer {
        newer_plot(plot, old, before, ch);
    } else {
        axes(plot, old);
        groups(plot, old, before, ch);
    }
}

/// The axes, by their kind and place among it.
fn axes(plot: &mut El, old: &El) {
    let kind = |e: &El| match e.local() {
        "catAx" | "dateAx" => Some(true),
        "valAx" => Some(false),
        _ => None,
    };
    for category in [true, false] {
        let from: Vec<&El> = old.elements().filter(|e| kind(e) == Some(category)).collect();
        for (a, from) in plot.elements_mut().filter(|e| kind(e) == Some(category)).zip(from) {
            graft_title(a, from, AXES);
            if a.child(Local("majorGridlines")).is_some() {
                take(a, from, AXES, &["majorGridlines"]);
            }
            let look = ["scaling", "delete", "minorGridlines", "numFmt", "majorTickMark", "minorTickMark", "tickLblPos", "spPr", "txPr"];
            take(a, from, AXES, &look);
            take(a, from, AXES, if category { &["lblAlgn", "lblOffset", "noMultiLvlLbl"] } else { &["majorUnit", "minorUnit", "dispUnits"] });
        }
    }
}

/// The series of the old chart that series `i` was: the one with its values, else the one in its
/// place while there are as many.
fn was(i: usize, before: &Chart, ch: &Chart) -> Option<usize> {
    let s = ch.series.get(i)?;
    before.series.iter().position(|b| b.values == s.values).or_else(|| (before.series.len() == ch.series.len()).then_some(i))
}

fn groups(plot: &mut El, old: &El, before: &Chart, ch: &Chart) {
    // `series` looks for the plot area of a part.
    let part = El::new("x").with_child(El::new("chart").with_child(old.clone()));
    let from = series(&part);
    for g in plot.elements_mut().filter(|e| is_group(e)) {
        let kind = g.local().to_owned();
        if let Some(o) = old.elements().find(|o| o.local() == kind) {
            take(g, o, GROUP, &["varyColors", "dropLines", "hiLowLines", "upDownBars", "gapWidth", "overlap", "serLines", "bubbleScale"]);
            if before.data_labels == ch.data_labels {
                take(g, o, GROUP, &["dLbls"]);
            }
        }
        for s in g.elements_mut().filter(|e| e.local() == "ser") {
            let i = s.child_attr(Local("idx"), "val").and_then(|v| v.parse::<usize>().ok());
            let Some((i, o)) = i.and_then(|i| Some((i, was(i, before, ch)?))) else { continue };
            let (Some((old_kind, from)), Some(a), Some(b)) = (from.get(o), before.series.get(o), ch.series.get(i)) else { continue };
            if a.trendlines == b.trendlines {
                take(s, from, SERIES, &["trendline"]);
            }
            if before.data_labels == ch.data_labels {
                take(s, from, SERIES, &["dLbls"]);
            }
            if a.color == b.color && *old_kind == kind && before.series_kind(o) == ch.series_kind(i) {
                take(s, from, SERIES, &["spPr", "invertIfNegative", "pictureOptions", "marker", "explosion", "dPt", "errBars", "shape"]);
            }
        }
    }
}

fn newer_plot(plot: &mut El, old: &El, before: &Chart, ch: &Chart) {
    for (a, from) in plot.elements_mut().filter(|e| e.local() == "axis").zip(old.children(Local("axis"))) {
        graft_title(a, from, NEWER_AXIS);
        if a.child(Local("majorGridlines")).is_some() {
            take(a, from, NEWER_AXIS, &["majorGridlines"]);
        }
        take(a, from, NEWER_AXIS, &["catScaling", "valScaling", "minorGridlines", "majorTickMarks", "minorTickMarks", "numFmt", "spPr", "txPr"]);
    }
    let (Some(region), Some(old)) = (plot.child_mut(Local("plotAreaRegion")), old.child(Local("plotAreaRegion"))) else { return };
    if before.kind != ch.kind {
        return;
    }
    let from: Vec<&El> = old.children(Local("series")).filter(|s| s.attr("layoutId") != Some("paretoLine")).collect();
    for (i, s) in region.elements_mut().filter(|e| e.local() == "series").enumerate() {
        let Some(o) = was(i, before, ch) else { continue };
        let (Some(from), Some(a), Some(b)) = (from.get(o), before.series.get(o), ch.series.get(i)) else { continue };
        if before.data_labels == ch.data_labels {
            take(s, from, NEWER_SERIES, &["dataLabels"]);
        }
        if a.color == b.color {
            take(s, from, NEWER_SERIES, &["spPr", "valueColors", "valueColorPositions", "dataPt"]);
        }
        if a.quartiles == b.quartiles {
            take(s, from, NEWER_SERIES, &["layoutPr"]);
        }
    }
}
