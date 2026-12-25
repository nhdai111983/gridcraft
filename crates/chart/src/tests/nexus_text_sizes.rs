//! NexusOffice: a chart's text is as large as the file says, 10 pt (14 pt for the title) when it
//! says nothing, and labels that don't fit side by side slant or skip; they never shrink.

use super::*;

const POINT: f32 = 96.0 / 72.0;

struct Label {
    text: String,
    x: f32,
    y: f32,
    size: f32,
    rotation: f32,
    align: HAlign,
}

fn labels(prims: &[Prim]) -> Vec<Label> {
    prims
        .iter()
        .filter_map(|p| match p {
            Prim::Text { x, y, text, size, rotation, align, .. } => {
                Some(Label { text: text.clone(), x: *x, y: *y, size: *size, rotation: *rotation, align: *align })
            }
            _ => None,
        })
        .collect()
}

fn columns(categories: Vec<String>) -> (Chart, ChartData) {
    let mut c = chart(ChartKind::ColumnClustered);
    c.data_labels = false;
    c.x_title = None;
    c.y_title = None;
    let values: Vec<f64> = (1..=categories.len()).map(|v| v as f64).collect();
    (c, ChartData { categories, series: vec![series("Doanh thu", &values, [10, 20, 30, 255], ChartKind::ColumnClustered)], ..Default::default() })
}

#[test]
fn text_is_ten_points_and_the_title_fourteen_unless_the_file_says() {
    let (c, d) = columns(["Bắc", "Trung", "Nam"].map(String::from).to_vec());
    let drawn = labels(&render(&c, &d, 460.0, 270.0, &ApproxMeasure));
    for l in &drawn {
        let points = if l.text == "Quarterly Sales" { 14.0 } else { 10.0 };
        assert!((l.size - points * POINT).abs() < 0.01, "{:?} is {} pt", l.text, l.size / POINT);
    }
    assert!(["Quarterly Sales", "Doanh thu", "Nam"].iter().all(|t| drawn.iter().any(|l| l.text == *t)), "title, legend and axis are drawn");
}

/// Names far wider than their slots: all of them are drawn slanted, at the size of the others,
/// inside the chart and clear of one another.
#[test]
fn long_category_labels_slant_instead_of_shrinking() {
    let names: Vec<String> = (1..=10).map(|i| format!("Chi nhánh số {i}")).collect();
    let (c, d) = columns(names);
    let whole = d.categories.clone();
    let (w, h) = (460.0, 300.0);
    let drawn = labels(&render(&c, &d, w, h, &ApproxMeasure));
    let slanted: Vec<&Label> = drawn.iter().filter(|l| l.rotation != 0.0).collect();
    assert_eq!(slanted.len(), 10, "every category has its label");
    // The end of a name tells it from the next: none is cut.
    assert_eq!(slanted.iter().map(|l| l.text.clone()).collect::<Vec<_>>(), whole);
    for l in &slanted {
        assert!((l.rotation.abs() - std::f32::consts::FRAC_PI_4).abs() < 1e-3, "45 degrees: {}", l.rotation);
        assert!((l.size - 10.0 * POINT).abs() < 0.01, "{:?} keeps its size", l.text);
        assert_eq!(l.align, HAlign::Right, "it ends at its category");
        // Its far end, down and to the left.
        let reach = ApproxMeasure.text_width(&l.text, l.size, false) * std::f32::consts::FRAC_1_SQRT_2;
        assert!(l.x - reach >= -0.5 && l.y + reach <= h, "{:?} stays inside the chart", l.text);
    }
    for pair in slanted.windows(2) {
        assert!((pair[1].x - pair[0].x) * std::f32::consts::FRAC_1_SQRT_2 >= pair[0].size, "{:?} and {:?} don't touch", pair[0].text, pair[1].text);
    }
    // The legend stays below them.
    let legend = drawn.iter().find(|l| l.text == "Doanh thu").expect("the legend");
    assert!(slanted.iter().all(|l| l.y < legend.y));
}

/// Labels that fit stay level; short ones too many for their slots are spaced out, level still.
#[test]
fn labels_that_fit_stay_level_and_short_ones_are_spaced_out() {
    let (c, d) = columns(["Bắc", "Trung", "Nam"].map(String::from).to_vec());
    assert!(labels(&render(&c, &d, 460.0, 270.0, &ApproxMeasure)).iter().all(|l| l.rotation == 0.0));

    let (c, d) = columns((1..=60).map(|i| i.to_string()).collect());
    let drawn = labels(&render(&c, &d, 460.0, 270.0, &ApproxMeasure));
    let bottom = drawn.iter().filter(|l| l.align == HAlign::Center && l.text.parse::<u32>().is_ok()).collect::<Vec<_>>();
    assert!(bottom.len() > 3 && bottom.len() < 60, "some of the 60 are shown: {}", bottom.len());
    for pair in bottom.windows(2) {
        assert!(pair.iter().all(|l| l.rotation == 0.0));
        let wide = ApproxMeasure.text_width(&pair[1].text, pair[1].size, false);
        assert!(pair[1].x - pair[0].x > wide, "{} and {} don't touch", pair[0].text, pair[1].text);
    }
}
