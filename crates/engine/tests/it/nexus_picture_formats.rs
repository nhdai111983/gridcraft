//! NexusOffice: pictures in formats a workbook doesn't keep (`insert.picture`).

use gridcraft_engine::{Session, io};
use serde_json::json;

/// A 2×1 BMP, red then blue, 24 bits a pixel.
fn bmp(width: i32) -> Vec<u8> {
    let mut b = b"BM".to_vec();
    b.extend(62u32.to_le_bytes());
    b.extend([0; 4]);
    b.extend(54u32.to_le_bytes());
    b.extend(40u32.to_le_bytes());
    b.extend(width.to_le_bytes());
    b.extend(1i32.to_le_bytes());
    b.extend(1u16.to_le_bytes());
    b.extend(24u16.to_le_bytes());
    b.extend([0; 24]);
    // Blue, green, red; the row is padded to four bytes.
    b.extend([0, 0, 255, 255, 0, 0, 0, 0]);
    b
}

fn insert(s: &mut Session, bytes: &[u8], placement: &str) -> Result<serde_json::Value, String> {
    let params = json!({"base64": io::base64_encode(bytes), "placement": placement, "mime": "image/bmp", "at": "B2"});
    s.execute("insert.picture", params).map_err(|e| e.to_string())
}

#[test]
fn a_bmp_is_kept_as_a_png_with_its_pixels() {
    let mut s = Session::new();
    s.new_workbook();
    insert(&mut s, &bmp(2), "overCells").unwrap();
    insert(&mut s, &bmp(2), "cell").unwrap();
    let sheet = s.doc().unwrap().wb.active().unwrap();
    let floating = &sheet.images[0];
    let in_cell = sheet.cell_pictures.values().next().unwrap();
    for (data, mime) in [(&floating.data[..], &floating.mime), (&in_cell.data[..], &in_cell.mime)] {
        assert_eq!(mime, "image/png");
        let pixels = image::load_from_memory_with_format(data, image::ImageFormat::Png).unwrap().to_rgb8();
        assert_eq!((pixels.dimensions(), pixels.as_raw().as_slice()), ((2, 1), &[255, 0, 0, 0, 0, 255][..]));
    }
    // The picture has the proportions of the file, not of a stand-in.
    assert!(floating.anchor.width > floating.anchor.height);
}

#[test]
fn what_cannot_be_shown_is_refused_and_changes_nothing() {
    let gif = b"GIF89a\x01\0\x01\0\x80\0\0\0\0\0\xff\xff\xff,\0\0\0\0\x01\0\x01\0\0\x02\x02D\x01\0;".to_vec();
    let webp = b"RIFF\x1a\0\0\0WEBPVP8L\x0d\0\0\0\x2f\0\0\0\x10\x07\x10\x11\x11\x88\x88\xfe\x07\0".to_vec();
    let mut s = Session::new();
    s.new_workbook();
    for placement in ["overCells", "cell"] {
        for (bytes, says) in [(gif.clone(), "GIF"), (webp.clone(), "WebP"), (bmp(i32::MAX), "BMP"), (bmp(2)[..40].to_vec(), "BMP")] {
            let error = insert(&mut s, &bytes, placement).unwrap_err();
            assert!(error.contains(says), "{error}");
        }
    }
    let d = s.doc().unwrap();
    assert!(d.wb.active().unwrap().images.is_empty() && d.undo.is_empty());
}
