//! NexusOffice: a chart read from a file keeps the look the file gave it.

use std::io::Read;
use std::sync::Arc;

use gridcraft_core::{CellRef, Value};
use gridcraft_model::{Chart, ChartKind, Color, LegendPos, Series, Workbook};

use crate::write_xlsx;

fn read_xlsx(bytes: &[u8]) -> Result<Workbook, crate::IoError> {
    crate::read_xlsx(bytes).map(|(wb, _)| wb)
}

fn part(xlsx: &[u8], name: &str) -> String {
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(xlsx)).unwrap();
    let mut out = String::new();
    z.by_name(name).unwrap_or_else(|_| panic!("no {name}")).read_to_string(&mut out).unwrap();
    out
}

/// `xlsx` with one part put through `f`, and parts added.
fn with(xlsx: &[u8], name: &str, f: impl Fn(String) -> String, more: &[(&str, &str)]) -> Vec<u8> {
    let z = zip::ZipArchive::new(std::io::Cursor::new(xlsx)).unwrap();
    let names: Vec<String> = z.file_names().map(|n| n.unwrap().into_owned()).collect();
    let mut all: Vec<(String, Vec<u8>)> = vec![];
    for n in names {
        let mut b = vec![];
        zip::ZipArchive::new(std::io::Cursor::new(xlsx)).unwrap().by_name(&n).unwrap().read_to_end(&mut b).unwrap();
        let b = if n == name { f(String::from_utf8(b).unwrap()).into_bytes() } else { b };
        all.push((n, b));
    }
    all.extend(more.iter().map(|(n, x)| ((*n).to_owned(), x.as_bytes().to_vec())));
    super::make_zip(&all.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect::<Vec<_>>())
}

const CHART: &str = "xl/charts/chart1.xml";
const NEWER: &str = "xl/charts/chartEx1.xml";
const STYLE: &str = "<cs:chartStyle xmlns:cs=\"http://schemas.microsoft.com/office/drawing/2012/chartStyle\" id=\"7\"/>";

fn two_series(kind: ChartKind) -> Chart {
    let of = |c: char| Series {
        name: Some(format!("Sheet1!${c}$1")),
        categories: Some("Sheet1!$A$2:$A$5".into()),
        values: format!("Sheet1!${c}$2:${c}$5"),
        ..Default::default()
    };
    Chart {
        id: 1,
        kind,
        anchor: Default::default(),
        title: Some("Thu chi".into()),
        series: vec![of('B'), of('C')],
        legend: LegendPos::Bottom,
        data_labels: false,
        data_table: None,
        gridlines: true,
        style: 1,
        hole_size: 75,
        first_slice_angle: 0,
        x_title: None,
        y_title: None,
        source: None,
        by_rows: false,
        pivot: None,
        font_sizes: Default::default(),
    }
}

/// Two series over four rows, written here.
fn book(kind: ChartKind) -> Vec<u8> {
    let mut wb = Workbook::new();
    let sheet = wb.sheet_mut(0).unwrap();
    for r in 0..5 {
        for c in 0..3 {
            let v = match (r, c) {
                (0, _) => Value::text(["", "Thu", "Chi"][c as usize]),
                (_, 0) => Value::text(format!("Quý {r}")),
                _ => Value::Number(f64::from(r * 10 + c)),
            };
            sheet.set_value(CellRef::new(r, c), v);
        }
    }
    sheet.charts.push(two_series(kind));
    write_xlsx(&wb).unwrap()
}

/// The same with a look of its own, in places a [`Chart`] doesn't hold.
fn styled() -> Vec<u8> {
    let rels = "<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId7\" Type=\"http://schemas.microsoft.com/office/2011/relationships/chartStyle\" Target=\"style9.xml\"/></Relationships>";
    let own = |x: String| {
        x.replace("D9D9D9", "11AA22")
            .replace("BFBFBF", "33BB44")
            .replacen("<a:schemeClr val=\"accent1\"/>", "<a:schemeClr val=\"accent1\"><a:lumMod val=\"60000\"/></a:schemeClr>", 1)
            .replacen("<c:gapWidth val=\"150\"/>", "<c:gapWidth val=\"42\"/>", 1)
            .replace("<a:defRPr>", "<a:defRPr i=\"1\">")
    };
    with(&book(ChartKind::ColumnClustered), CHART, own, &[("xl/charts/_rels/chart1.xml.rels", rels), ("xl/charts/style9.xml", STYLE)])
}

const OWN: [&str; 5] = ["11AA22", "33BB44", "<a:lumMod val=\"60000\"/>", "<c:gapWidth val=\"42\"/>", "<a:defRPr i=\"1\">"];

fn edit(xlsx: &[u8], f: impl FnOnce(&mut Workbook)) -> Vec<u8> {
    let mut wb = read_xlsx(xlsx).unwrap();
    f(&mut wb);
    write_xlsx(&wb).unwrap()
}

fn chart(wb: &mut Workbook) -> &mut Chart {
    &mut Arc::make_mut(&mut wb.sheets[0]).charts[0]
}

