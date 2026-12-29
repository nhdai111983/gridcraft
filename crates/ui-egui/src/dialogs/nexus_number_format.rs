//! NexusOffice: Format Cells › Number. A number, an amount of money and a percentage are set by
//! their decimals, thousands separator, currency and negative numbers, with the cell's value as
//! the sample. Format codes are shown and typed under Custom only.

use gridcraft_engine::core::{Locale, Value};
use gridcraft_engine::display;
use serde_json::{Value as Json, json};

use super::{Dialog, SheetApp, theme};
use crate::nexus_form as form;
use crate::nexus_i18n::t;
use crate::nexus_region::{CATEGORIES, CodeEdit, category_code, show as spelled};
use crate::theme::Tokens;

/// Height of the list of number format codes: some nine rows, the last one cut to show there is more.
const CODES_H: f32 = 240.0;
/// The category of a code that no other category's choices make.
const CUSTOM: &str = "Custom";
const MOST_PLACES: usize = 30;

const CODES: [&str; 16] = [
    "0",
    "0.00",
    "#,##0",
    "#,##0.00",
    "#,##0;[Red]-#,##0",
    "0%",
    "0.00%",
    "0.00E+00",
    "# ?/?",
    "m/d/yyyy",
    "d-mmm-yy",
    "mmmm d, yyyy",
    "h:mm AM/PM",
    "h:mm:ss",
    "[h]:mm:ss",
    "@",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Number,
    Currency,
    Accounting,
    Percentage,
}

impl Kind {
    const ALL: [Kind; 4] = [Kind::Number, Kind::Currency, Kind::Accounting, Kind::Percentage];

    fn name(self) -> &'static str {
        match self {
            Kind::Number => "Number",
            Kind::Currency => "Currency",
            Kind::Accounting => "Accounting",
            Kind::Percentage => "Percentage",
        }
    }

    fn is_money(self) -> bool {
        matches!(self, Kind::Currency | Kind::Accounting)
    }
}

/// How a number below zero is written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Negative {
    Minus,
    RedMinus,
    Parentheses,
    RedParentheses,
}

impl Negative {
    const ALL: [Negative; 4] = [Negative::Minus, Negative::RedMinus, Negative::Parentheses, Negative::RedParentheses];

    fn red(self) -> bool {
        matches!(self, Negative::RedMinus | Negative::RedParentheses)
    }
}

/// A currency's sign, and what stands before and after the digits for it.
struct Currency {
    sign: &'static str,
    before: &'static str,
    after: &'static str,
}

/// The first one is no sign at all.
const CURRENCIES: [Currency; 4] = [
    Currency { sign: "", before: "", after: "" },
    Currency { sign: "₫", before: "", after: " [$₫-42A]" },
    Currency { sign: "$", before: "\"$\"", after: "" },
    Currency { sign: "€", before: "", after: " [$€-407]" },
];
const DONG: usize = 1;
const DOLLAR: usize = 2;

/// What the person sets, and the format code it makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Choices {
    kind: Kind,
    places: usize,
    thousands: bool,
    negative: Negative,
    /// The place in [`CURRENCIES`].
    currency: usize,
}

impl Choices {
    /// What a category starts from.
    fn new(kind: Kind, region: Locale) -> Choices {
        let (currency, places) = match (kind.is_money(), region) {
            (true, Locale::ViVn) => (DONG, 0),
            (true, _) => (DOLLAR, 2),
            (false, _) => (0, 2),
        };
        Choices { kind, places, thousands: false, negative: Negative::Minus, currency }
    }

    fn code(&self) -> String {
        let point = if self.places == 0 { String::new() } else { format!(".{}", "0".repeat(self.places)) };
        let (before, after) = CURRENCIES.get(self.currency).map_or(("", ""), |c| (c.before, c.after));
        match self.kind {
            Kind::Percentage => format!("0{point}%"),
            Kind::Accounting => {
                // The sign and the digits keep to the two sides of the cell; zero is a dash.
                let blank = "?".repeat(self.places);
                format!("_({before}* #,##0{point}{after}_);_({before}* \\(#,##0{point}{after}\\);_({before}* \"-\"{blank}{after}_);_(@_)")
            }
            Kind::Number | Kind::Currency => {
                let digits = if self.thousands || self.kind == Kind::Currency { "#,##0" } else { "0" };
                let base = format!("{before}{digits}{point}{after}");
                match self.negative {
                    Negative::Minus => base,
                    Negative::RedMinus => format!("{base};[Red]-{base}"),
                    Negative::Parentheses => format!("{base}_);({base})"),
                    Negative::RedParentheses => format!("{base}_);[Red]({base})"),
                }
            }
        }
    }

