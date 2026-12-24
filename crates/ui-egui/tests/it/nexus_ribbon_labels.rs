//! NexusOffice: the ribbon's Vietnamese labels are written one way: a capital on the first word
//! only (names apart), and no "…" at the end of a label on the ribbon.

use egui_kittest::kittest::Queryable as _;
use gridcraft_ui_egui::i18n::Language;

/// The tabs every workbook shows.
const TABS: &[&str] = &["Home", "Insert", "Draw", "Page Layout", "Formulas", "Data", "Review", "View", "Automate"];

/// Words that keep their capital wherever they stand: names of products, formats, functions and
/// keys, and the words Vietnamese writes with one (place and month names are not on the ribbon).
const NAMES: &[&str] =
    &["Nexus", "Sheet", "Việt", "Solver", "Python", "Excel", "Enter", "Tab", "Ctrl", "Shift", "Alt", "Esc", "Delete", "Book1", "Sheet1"];

/// A Vietnamese window on a blank workbook, `compact` for the one-row layout. The test faces lack
/// some Vietnamese letters without the optional fonts; the tests read names and places.
fn vietnamese(compact: bool) -> crate::common::Harness {
    let mut app = crate::common::app(crate::support::blank_session());
    app.ui.language = Language::Vi;
    app.wps = compact;
    crate::common::harness_with(crate::common::builder().allow_missing_glyphs().with_size(egui::vec2(1600.0, 900.0)), app, 4)
}

/// Every text painted above the grid (the ribbon, with the rows around it) on each tab, in a
/// Vietnamese window laid out the classic way and the compact way.
fn ribbon_texts() -> Vec<(String, String)> {
    let mut out = Vec::new();
    for compact in [false, true] {
        let mut h = vietnamese(compact);
        for tab in TABS {
            h.state_mut().ui.ribbon_tab = (*tab).into();
            h.run_steps(3);
            let top = h.state().grid.rect.map_or(0.0, |r| r.top());
            for shape in &h.output().shapes {
                if let egui::Shape::Text(text) = &shape.shape
                    && text.pos.y < top
                {
                    let label = text.galley.text().split_whitespace().collect::<Vec<_>>().join(" ");
                    if !label.is_empty() {
                        out.push(((*tab).to_string(), label));
                    }
                }
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

/// A word that is a name or not a word of the language: listed, all capitals (PDF, CSV, a cell
/// like A1), or holding a digit or a sign.
fn keeps_its_capital(word: &str) -> bool {
    let bare = word.trim_matches(|c: char| !c.is_alphanumeric());
    NAMES.contains(&bare) || !bare.chars().all(char::is_alphabetic) || bare.chars().all(char::is_uppercase)
}

#[test]
fn vietnamese_ribbon_labels_have_one_capital_and_no_ellipsis() {
    let texts = ribbon_texts();
    assert!(texts.len() > 150, "the ribbons were read: {} texts", texts.len());
    let mut wrong = Vec::new();
    for (tab, label) in &texts {
        if label.ends_with('…') || label.ends_with("...") {
            wrong.push(format!("{tab}: {label:?} ends with an ellipsis"));
        }
        // After a colon, a bracket or a sentence's end a new start may take a capital.
        let mut after_start = true;
        for word in label.split(' ') {
            let capital = word.chars().find(|c| c.is_alphabetic()).is_some_and(char::is_uppercase);
            if capital && !after_start && !keeps_its_capital(word) {
                wrong.push(format!("{tab}: {label:?} has a capital on {word:?}"));
            }
            after_start = word.ends_with([':', '.', '(', '›', '-', '–', '|']);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Draw offers its pens black first, then red and blue, the highlighter under the name the
/// suite's other applications give it, and the eraser last; each still draws in its own colour.
#[test]
fn pens_come_black_first_and_keep_their_colours() {
    for compact in [false, true] {
        let mut h = vietnamese(compact);
        h.state_mut().ui.ribbon_tab = "Draw".into();
        h.run_steps(3);
        let left = |h: &crate::common::Harness, label: &str| h.get_by_role_and_label(egui::accesskit::Role::Button, label).rect().left();
        let order = ["Bút đen", "Bút đỏ", "Bút xanh", "Bút tô sáng", "Tẩy"];
        for pair in order.windows(2) {
            assert!(left(&h, pair[0]) < left(&h, pair[1]), "compact {compact}: {} comes before {}", pair[0], pair[1]);
        }
        // Each pen draws in the colour its name says: (red, green, blue) of the session's ink.
        let mut ink = |label: &str| {
            h.get_by_role_and_label(egui::accesskit::Role::Button, label).click();
            h.run_steps(3);
            let hex = h.state().session.draw_color.clone();
            let channel = |at: usize| hex.get(at..at + 2).and_then(|c| u8::from_str_radix(c, 16).ok()).unwrap_or(0);
            (channel(1), channel(3), channel(5))
        };
        let (black, red, blue, highlighter) = (ink("Bút đen"), ink("Bút đỏ"), ink("Bút xanh"), ink("Bút tô sáng"));
        assert!(black.0 < 64 && black.1 < 64 && black.2 < 64, "compact {compact}: black is {black:?}");
        assert!(red.0 > red.1 && red.0 > red.2, "compact {compact}: red is {red:?}");
        assert!(blue.2 > blue.0 && blue.2 > blue.1, "compact {compact}: blue is {blue:?}");
        assert!(highlighter.0 > 128 && highlighter.1 > 128, "compact {compact}: the highlighter is light: {highlighter:?}");
    }
}
