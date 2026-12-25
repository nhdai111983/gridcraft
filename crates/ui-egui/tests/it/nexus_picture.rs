//! NexusOffice: the selected cells as a picture.

use gridcraft_ui_egui::SheetApp;
use serde_json::json;

fn app(setup: &[(&str, serde_json::Value)]) -> SheetApp {
    let mut s = crate::support::blank_session();
    for (id, p) in setup {
        s.execute(id, p.clone()).unwrap();
    }
    crate::common::app(s)
}

fn range(a1: &str) -> gridcraft_engine::core::RangeRef {
    gridcraft_engine::core::RangeRef::parse(a1).unwrap()
}

/// How many pixels in the box are clearly darker than paper.
fn ink(picture: &image::RgbaImage, x: std::ops::Range<u32>, y: std::ops::Range<u32>) -> usize {
    y.flat_map(|y| x.clone().map(move |x| (x, y))).filter(|(x, y)| picture.get_pixel(*x, *y).0[1] < 110).count()
}

#[test]
fn the_picture_has_the_cells_size_their_fills_and_their_text() {
    let mut a = app(&[
        ("cell.set", json!({"cell": "B2", "input": "Nexus"})),
        ("cell.set", json!({"cell": "D2", "input": "outside"})),
        ("home.fillColor", json!({"range": "C3", "color": "#FF0000"})),
        ("view.zoom", json!({"percent": 150})),
    ]);
    let sheet = a.session.active().unwrap().wb.active().unwrap().clone();
    let size = |r: std::ops::Range<u32>, of: &dyn Fn(u32) -> f32| r.map(of).sum::<f32>();
    let (w, h) = (size(1..3, &|c| sheet.col_width(c)), size(1..3, &|r| sheet.row_height(r)));
    let one = a.picture_of(range("B2:C3"), 1.0).unwrap();
    assert!((one.width() as f32 - w).abs() < 1.0 && (one.height() as f32 - h).abs() < 1.0, "100% whatever the zoom: {:?}", one.dimensions());
    let two = a.picture_of(range("B2:C3"), 2.0).unwrap();
    assert!(two.width().abs_diff(one.width() * 2) <= 1 && two.height().abs_diff(one.height() * 2) <= 1);

    let (cw, rh) = ((sheet.col_width(1) * 2.0) as u32, (sheet.row_height(1) * 2.0) as u32);
    assert!(ink(&two, 0..cw, 2..rh - 2) > 40, "the text of B2 is drawn");
    let red = two.get_pixel(cw + cw / 2, rh + rh / 2).0;
    assert!(red[0] > 200 && red[1] < 60 && red[2] < 60, "C3 keeps its fill: {red:?}");
    assert_eq!(two.get_pixel(cw / 2, rh + rh / 2).0, [255; 4], "an empty cell is paper");
}

#[test]
fn a_whole_column_ends_with_its_data_and_too_large_a_selection_says_so() {
    let mut a = app(&[("cell.set", json!({"cell": "A5", "input": "1"}))]);
    let r = a.run("ui.copyPicture", json!({"range": "A:A", "scale": 1})).unwrap();
    assert!(r["height"].as_u64().unwrap() < 400, "{r}");
    let e = a.run("ui.copyPicture", json!({"range": "C:C"})).unwrap_err();
    assert!(e.contains("empty"), "{e}");
    let e = a.run("ui.copyPicture", json!({"range": "A1:ZZ5000"})).unwrap_err();
    assert!(e.contains("too large"), "{e}");
}

#[test]
fn copying_hands_the_picture_to_the_window_and_saving_writes_the_format_of_the_name() {
    let a = app(&[("cell.set", json!({"cell": "A1", "input": "1"})), ("selection.set", json!({"range": "A1:B2"}))]);
    let mut h = crate::common::harness_with(crate::common::builder().with_size(egui::vec2(1000.0, 700.0)), a, 4);
    h.state_mut().run("ui.copyPicture", json!({})).unwrap();
    let mut copied = None;
    for _ in 0..4 {
        h.step();
        copied = copied.or_else(|| {
            h.output().platform_output.commands.iter().find_map(|c| match c {
                egui::OutputCommand::CopyImage(i) => Some(i.size),
                _ => None,
            })
        });
    }
    assert!(copied.is_some_and(|[w, h]| w > h && h > 0), "{copied:?}");

    let dir = std::env::temp_dir();
    for (name, format) in [("png", image::ImageFormat::Png), ("jpg", image::ImageFormat::Jpeg)] {
        let path = dir.join(format!("nexus-picture-{}.{name}", std::process::id()));
        h.state_mut().run("ui.savePicture", json!({"path": path.to_str().unwrap(), "scale": 1})).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert_eq!(image::guess_format(&bytes).unwrap(), format);
        assert!(image::load_from_memory(&bytes).is_ok());
        std::fs::remove_file(&path).unwrap();
    }
    assert!(h.state_mut().run("ui.savePicture", json!({"path": "a.gif"})).is_err());
}

/// What the commands refuse is said in Vietnamese, never by the general sentence.
#[test]
fn refusals_have_their_own_vietnamese_text() {
    use gridcraft_ui_egui::i18n::Language;
    use gridcraft_ui_egui::nexus_errors::{UNKNOWN_ERROR, tr_error};
    let mut a = app(&[("cell.set", json!({"cell": "A1", "input": "1"})), ("home.hideRows", json!({"rows": "7:7"}))]);
    for params in [
        json!({"path": "refused.png", "range": "?"}),
        json!({"path": "refused.png", "range": "C:C"}),
        json!({"path": "refused.png", "range": "B7"}),
        json!({"path": "refused.png", "range": "A1:ZZ5000"}),
        json!({"path": "refused.png", "scale": 9}),
        // With no window to ask where, it isn't written into the folder the program runs in.
        json!({}),
        json!({"path": "a.gif"}),
        json!({"path": "no/such/folder/a.png"}),
    ] {
        let e = a.run("ui.savePicture", params.clone()).unwrap_err();
        let shown = tr_error(Language::Vi, &e);
        assert!(shown != e && shown != Language::Vi.tr(UNKNOWN_ERROR), "{params}: {e:?} => {shown:?}");
    }
}
