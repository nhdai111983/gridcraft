//! NexusOffice: pictures in formats a workbook doesn't keep. A BMP becomes a PNG as it is
//! inserted; a GIF or WebP, which this build has no decoder for, is refused with a sentence that
//! says so, rather than put in the workbook as a JPEG nothing can show.

use crate::cmd::bad;
use image::{ImageFormat, ImageReader, Limits};
use std::io::Cursor;

/// The largest file `insert.picture` takes.
const FILE: usize = 64 * 1024 * 1024;
/// The most memory a picture is decoded in: a small file can say it is enormous.
const DECODED: u64 = 256 * 1024 * 1024;

/// `data` as the workbook keeps it: a PNG for a BMP, and what it was for everything else.
pub(crate) fn kept(data: Vec<u8>) -> crate::Result<Vec<u8>> {
    let refuse = |why: &str| Err(bad("insert.picture", why));
    match image::guess_format(&data) {
        Ok(ImageFormat::Gif | ImageFormat::WebP) => refuse("GIF and WebP pictures can't be inserted. Save the picture as PNG or JPEG first."),
        Ok(ImageFormat::Bmp) if data.len() > FILE => refuse("image larger than 64 MB"),
        Ok(ImageFormat::Bmp) => match png(&data) {
            Some(png) => Ok(png),
            None => refuse("This BMP picture is damaged or too large to insert."),
        },
        _ => Ok(data),
    }
}

fn png(bmp: &[u8]) -> Option<Vec<u8>> {
    let mut reader = ImageReader::with_format(Cursor::new(bmp), ImageFormat::Bmp);
    let mut limits = Limits::default();
    limits.max_alloc = Some(DECODED);
    reader.limits(limits);
    let mut out = Cursor::new(Vec::new());
    reader.decode().ok()?.write_to(&mut out, ImageFormat::Png).ok()?;
    Some(out.into_inner())
}
