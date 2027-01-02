//! NexusOffice: a print job apart from its session, so that the page shown before printing is built by
//! the code that prints, on a thread of its own when the host has threads.

use std::sync::{Arc, Weak};

use gridcraft_model::Workbook;
use serde_json::Value as Json;

use super::{PrintOptions, RenderedPdf, layouts, render_pdf};
use crate::{DocState, Result, Session, Trust};

/// What one PDF is made from.
#[derive(Clone)]
pub struct PrintJob {
    wb: Arc<Workbook>,
    title: String,
    path: String,
    /// The parameters of `file.print`.
    params: Json,
    /// Page settings to print with that the workbook doesn't have yet (`pageLayout.pageSetup`).
    setup: Option<Json>,
}

/// Which job something was made for. It keeps no workbook alive, and the workbook it is about can't be
/// mistaken for a later one: an edited workbook is at another address as long as this exists.
pub struct JobId {
    wb: Weak<Workbook>,
    title: String,
    path: String,
    params: Json,
    setup: Option<Json>,
}

impl PrintJob {
    pub fn new(doc: &DocState, params: Json) -> Self {
        Self { wb: doc.wb.clone(), title: doc.display_title(), path: doc.path.clone().unwrap_or_default(), params, setup: None }
    }

    /// The same job with page settings not applied yet.
    #[must_use]
    pub fn with_setup(mut self, setup: Json) -> Self {
        self.setup = Some(setup);
        self
    }

    pub fn id(&self) -> JobId {
        JobId {
            wb: Arc::downgrade(&self.wb),
            title: self.title.clone(),
            path: self.path.clone(),
            params: self.params.clone(),
            setup: self.setup.clone(),
        }
    }

    /// How many cells the workbook has, a measure of the work.
    pub fn cells(&self) -> usize {
        self.wb.sheets.iter().map(|sheet| sheet.cells.len()).sum()
    }

    /// Makes the PDF, for the command `cmd`.
    pub fn run(self, cmd: &str) -> Result<RenderedPdf> {
        let opts = PrintOptions::from_params(&self.params, cmd)?;
        let wb = match self.setup {
            None => self.wb,
            Some(setup) => {
                // The command itself applies them, to a workbook nobody else sees.
                let mut session = Session::new();
                session.locale = self.wb.locale;
                session.add_document(DocState::new((*self.wb).clone(), None, self.title.clone(), Trust::FromFile));
                session.execute("pageLayout.pageSetup", setup)?;
                session.doc()?.wb.clone()
            }
        };
        render_pdf(&wb, &layouts(&wb, &opts), &self.title, &self.path)
    }
}

impl JobId {
    pub fn is(&self, job: &PrintJob) -> bool {
        std::ptr::eq(self.wb.as_ptr(), Arc::as_ptr(&job.wb))
            && self.title == job.title
            && self.path == job.path
            && self.params == job.params
            && self.setup == job.setup
    }
}