    /// The choices that make `code`, or `None` when no choices do.
    fn read(code: &str) -> Option<Choices> {
        // `$` stands for itself, quoted or not.
        let plain = |code: &str| code.replace("\"$\"", "$");
        let code = plain(code);
        let places = code.split_once('.').map_or(0, |(_, rest)| rest.chars().take_while(|c| *c == '0').count());
        if places > MOST_PLACES {
            return None;
        }
        Kind::ALL.into_iter().find_map(|kind| {
            [false, true].into_iter().find_map(|thousands| {
                (0..CURRENCIES.len()).find_map(|currency| {
                    let made = Negative::ALL.map(|negative| Choices { kind, places, thousands, negative, currency });
                    made.into_iter().filter(Choices::is_offered).find(|c| plain(&c.code()) == code)
                })
            })
        })
    }

    /// Whether every choice is one its category offers.
    fn is_offered(&self) -> bool {
        let signed = matches!(self.kind, Kind::Number | Kind::Currency);
        (self.kind.is_money() || self.currency == 0) && (self.kind == Kind::Number || !self.thousands) && (signed || self.negative == Negative::Minus)
    }
}

/// The category `code` belongs to.
fn category(code: &str) -> &'static str {
    if let Some(choices) = Choices::read(code) {
        return choices.kind.name();
    }
    CATEGORIES.into_iter().find(|name| category_code(Locale::EnUs, name) == code).unwrap_or(CUSTOM)
}

/// Draws the Number tab and returns the code chosen in it.
pub(super) fn show(app: &SheetApp, ui: &mut egui::Ui, d: &mut Dialog, code: &str, value: &Value) -> String {
    let region = app.ui.regional_format();
    // Codes are shown and typed in the regional format (`#.##0,00`, `dd/mm/yyyy`) and stored
    // en-US (`nexus_region::CodeEdit`, kept across frames in the dialog's values).
    let mut code = CodeEdit::new(code, region);
    let kept = |key: &str| d.values.get(key).and_then(Json::as_str);
    if let (Some(shown), Some(stored)) = (kept("codeShown"), kept("codeStored"))
        && stored == code.stored
    {
        code.shown = shown.to_string();
    }
    let chosen = kept("numberCategory").and_then(|name| CATEGORIES.into_iter().chain([CUSTOM]).find(|c| *c == name));
    let mut current = chosen.unwrap_or_else(|| category(&code.stored));
    ui.columns(2, |cols| {
        let [left, right] = cols else { return };
        categories(left, &mut current, &mut code, region);
        sample(app, right, &code.stored, value);
        if current == CUSTOM {
            custom(right, &mut code, region);
        } else if let Some(kind) = Kind::ALL.into_iter().find(|kind| kind.name() == current) {
            // An amount without a sign has a number's code: it is still an amount here.
            let read = Choices::read(&code.stored).map(|c| Choices { kind, thousands: c.thousands && kind == Kind::Number, ..c });
            let mut choices = read.unwrap_or(Choices::new(kind, region));
            let was = choices;
            number(app, right, &mut choices, value);
            if choices != was {
                code.pick(&choices.code(), region);
            }
        }
    });
    d.values.insert("numberCategory".into(), json!(current));
    d.values.insert("codeStored".into(), json!(code.stored));
    d.values.insert("codeShown".into(), json!(code.shown));
    code.stored
}

fn categories(ui: &mut egui::Ui, current: &mut &'static str, code: &mut CodeEdit, region: Locale) {
    ui.label(egui::RichText::new(t(ui, "Category:")).strong());
    // As tall as the sample, the code field, its label and the list beside it.
    let height = CODES_H + 24.0 + form::ROW_H + ui.text_style_height(&egui::TextStyle::Body) + 3.0 * ui.spacing().item_spacing.y;
    form::list(ui, "categories", height, |ui| {
        for name in CATEGORIES.into_iter().chain([CUSTOM]) {
            let label = t(ui, name);
            if form::choice(ui, *current == name, label).clicked() && name != *current {
                *current = name;
                match Kind::ALL.into_iter().find(|kind| kind.name() == name) {
                    Some(kind) => code.pick(&Choices::new(kind, region).code(), region),
                    // Custom starts from the code there is.
                    None if name == CUSTOM => {}
                    None => code.pick(category_code(region, name), region),
                }
            }
        }
    });
}

/// The active cell's value in the format.
fn sample(app: &SheetApp, ui: &mut egui::Ui, code: &str, value: &Value) {
    ui.label(egui::RichText::new(t(ui, "Sample")).strong());
    let text = app.session.active().map(|doc| display::value_text_as(&doc.wb, value, code)).unwrap_or_default();
    // As tall with nothing to show, so what is under it stays in place.
    ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_height(24.0);
        ui.add(egui::Label::new(egui::RichText::new(text.trim()).font(theme::ui_font(15.0))).truncate());
    });
}

