//! NexusOffice: Data › From Web. The address typed in the dialog is fetched by the host (the
//! desktop's [`fetcher`]); the page then goes to the engine's `data.fromWeb` as `html`, which puts
//! one of its tables on a new sheet. The engine never goes on the network itself, and the web app
//! has no fetcher: it says so instead of pretending.

use std::sync::mpsc::{Receiver, TryRecvError};

use serde_json::{Value as Json, json};

use crate::SheetApp;

/// The host's page fetcher: the address in, the page's bytes (or why not) later on the channel.
pub type FetchPage = Box<dyn Fn(&str) -> Receiver<Result<Vec<u8>, String>>>;

/// Largest page read (bytes).
pub const MAX_PAGE: u64 = 16 * 1024 * 1024;

/// A page being fetched, and what to import from it.
pub(crate) struct Pending {
    rx: Receiver<Result<Vec<u8>, String>>,
    params: Json,
}

/// Starts fetching `url` for `data.fromWeb`.
pub(crate) fn start(app: &mut SheetApp, p: &Json) -> Result<Json, String> {
    let tr = |app: &SheetApp, s: &str| app.ui.language.tr(s).to_string();
    let url = p.get("url").and_then(Json::as_str).map(str::trim).unwrap_or_default().to_string();
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("http://") || lower.starts_with("https://")) || url.len() <= "https://".len() {
        return Err(tr(app, "Type a web address that starts with http:// or https://."));
    }
    let Some(fetch) = app.services.fetch_page.as_ref() else {
        return Err(tr(app, "Getting a page from the web needs the desktop app."));
    };
    let rx = fetch(&url);
    let mut params = p.clone();
    if let Some(m) = params.as_object_mut() {
        m.remove("url");
    }
    app.web_data = Some(Pending { rx, params });
    crate::nexus_announce::say(app, "Getting the page…");
    Ok(json!({"pending": "fromWeb", "url": url}))
}

/// While a page is being fetched: imports its table once it is in.
pub(crate) fn poll(app: &mut SheetApp, ctx: &egui::Context) {
    let Some(pending) = app.web_data.as_ref() else { return };
    let got = match pending.rx.try_recv() {
        Ok(got) => got,
        Err(TryRecvError::Empty) => {
            ctx.request_repaint_after(std::time::Duration::from_millis(200));
            return;
        }
        Err(TryRecvError::Disconnected) => Err("the download stopped".to_string()),
    };
    let Some(Pending { mut params, .. }) = app.web_data.take() else { return };
    let outcome = got.and_then(|bytes| {
        params["html"] = json!(gridcraft_xlsx::decode_text(&bytes));
        app.run("data.fromWeb", params)
    });
    match outcome {
        Ok(_) => crate::nexus_announce::say(app, "The web table is on a new sheet."),
        Err(e) => {
            let lead = app.ui.language.tr("Couldn't get data from the web:").to_string();
            let why = app.ui.language.tr(&e).to_string();
            app.message = Some((crate::nexus::APP_NAME.into(), format!("{lead} {why}")));
        }
    }
}

/// The desktop's fetcher: one page by HTTP(S) on a worker thread, with time and size limits and
/// no cookies or credentials.
#[cfg(not(target_arch = "wasm32"))]
pub fn fetcher() -> FetchPage {
    Box::new(|url: &str| {
        let (tx, rx) = std::sync::mpsc::channel();
        let url = url.to_string();
        let spawned = std::thread::Builder::new().name("from-web".into()).spawn(move || {
            let _ = tx.send(fetch(&url));
        });
        if let Err(e) = spawned {
            log::warn!("from-web worker: {e}");
        }
        rx
    })
}

#[cfg(not(target_arch = "wasm32"))]
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    use std::time::Duration;
    let tls = ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build();
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .tls_config(tls)
        .timeout_global(Some(Duration::from_secs(30)))
        .max_redirects(5)
        .http_status_as_error(true)
        .user_agent("NexusOffice Sheet")
        .build()
        .into();
    let response = agent.get(url).call().map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    response.into_body().into_reader().take(MAX_PAGE + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_PAGE {
        return Err("The page is too large to import.".into());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app() -> SheetApp {
        let mut s = gridcraft_engine::Session::new();
        s.new_workbook();
        SheetApp::new(s, crate::Services::default())
    }

    fn sheets(a: &SheetApp) -> usize {
        a.session.active().map_or(0, |d| d.wb.sheets.len())
    }

    /// The typed address is fetched by the host, and the page's table lands on a new sheet only
    /// once the page is in.
    #[test]
    fn a_fetched_page_becomes_a_new_sheet() {
        let mut a = app();
        let (tx, rx) = std::sync::mpsc::channel();
        let asked = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let log = asked.clone();
        let rx = std::cell::RefCell::new(Some(rx));
        a.services.fetch_page = Some(Box::new(move |url: &str| {
            log.borrow_mut().push(url.to_string());
            rx.borrow_mut().take().unwrap_or_else(|| std::sync::mpsc::channel().1)
        }));
        let before = sheets(&a);
        a.run("data.fromWeb", json!({"url": "https://example.com/stats"})).unwrap();
        assert_eq!(asked.borrow().as_slice(), ["https://example.com/stats"]);
        let ctx = egui::Context::default();
        poll(&mut a, &ctx);
        assert_eq!(sheets(&a), before, "nothing yet while the page is on its way");
        tx.send(Ok(b"<table><tr><th>Item</th><th>Qty</th></tr><tr><td>Pen</td><td>3</td></tr></table>".to_vec())).unwrap();
        poll(&mut a, &ctx);
        assert_eq!(sheets(&a), before + 1, "the table is on a new sheet");
        assert!(a.web_data.is_none());
    }

    /// A failed download says why and imports nothing; a bad address or no fetcher is refused.
    #[test]
    fn a_failed_page_says_why() {
        let mut a = app();
        assert!(a.run("data.fromWeb", json!({"url": "https://example.com"})).is_err(), "no fetcher: the web app");
        a.services.fetch_page = Some(Box::new(|_: &str| {
            let (tx, rx) = std::sync::mpsc::channel();
            let _ = tx.send(Err("404 Not Found".into()));
            rx
        }));
        assert!(a.run("data.fromWeb", json!({"url": "ftp://example.com"})).is_err());
        let before = sheets(&a);
        a.run("data.fromWeb", json!({"url": "https://example.com"})).unwrap();
        poll(&mut a, &egui::Context::default());
        assert_eq!(sheets(&a), before);
        assert!(a.message.as_ref().is_some_and(|(_, why)| why.contains("404")), "{:?}", a.message);
    }
}
