//! NexusOffice: a chart saved to a workbook says how it looks, so that other software draws it as
//! it is drawn here.

use craft_xml::{El, Local};
use gridcraft_model::{Chart, Color};
use serde_json::json;

use super::*;

const CLASSIC: [(&str, &str); 19] = [
    ("column", ""),
    ("column", "stacked"),
    ("column", "stacked100"),
    ("bar", ""),
    ("bar", "stacked"),
    ("line", ""),
    ("line", "markers"),
    ("line", "stacked"),
    ("area", ""),
    ("area", "stacked"),
    ("pie", ""),
    ("doughnut", ""),
    ("scatter", ""),
    ("scatter", "lines"),
    ("bubble", ""),
    ("radar", ""),
    ("combo", ""),
    ("stock", ""),
    ("column", "clustered"),
];

fn book(kind: &str, sub: &str) -> Session {
    let mut s = s();
    let rows = json!([["", "Mở", "Cao", "Thấp"], ["Quý 1", 10, 14, 9], ["Quý 2", -12, 15, 11], ["Quý 3", 14, 16, 10], ["Quý 4", 11, 13, 8]]);
    s.execute("range.setValues", json!({"range": "A1", "values": rows})).unwrap();
    s.execute("insert.chart", json!({"type": kind, "subtype": sub, "range": "A1:D5", "title": "Tuần"})).unwrap();
    s
}

fn chart(s: &Session) -> Chart {
    s.doc().unwrap().wb.active().unwrap().charts[0].clone()
}

fn part(xlsx: &[u8], name: &str) -> El {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(xlsx)).unwrap();
    let mut out = vec![];
    std::io::Read::read_to_end(&mut zip.by_name(name).unwrap(), &mut out).unwrap();
    craft_xml::Options::default().parse(&out).unwrap()
}

fn saved(s: &Session) -> Vec<u8> {
    gridcraft_xlsx::write_xlsx(&s.doc().unwrap().wb).unwrap()
}

/// The colour of a fill, as the theme gives it.
fn painted(e: Option<&El>, theme: &gridcraft_model::Theme) -> Option<[u8; 3]> {
    let c = e?.child(Local("solidFill"))?.elements().next()?;
    let v = c.attr("val")?;
    match v.strip_prefix("accent").and_then(|n| n.parse::<u8>().ok()) {
        Some(n) => Color::Theme(3 + n, 0).resolve(theme),
        None => Color::from_hex(v)?.resolve(theme),
    }
}

/// Every series, and every slice of a pie or ring, has the colour it is drawn in; the gridlines and
/// the frame have a light one.
#[test]
fn a_classic_chart_is_saved_in_the_colours_it_is_drawn_in() {
    for (kind, sub) in CLASSIC {
        let s = book(kind, sub);
        let wb = &s.doc().unwrap().wb;
        let ch = chart(&s);
        let drawn = gridcraft_chart::resolve(wb, 0, &ch);
        let root = part(&saved(&s), "xl/charts/chart1.xml");
        let series: Vec<&El> = root.descendants().filter(|e| e.local() == "ser").collect();
        assert_eq!(series.len(), ch.series.len(), "{kind} {sub}");
        for (i, e) in series.iter().enumerate().filter(|_| kind != "stock") {
            let i: usize = e.child_attr(Local("idx"), "val").and_then(|v| v.parse().ok()).unwrap_or(i);
            let look = e.child(Local("spPr")).unwrap_or_else(|| panic!("{kind} {sub}: series {i}"));
            let marker = e.path(&[Local("marker"), Local("spPr")]);
            let own = [Some(look), look.child(Local("ln")), marker].into_iter().find_map(|e| painted(e, &wb.theme));
            let [r, g, b, _] = drawn.series[i].color;
            assert_eq!(own, Some([r, g, b]), "{kind} {sub}: series {i}");
        }
        if matches!(kind, "pie" | "doughnut") {
            let slices: Vec<_> = series[0].children(Local("dPt")).map(|p| painted(p.child(Local("spPr")), &wb.theme).unwrap()).collect();
            assert_eq!(slices, gridcraft_chart::legend_entries(&ch, &drawn).iter().map(|(_, [r, g, b, _], _)| [*r, *g, *b]).collect::<Vec<_>>());
        } else {
            let grid = root.find(Local("majorGridlines")).and_then(|g| g.path(&[Local("spPr"), Local("ln")]));
            assert!(painted(grid, &wb.theme).is_some_and(|c| c.iter().all(|v| *v > 0xC0)), "{kind} {sub}: light gridlines");
        }
        let frame = root.path(&[Local("spPr"), Local("ln")]);
        assert!(painted(frame, &wb.theme).is_some_and(|c| c.iter().all(|v| *v > 0xC0)), "{kind} {sub}: a light frame");
    }
}

/// Labels stand at the edge of the plot, not at the axis among the bars below zero.
#[test]
fn category_labels_stand_clear_of_negative_bars() {
    for kind in ["column", "bar", "line", "scatter"] {
        let root = part(&saved(&book(kind, "")), "xl/charts/chart1.xml");
        let axis = root.descendants().find(|e| matches!(e.local(), "catAx" | "valAx")).unwrap();
        assert_eq!(axis.child_attr(Local("tickLblPos"), "val"), Some("low"), "{kind}");
    }
}

/// Saved, opened and saved, the chart and its part stay what they were, and so does the chart after
/// a trip through the application's own colours.
#[test]
fn saving_twice_changes_nothing() {
    for (kind, sub) in CLASSIC.into_iter().chain(["waterfall", "funnel", "treemap", "sunburst", "boxWhisker", "histogram"].map(|k| (k, ""))) {
        let mut s = book(kind, sub);
        let before = chart(&s);
        let name = ["xl/charts/chart1.xml", "xl/charts/chartEx1.xml"]
            [usize::from(sub.is_empty() && matches!(kind, "waterfall" | "funnel" | "treemap" | "sunburst" | "boxWhisker" | "histogram"))];
        let first = part(&saved(&s), name);
        reopen(&mut s);
        let after = chart(&s);
        assert_eq!((&after.kind, &after.font_sizes, after.data_labels), (&before.kind, &before.font_sizes, before.data_labels), "{kind} {sub}");
        assert_eq!(
            after.series.iter().map(|s| s.color).collect::<Vec<_>>(),
            before.series.iter().map(|s| s.color).collect::<Vec<_>>(),
            "{kind} {sub}"
        );
        assert!(part(&saved(&s), name) == first, "{kind} {sub}");
    }
}

#[test]
fn a_subtype_that_is_not_there_is_refused() {
    let mut s = book("column", "");
    for (kind, sub, names) in [("histogram", "pareto", "none"), ("column", "pareto", "stacked100"), ("pareto", "", "histogram")] {
        for command in ["insert.chart", "chart.set"] {
            let e = s.execute(command, json!({"type": kind, "subtype": sub, "range": "A1:D5"})).unwrap_err().to_string();
            assert!(e.contains("pareto") && e.contains(names), "{e}");
        }
    }
    assert_eq!(s.doc().unwrap().wb.active().unwrap().charts.len(), 1);
}
