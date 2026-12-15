//! NexusOffice: Insert › Illustrations › Screenshot, as a screen clipping (`insert.screenshot`).
//!
//! The operating system's own clipping tool takes the picture and puts it on the clipboard
//! (Windows: the Snipping Tool's screen clip; macOS: `screencapture`; Linux: `gnome-screenshot`
//! or `spectacle`). The workbook waits for a new picture there and inserts it at the active cell,
//! as Paste does. This window never reads the screen itself; a clipping the person cancels
//! inserts nothing, and after [`WAIT_MS`] the wait ends with a message.

use std::hash::{Hash, Hasher};

use serde_json::{Value as Json, json};

use crate::SheetApp;
use crate::clock::now_ms;

/// How long the workbook waits for the clipping, in milliseconds.
pub(crate) const WAIT_MS: f64 = 120_000.0;
/// How often the clipboard is looked at while waiting, in milliseconds.
const POLL_MS: f64 = 400.0;

/// A clipping being taken: when the wait ends, when to look next, and what the clipboard held
/// before (so the picture that was already there isn't taken for the clipping).
#[derive(Clone, Debug)]
pub(crate) struct Waiting {
    pub(crate) until: f64,
    pub(crate) next: f64,
    pub(crate) before: Option<u64>,
}

fn fingerprint(image: &image::RgbaImage) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (image.width(), image.height(), image.as_raw()).hash(&mut h);
    h.finish()
}

fn read_clipboard(app: &mut SheetApp) -> Option<image::RgbaImage> {
    app.services.paste_image.as_mut().and_then(|read| read())
}

/// Opens the system's clipping tool, or says why it can't.
#[cfg(not(target_arch = "wasm32"))]
fn open_clipping_tool() -> Result<(), &'static str> {
    use std::process::{Command, Stdio};
    let tries: &[(&str, &[&str])] = if cfg!(target_os = "windows") {
        &[("explorer.exe", &["ms-screenclip:"])]
    } else if cfg!(target_os = "macos") {
        &[("screencapture", &["-i", "-c"])]
    } else {
        &[("gnome-screenshot", &["-a", "-c"]), ("spectacle", &["-b", "-r", "-c"])]
    };
    for (program, args) in tries {
        if Command::new(program).args(*args).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().is_ok() {
            return Ok(());
        }
    }
    Err("No screen clipping tool was found on this computer.")
}

#[cfg(target_arch = "wasm32")]
fn open_clipping_tool() -> Result<(), &'static str> {
    Err("Screen clipping works in the desktop app.")
}

/// Starts a screen clipping: notes the clipboard, opens the system's tool and waits.
pub(crate) fn start(app: &mut SheetApp) -> Result<Json, String> {
    if app.services.paste_image.is_none() {
        return Err(app.ui.language.tr("Screen clipping works in the desktop app.").to_string());
    }
    let before = read_clipboard(app).as_ref().map(fingerprint);
    open_clipping_tool().map_err(|e| app.ui.language.tr(e).to_string())?;
    let now = now_ms();
    app.screen_clip = Some(Waiting { until: now + WAIT_MS, next: now + POLL_MS, before });
    crate::nexus_announce::say(app, "Select an area of the screen; it is inserted at the active cell.");
    Ok(json!({"pending": "screenClipping"}))
}

/// While a clipping is being taken: inserts the new clipboard picture once it is there.
pub(crate) fn poll(app: &mut SheetApp, ctx: &egui::Context) {
    let Some(w) = app.screen_clip.clone() else { return };
    let now = now_ms();
    ctx.request_repaint_after(std::time::Duration::from_millis(POLL_MS as u64));
    if now < w.next {
        return;
    }
    if let Some(image) = read_clipboard(app)
        && Some(fingerprint(&image)) != w.before
    {
        app.screen_clip = None;
        app.paste_picture(image);
        crate::nexus_announce::say(app, "Screen clipping inserted");
        return;
    }
    if now > w.until {
        app.screen_clip = None;
        crate::nexus_announce::say(app, "No screen clipping was taken.");
        return;
    }
    if let Some(w) = app.screen_clip.as_mut() {
        w.next = now + POLL_MS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    fn app_with_clipboard(shade: Rc<Cell<u8>>) -> SheetApp {
        let mut s = gridcraft_engine::Session::new();
        s.new_workbook();
        let mut a = SheetApp::new(s, crate::Services::default());
        a.services.paste_image = Some(Box::new(move || Some(image::RgbaImage::from_pixel(2, 2, image::Rgba([shade.get(), 0, 0, 255])))));
        a
    }

    fn pictures(a: &SheetApp) -> usize {
        a.session.active().and_then(|d| d.wb.active()).map_or(0, |sh| sh.images.len())
    }

    /// A clipping inserts the new picture, not the one the clipboard already held, and only once.
    #[test]
    fn a_clipping_inserts_the_new_clipboard_picture() {
        let shade = Rc::new(Cell::new(10));
        let mut a = app_with_clipboard(shade.clone());
        let before = read_clipboard(&mut a).as_ref().map(fingerprint);
        a.screen_clip = Some(Waiting { until: now_ms() + WAIT_MS, next: 0.0, before });
        let ctx = egui::Context::default();
        let at_start = pictures(&a);
        poll(&mut a, &ctx);
        assert_eq!(pictures(&a), at_start, "the picture already there is not the clipping");
        assert!(a.screen_clip.is_some(), "still waiting");
        shade.set(200);
        if let Some(w) = a.screen_clip.as_mut() {
            w.next = 0.0;
        }
        poll(&mut a, &ctx);
        assert!(pictures(&a) > at_start, "the clipping is inserted");
        assert!(a.screen_clip.is_none(), "and the wait is over");
    }

    /// The wait ends, and says so, when nothing comes.
    #[test]
    fn a_clipping_that_never_comes_ends_the_wait() {
        let mut a = app_with_clipboard(Rc::new(Cell::new(10)));
        let before = read_clipboard(&mut a).as_ref().map(fingerprint);
        a.screen_clip = Some(Waiting { until: now_ms() - 1.0, next: 0.0, before });
        poll(&mut a, &egui::Context::default());
        assert!(a.screen_clip.is_none());
        assert!(a.announcement.is_some());
    }
}