#[test]
fn a_chart_that_was_not_edited_goes_back_as_it_was() {
    let src = styled();
    let out = edit(&src, |wb| {
        wb.sheet_mut(0).unwrap().set_value(CellRef::new(9, 9), Value::Number(1.0));
        chart(wb).anchor.cell = CellRef::new(20, 3);
    });
    assert_eq!(part(&out, CHART), part(&src, CHART));
    let rels = part(&out, "xl/charts/_rels/chart1.xml.rels");
    assert!(rels.contains("Id=\"rId7\""), "{rels}");
    assert_eq!(part(&out, "xl/charts/style1.xml"), STYLE);
    assert!(part(&out, "[Content_Types].xml").contains("application/vnd.ms-office.chartstyle+xml"));
}

/// The numbers of the sheet moved on: the points follow, the look stays.
#[test]
fn new_numbers_reach_a_chart_that_keeps_its_look() {
    let out = edit(&styled(), |wb| {
        wb.sheet_mut(0).unwrap().set_value(CellRef::new(1, 1), Value::Number(987.5));
        chart(wb).series[1].values = "Sheet1!$C$2:$C$4".into();
    });
    let x = part(&out, CHART);
    assert!(x.contains("<c:v>987.5</c:v>") && x.contains("$C$2:$C$4"), "{x}");
    for own in OWN {
        assert!(x.contains(own), "{own}");
    }
}

#[test]
fn an_edited_chart_keeps_the_look_of_what_is_still_there() {
    let out = edit(&styled(), |wb| {
        let ch = chart(wb);
        (ch.title, ch.legend, ch.y_title) = (Some("Khác".into()), LegendPos::Right, Some("Tỉ đồng".into()));
    });
    let x = part(&out, CHART);
    for own in OWN.into_iter().chain(["Khác", "Tỉ đồng", "<c:legendPos val=\"r\"/>"]) {
        assert!(x.contains(own), "{own}: {x}");
    }
    // A colour chosen here wins over the file's; the other series keeps its own.
    let out = edit(&styled(), |wb| chart(wb).series[0].color = Some(Color::Rgb(0xABCDEF)));
    let x = part(&out, CHART);
    assert!(x.contains("ABCDEF") && !x.contains(OWN[2]) && x.contains(OWN[0]), "{x}");
    // Another kind of chart: the axes keep their look, and the file reads back.
    let out = edit(&styled(), |wb| chart(wb).kind = ChartKind::LineMarkers);
    assert!(part(&out, CHART).contains(OWN[1]));
    assert_eq!(chart(&mut read_xlsx(&out).unwrap()).kind, ChartKind::LineMarkers);
}

/// What points at a part that isn't kept is left out, so that no relationship leads nowhere.
#[test]
fn links_to_parts_that_are_not_kept_go() {
    let src =
        with(&styled(), CHART, |x| x.replace("</c:chartSpace>", "<c:externalData r:id=\"rId9\"/><c:userShapes r:id=\"rId8\"/></c:chartSpace>"), &[]);
    let x = part(&edit(&src, |_| {}), CHART);
    assert!(!x.contains("rId9") && !x.contains("rId8") && x.contains(OWN[0]), "{x}");
}

#[test]
fn a_newer_chart_keeps_its_look_and_finds_its_data() {
    for kind in [ChartKind::Waterfall, ChartKind::Treemap, ChartKind::BoxWhisker] {
        let own = |x: String| {
            let x = x.replacen("<a:solidFill>", "<a:solidFill><!-- own -->", 1);
            x.replacen("</cx:series>", "<cx:axisId val=\"1\"/></cx:series>", 1)
        };
        let src = with(&book(kind), NEWER, own, &[]);
        let before = chart(&mut read_xlsx(&src).unwrap()).clone();
        let out = edit(&src, |wb| wb.sheet_mut(0).unwrap().charts[0].anchor.cell = CellRef::new(30, 1));
        assert!(part(&out, NEWER).contains("<cx:axisId val=\"1\"/>"), "{kind:?}");
        let after = chart(&mut read_xlsx(&out).unwrap()).clone();
        assert_eq!((after.kind, &after.series), (before.kind, &before.series));
        assert!(after.series.iter().all(|s| s.values.starts_with("Sheet1!")), "{:?}", after.series);
    }
}

#[test]
fn the_newer_kinds_say_what_is_drawn() {
    let x = part(&book(ChartKind::Treemap), NEWER);
    assert!(x.contains("categoryName=\"1\" value=\"0\""), "{x}");
    assert!(!chart(&mut read_xlsx(&book(ChartKind::Treemap)).unwrap()).data_labels, "names are no values");
    let x = part(&book(ChartKind::BoxWhisker), NEWER);
    let of = |s: &str, tag: &str| s.split(tag).nth(1).unwrap().split("</a:solidFill>").next().unwrap().to_owned();
    let series = x.split("<cx:series").nth(1).unwrap();
    assert_ne!(of(series, "<cx:spPr><a:solidFill>"), of(series, "<a:ln w=\"15875\"><a:solidFill>"), "the median shows on the box");
    // A waterfall's points are coloured by what they do, and its legend from the same colours.
    let out = book(ChartKind::Waterfall);
    let colors = part(&out, "xl/charts/colors1.xml");
    let x = part(&out, NEWER);
    let up = of(x.split("<cx:dataPt").nth(1).unwrap(), "<a:solidFill>");
    assert!(colors.contains(&up), "{colors}");
}
