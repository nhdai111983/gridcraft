//! NexusOffice: File › Print and Page Setup show the page that prints, drawn by the host.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use gridcraft_ui_egui::i18n::Language;
use gridcraft_ui_egui::{PagePicture, SheetApp};
use serde_json::{Value as Json, json};

type Harness = egui_kittest::Harness<'static, SheetApp>;

const BUILDING: &str = "Đang dựng trang…";
const SIMPLE: &str = "Bản xem trước đơn giản, bản in có đủ viền và biểu đồ.";

/// The PDF, the page and the width.
type Asked = (Arc<Vec<u8>>, usize, u32);

/// A host that draws pages: what it was asked, and what it answers.
#[derive(Clone)]
struct Host {
    asked: Rc<RefCell<Vec<Asked>>>,
    /// How many times it says it is still drawing first.
    slow: Rc<RefCell<usize>>,
    fails: bool,
}

impl Host {
    fn new(slow: usize, fails: bool) -> Self {
        Self { asked: Rc::default(), slow: Rc::new(RefCell::new(slow)), fails }
    }

    fn answer(&self, pdf: &Arc<Vec<u8>>, page: usize, width: u32) -> PagePicture {
        self.asked.borrow_mut().push((pdf.clone(), page, width));
        let mut slow = self.slow.borrow_mut();
        if *slow > 0 {
            *slow -= 1;
            return PagePicture::Waiting;
        }
        if self.fails {
            return PagePicture::Failed;
        }
        PagePicture::Ready(Arc::new(egui::ColorImage::filled([width as usize, width as usize], egui::Color32::LIGHT_BLUE)))
    }

    fn times(&self) -> usize {
        self.asked.borrow().len()
    }
}

fn harness(host: Option<&Host>) -> Harness {
    let mut app = crate::common::app(crate::support::blank_session());
    let rows: Vec<Json> = (1..=120).map(|n| json!([format!("Nguyễn {n}"), n])).collect();
    app.run("range.setValues", json!({"range": "A1", "values": rows})).expect("cells");
    app.ui.language = Language::Vi;
    if let Some(host) = host.cloned() {
        app.services.page_picture = Some(Box::new(move |pdf, page, width| host.answer(pdf, page, width)));
    }
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1400.0, 850.0)), app, 8)
}

/// Frames until `done`, with time for the thread that makes the PDF.
fn until(h: &mut Harness, what: &str, done: impl Fn(&Harness) -> bool) {
    for _ in 0..1000 {
        h.run_steps(1);
        if done(h) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("never: {what}");
}

fn print_page(h: &mut Harness) {
    h.state_mut().run("ui.backstage", json!({"page": "print"})).expect("File > Print");
}

/// What Print hands over with `params`.
fn printed(h: &mut Harness, params: Json) -> Vec<u8> {
    let pdf = h.state_mut().run("file.print", params).expect("a PDF");
    gridcraft_engine::io::base64_decode(pdf["base64"].as_str().expect("bytes")).expect("bytes")
}

fn said(h: &Harness, text: &str) -> bool {
    h.query_by_label(text).is_some()
}

#[test]
fn print_shows_the_page_it_prints_and_asks_for_it_once() {
    let host = Host::new(2, false);
    let mut h = harness(Some(&host));
    print_page(&mut h);
    until(&mut h, "three answers", |_| host.times() == 3);
    h.run_steps(20);
    assert_eq!(host.times(), 3, "twice waiting, then the picture; not once more");
    assert!(!said(&h, SIMPLE));
    let printed_now = printed(&mut h, json!({"sheets": "active"}));
    let (pdf, page, width) = host.asked.borrow()[0].clone();
    assert!(*pdf == printed_now, "the bytes that print");
    assert!(page == 0 && width > 100);
    assert!(host.asked.borrow().iter().all(|(bytes, page, w)| Arc::ptr_eq(bytes, &pdf) && *page == 0 && *w == width));
    let image = |h: &Harness, n: usize| {
        h.query_all_by_role(Role::Image).any(|i| i.accesskit_node().label().is_some_and(|l| l.starts_with(&format!("Xem trước: Trang {n} /"))))
    };
    assert!(image(&h, 1));

    h.get_by_role_and_label(Role::Button, "▶").click();
    until(&mut h, "the second page", |_| host.times() == 4);
    h.run_steps(3);
    assert!(image(&h, 2));
    let (same, page, _) = host.asked.borrow()[3].clone();
    assert!(Arc::ptr_eq(&same, &pdf) && page == 1, "another page of the same PDF");

    // Fitted on one page it is another PDF, from its first page.
    h.get_by_role_and_label(Role::CheckBox, "Vừa trang tính trong một trang").click();
    until(&mut h, "the fitted page", |_| host.times() == 5);
    let fitted = printed(&mut h, json!({"sheets": "active", "fitToPage": true}));
    let (pdf, page, _) = host.asked.borrow()[4].clone();
    assert!(*pdf == fitted && *pdf != printed_now && page == 0);
}

#[test]
fn an_edit_makes_the_page_again() {
    let host = Host::new(0, false);
    let mut h = harness(Some(&host));
    print_page(&mut h);
    until(&mut h, "the page", |_| host.times() == 1);
    h.state_mut().run("cell.set", json!({"cell": "A1", "input": "Trần"})).expect("an edit");
    until(&mut h, "the page again", |_| host.times() == 2);
    let now = printed(&mut h, json!({"sheets": "active"}));
    assert!(*host.asked.borrow()[1].0 == now);
}

#[test]
fn without_a_picture_the_simple_page_says_that_it_is_simple() {
    let host = Host::new(0, true);
    for host in [None, Some(&host)] {
        let mut h = harness(host);
        print_page(&mut h);
        until(&mut h, "the note", |h| said(h, SIMPLE));
        h.run_steps(10);
        assert!(said(&h, SIMPLE) && !said(&h, BUILDING));
    }
    assert_eq!(host.times(), 1, "a page that can't be drawn isn't asked for again");
}

#[test]
fn page_setup_shows_the_page_with_what_it_says_and_changes_nothing() {
    let host = Host::new(0, false);
    let mut h = harness(Some(&host));
    let before = h.state().session.active().map(|d| d.revision);
    h.state_mut().open_dialog("pageSetup", json!({"tab": "Page"}));
    until(&mut h, "the page", |_| host.times() == 1);
    h.run_steps(10);
    assert_eq!(host.times(), 1);
    h.get_by_role_and_label(Role::RadioButton, "Ngang").click();
    until(&mut h, "the page turned", |_| host.times() > 1);
    h.run_steps(5);
    assert_eq!(h.state().session.active().map(|d| d.revision), before, "only looked at");
    let turned = host.asked.borrow().last().expect("asked").0.clone();
    h.get_by_role_and_label(Role::Button, "   OK   ").click();
    h.run_steps(4);
    assert!(*turned == printed(&mut h, json!({"sheets": "active"})), "OK prints what was shown");
}