/// Custom: a code to type, and some to pick.
fn custom(ui: &mut egui::Ui, code: &mut CodeEdit, region: Locale) {
    let label = ui.label(t(ui, "Type (custom format code):"));
    if ui.add(form::line(&mut code.shown)).labelled_by(label.id).changed() {
        code.edited(region);
    }
    form::list(ui, "codes", CODES_H, |ui| {
        for c in CODES {
            if form::choice(ui, code.stored == c, &spelled(c, region)).clicked() {
                code.pick(c, region);
            }
        }
    });
}

/// The choices of a number, an amount or a percentage.
fn number(app: &SheetApp, ui: &mut egui::Ui, choices: &mut Choices, value: &Value) {
    let labels = [t(ui, "Decimal places:"), t(ui, "Currency symbol:")];
    let width = form::label_width(ui, if choices.kind.is_money() { &labels } else { &labels[..1] });
    form::row(ui, width, labels[0], |ui, label| {
        ui.add(egui::DragValue::new(&mut choices.places).range(0..=MOST_PLACES).speed(0.05).update_while_editing(true)).labelled_by(label.id);
    });
    if choices.kind.is_money() {
        form::row(ui, width, labels[1], |ui, label| currency(ui, label.id, &mut choices.currency));
    }
    if choices.kind == Kind::Number {
        ui.checkbox(&mut choices.thousands, t(ui, "Use a thousands separator"));
    }
    if matches!(choices.kind, Kind::Number | Kind::Currency) {
        ui.label(t(ui, "Negative numbers:"));
        negatives(app, ui, choices, value);
    }
}

fn currency(ui: &mut egui::Ui, label: egui::Id, currency: &mut usize) {
    let none = t(ui, "None");
    let name = |i: usize| CURRENCIES.get(i).map(|c| c.sign).filter(|sign| !sign.is_empty()).unwrap_or(none);
    craft_ui::ComboBox::from_id_salt("nexus_currency")
        .icon(crate::nexus_combo::chevron)
        .selected_text(name(*currency))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            // No sign comes last.
            for i in (1..CURRENCIES.len()).chain([0]) {
                if ui.selectable_label(*currency == i, name(i)).clicked() {
                    *currency = i;
                }
            }
        })
        .response
        .labelled_by(label);
}

/// The ways to write a negative number, each on the cell's own number.
fn negatives(app: &SheetApp, ui: &mut egui::Ui, choices: &mut Choices, value: &Value) {
    let Some(doc) = app.session.active() else { return };
    let number = value.as_f64().filter(|n| *n != 0.0).map_or(-1234.5, |n| -n.abs());
    let danger = Tokens::get(ui.ctx()).danger;
    form::list(ui, "negatives", 4.0 * form::ROW_H, |ui| {
        for negative in Negative::ALL {
            let code = Choices { negative, ..*choices }.code();
            let text = display::value_text_as(&doc.wb, &Value::Number(number), &code).trim().to_owned();
            let text = egui::RichText::new(text);
            let on = choices.negative == negative;
            // Red is said as well as shown.
            let row = if negative.red() {
                egui::Button::selectable(on, text.color(danger)).right_text(egui::RichText::new(t(ui, "Red")).small())
            } else {
                egui::Button::selectable(on, text).right_text(())
            };
            if ui.add(row.min_size(egui::vec2(ui.available_width(), form::ROW_H))).clicked() {
                choices.negative = negative;
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Opened on a format it made, the tab shows the same choices.
    #[test]
    fn choices_read_back_from_the_code_they_make() {
        for kind in Kind::ALL {
            for places in [0, 2, 5] {
                for currency in 0..CURRENCIES.len() {
                    for (negative, thousands) in Negative::ALL.into_iter().flat_map(|n| [(n, false), (n, true)]) {
                        let made = Choices { kind, places, thousands, negative, currency };
                        if !made.is_offered() {
                            continue;
                        }
                        let read = Choices::read(&made.code());
                        assert_eq!(read.map(|c| c.code()), Some(made.code()), "{made:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn the_ribbons_formats_belong_to_their_categories() {
        for name in CATEGORIES {
            for region in Locale::ALL {
                assert_eq!(category(category_code(region, name)), name, "{region:?}");
            }
        }
        assert_eq!(category("$#,##0"), "Currency", "an unquoted dollar");
        for code in ["0.0##", "[>5]0;0", "\"x\"0", "0.0E+00", "", ";;;"] {
            assert_eq!(category(code), CUSTOM, "{code}");
        }
    }
}
