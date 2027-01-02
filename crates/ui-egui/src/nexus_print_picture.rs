//! NexusOffice: the page shown before printing is the page that prints. The PDF is made by the code
//! that prints ([`PrintJob`]), and the host draws one page of it ([`crate::Services::page_picture`]).
//!
//! Neither holds a frame up: the PDF is made on a thread, and the host answers [`PagePicture::Waiting`]
//! until it has the picture. Each is asked for once, and again only when what it shows changes.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;

use egui::{ColorImage, TextureHandle, TextureOptions};
use gridcraft_engine::cmd::print::{JobId, PrintJob, RenderedPdf};

/// What the host has of a page.
pub enum PagePicture {
    /// Not drawn yet: it is asked again shortly.
    Waiting,
    Ready(Arc<ColorImage>),
    /// It can't be drawn. It isn't asked again for the same page of the same PDF.
    Failed,
}

/// Draws a page of a PDF: its bytes, the page from 0, and the width of the picture in pixels. Called on
/// the interface's thread, it must answer at once. The same `Arc` is the same PDF.
pub type DrawPage = Box<dyn FnMut(&Arc<Vec<u8>>, usize, u32) -> PagePicture>;

/// Said under a page drawn without the host's picture of it.
pub(crate) const SIMPLE: &str = "This is a simple preview. The printout has all the borders and charts.";

/// The most cells a workbook has for its PDF to be made between two frames, where there are no threads.
const MOST_CELLS_IN_A_FRAME: usize = 20_000;
const ASK_AGAIN: Duration = Duration::from_millis(50);

/// The page to show now.
pub(crate) enum Shown {
    Building,
    Picture { texture: TextureHandle, pages: usize },
    Failed,
}

type Answer = Result<RenderedPdf, String>;

enum Work {
    Idle,
    /// A thread is making the PDF. One at a time, also when what is wanted changed meanwhile.
    Thread(JobId, Receiver<Answer>),
    /// No threads here: made in the next frame, after this one has said so.
    Next(PrintJob),
}

struct Pdf {
    id: JobId,
    /// The bytes and the number of pages, unless it couldn't be made.
    made: Option<(Arc<Vec<u8>>, usize)>,
}

struct Page {
    page: usize,
    width: u32,
    /// `None` when the host couldn't draw it.
    texture: Option<TextureHandle>,
}

/// One place that shows a page.
pub(crate) struct Preview {
    work: Work,
    pdf: Option<Pdf>,
    page: Option<Page>,
    failed: bool,
}

impl Default for Preview {
    fn default() -> Self {
        Self { work: Work::Idle, pdf: None, page: None, failed: false }
    }
}

impl Preview {
    /// The page `page` (from 0) of `job`, `width` pixels wide. While it is being made the one before
    /// stays when `keep` says so.
    pub(crate) fn show(&mut self, ctx: &egui::Context, draw: &mut DrawPage, job: PrintJob, (page, width): (usize, u32), keep: bool) -> Shown {
        let shown = self.current(ctx, draw, job, page, width);
        self.failed = matches!(shown, Shown::Failed);
        if !matches!(shown, Shown::Building) {
            return shown;
        }
        ctx.request_repaint_after(ASK_AGAIN);
        let pages = self.pdf.as_ref().and_then(|pdf| pdf.made.as_ref()).map_or(1, |(_, pages)| *pages);
        match self.page.as_ref().and_then(|page| page.texture.clone()).filter(|_| keep) {
            Some(texture) => Shown::Picture { texture, pages },
            None => shown,
        }
    }

    /// Whether the last page asked for couldn't be shown.
    pub(crate) fn failed(&self) -> bool {
        self.failed
    }

    fn current(&mut self, ctx: &egui::Context, draw: &mut DrawPage, job: PrintJob, page: usize, width: u32) -> Shown {
        self.finish();
        if !self.pdf.as_ref().is_some_and(|pdf| pdf.id.is(&job)) {
            if matches!(self.work, Work::Idle) {
                self.start(ctx, job);
            }
            return Shown::Building;
        }
        let Some((bytes, pages)) = self.pdf.as_ref().and_then(|pdf| pdf.made.as_ref()).filter(|(_, pages)| page < *pages) else {
            return Shown::Failed;
        };
        if let Some(known) = self.page.as_ref().filter(|known| known.page == page && known.width == width) {
            return known.texture.clone().map_or(Shown::Failed, |texture| Shown::Picture { texture, pages: *pages });
        }
        let most = ctx.input(|i| i.max_texture_side);
        let texture = match draw(bytes, page, width) {
            PagePicture::Waiting => return Shown::Building,
            PagePicture::Ready(image) if image.size.iter().all(|side| (1..=most).contains(side)) => {
                Some(ctx.load_texture("nexus-print-page", image, TextureOptions::LINEAR))
            }
            PagePicture::Ready(_) | PagePicture::Failed => None,
        };
        let pages = *pages;
        self.page = Some(Page { page, width, texture: texture.clone() });
        texture.map_or(Shown::Failed, |texture| Shown::Picture { texture, pages })
    }

    fn start(&mut self, ctx: &egui::Context, job: PrintJob) {
        let (tx, rx) = channel();
        let (id, work, ctx) = (job.id(), job.clone(), ctx.clone());
        let started = std::thread::Builder::new().name("print-preview".into()).spawn(move || {
            let _ = tx.send(work.run("file.print").map_err(|e| e.to_string()));
            ctx.request_repaint();
        });
        self.work = if started.is_ok() { Work::Thread(id, rx) } else { Work::Next(job) };
    }

    /// Takes in the PDF once it is made.
    fn finish(&mut self) {
        let (id, answer) = match std::mem::replace(&mut self.work, Work::Idle) {
            Work::Idle => return,
            Work::Thread(id, rx) => match rx.try_recv() {
                Ok(answer) => (id, answer),
                Err(TryRecvError::Empty) => {
                    self.work = Work::Thread(id, rx);
                    return;
                }
                Err(TryRecvError::Disconnected) => (id, Err("the work stopped".to_owned())),
            },
            Work::Next(job) if job.cells() > MOST_CELLS_IN_A_FRAME => (job.id(), Err("too large to show here".to_owned())),
            Work::Next(job) => (job.id(), job.run("file.print").map_err(|e| e.to_string())),
        };
        let made = answer.inspect_err(|why| log::warn!("print preview: {why}")).ok().map(|pdf| (Arc::new(pdf.bytes), pdf.pages));
        self.pdf = Some(Pdf { id, made });
        if let Some(page) = &mut self.page {
            // Of another PDF: it may still stand in, but isn't the page asked for.
            page.width = 0;
        }
    }

    /// Lets go of the PDF and the picture. Work under way goes on, so that opening the page again and
    /// again doesn't start more of it.
    pub(crate) fn close(&mut self) {
        self.finish();
        (self.pdf, self.page, self.failed) = (None, None, false);
    }
}
