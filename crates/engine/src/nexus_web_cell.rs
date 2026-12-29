//! NexusOffice: what a cell of a web page holds, beyond the text it shows. Spreadsheet programs
//! write a cell's exact value, or that it is text, in attributes of their own; a page may say its
//! language, which is how its numbers are written.

use std::collections::{HashMap, HashSet};

use gridcraft_core::Locale;
use serde_json::Value as Json;

use crate::clip_html::{Attr, attribute, decode, find_ci, tag_end};

/// How much of a page is read for its language.
const HEAD_BYTES: usize = 64 << 10;

/// What a cell says it holds. The rest is read from its text.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Exact {
    Number(f64),
    Bool(bool),
    Text(String),
    /// Text, as it is shown: `0123` keeps its zero.
    AsShown,
}

/// What the tables of a page need to know of the page.
#[derive(Default)]
pub(crate) struct Page {
    /// Each table's end, by its start.
    pub(crate) tables: HashMap<usize, usize>,
    /// The classes whose cells are formatted as text.
    text_classes: HashSet<String>,
}

impl Page {
    pub(crate) fn new(html: &str, spans: &[(usize, usize)]) -> Page {
        Page { tables: spans.iter().copied().collect(), text_classes: text_classes(html) }
    }

    /// What the cell with the attributes `attrs` says it holds.
    pub(crate) fn exact(&self, attrs: &str) -> Option<Exact> {
        let value = |name: &str| if let Attr::Value(value) = attribute(attrs, name) { Some(value) } else { None };
        match attribute(attrs, "x:str") {
            Attr::Value(text) => return Some(Exact::Text(decode(text))),
            Attr::Bare => return Some(Exact::AsShown),
            Attr::Missing => {}
        }
        // LibreOffice writes a cell's format next to its value: `1033;0;@` is text.
        let text_format = value("sdnum").is_some_and(|format| format.trim_end().ends_with(";@"));
        let number = value("x:num").or_else(|| value("sdval").filter(|_| !text_format));
        if let Some(number) = number.and_then(|v| v.trim().parse::<f64>().ok()).filter(|n| n.is_finite()) {
            return Some(Exact::Number(number));
        }
        if let Some(exact) = value("data-sheets-value").and_then(sheets_value) {
            return Some(exact);
        }
        let by_class = || value("class").is_some_and(|names| names.split_whitespace().any(|name| self.text_classes.contains(name)));
        let is_text = text_format || value("style").is_some_and(|css| formats_text(&decode(css))) || by_class();
        is_text.then_some(Exact::AsShown)
    }
}

/// Google Sheets' value of a cell: `{"1":2,"2":"0123"}` is text, `{"1":3,"3":1500}` a number,
/// `{"1":4,"4":1}` TRUE.
fn sheets_value(attribute: &str) -> Option<Exact> {
    let value: Json = serde_json::from_str(&decode(attribute)).ok()?;
    match value.get("1")?.as_u64()? {
        2 => Some(Exact::Text(value.get("2")?.as_str()?.to_owned())),
        3 => value.get("3")?.as_f64().map(Exact::Number),
        4 => Some(Exact::Bool(value.get("4")?.as_u64()? != 0)),
        _ => None,
    }
}

/// Whether the style `css` gives cells the Text number format (`mso-number-format:"\@"`).
fn formats_text(css: &str) -> bool {
    const NAME: &str = "mso-number-format";
    let Some(rest) = find_ci(css, NAME).and_then(|at| css.get(at + NAME.len()..)) else { return false };
    let Some(format) = rest.trim_start().strip_prefix(':') else { return false };
    let format = format.split([';', '}']).next().unwrap_or_default();
    format.chars().filter(|c| !matches!(c, '"' | '\'' | '\\') && !c.is_whitespace()).eq(['@'])
}

/// The classes that the page's style sheets give the Text number format.
fn text_classes(html: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut rest = html;
    while let Some(at) = find_ci(rest, "<style") {
        rest = rest.get(at..).unwrap_or_default();
        let end = find_ci(rest, "</style").unwrap_or(rest.len());
        for rule in rest.get(..end).unwrap_or_default().split('}') {
            let Some((selectors, _)) = rule.split_once('{').filter(|(_, body)| formats_text(body)) else { continue };
            for selector in selectors.split(',') {
                let class = selector.rsplit_once('.').map(|(_, class)| class.trim());
                out.extend(class.filter(|class| !class.is_empty() && !class.contains(char::is_whitespace)).map(str::to_owned));
            }
        }
        rest = rest.get(end.max(1)..).unwrap_or_default();
    }
    out
}

/// How the page writes numbers and dates, by the language it says it is in. `None` when it says
/// none, or one whose way isn't known here.
pub(crate) fn locale(html: &str) -> Option<Locale> {
    let mut end = html.len().min(HEAD_BYTES);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    let head = html.get(..end)?;
    let tags = |name: &'static str| {
        let mut rest = head;
        std::iter::from_fn(move || {
            let after = find_ci(rest, name).and_then(|at| rest.get(at + name.len()..))?;
            rest = after;
            Some(after.get(..tag_end(after)?).unwrap_or_default())
        })
    };
    let value = |attrs, name| if let Attr::Value(value) = attribute(attrs, name) { Some(value) } else { None };
    let page = tags("<html").find_map(|attrs| value(attrs, "lang").or_else(|| value(attrs, "xml:lang")));
    let declared = || {
        let mut metas = tags("<meta");
        metas.find_map(|attrs| {
            value(attrs, "http-equiv").filter(|name| name.trim().eq_ignore_ascii_case("content-language")).and(value(attrs, "content"))
        })
    };
    let tag = page.filter(|tag| !tag.trim().is_empty()).or_else(declared)?;
    let tag = tag.split(',').next()?.trim().replace('_', "-").to_ascii_lowercase();
    match tag.as_str() {
        // `1.234,5` and the day first, as in Vietnamese. Other regions of these languages (es-MX,
        // de-CH…) write otherwise, or aren't known here.
        "vi" | "vi-vn" | "de" | "de-de" | "de-at" | "es" | "es-es" | "it" | "it-it" | "pt" | "pt-pt" | "pt-br" | "nl" | "nl-nl" | "nl-be" | "id"
        | "id-id" | "tr" | "tr-tr" | "da" | "da-dk" | "el" | "el-gr" => Some(Locale::ViVn),
        // `1,234.5`.
        "en" | "en-us" | "en-gb" | "en-au" | "en-ca" | "en-nz" | "en-ie" | "en-sg" | "ja" | "ja-jp" | "ko" | "ko-kr" => Some(Locale::EnUs),
        _ if tag.split('-').next() == Some("zh") => Some(Locale::EnUs),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cell_says_what_it_holds() {
        let page = Page::new("<style><!-- td.xl65, .so {mso-number-format:\"\\@\";} .xl66{mso-number-format:\"0\\.00\"} --></style>", &[]);
        let exact = |attrs: &str| page.exact(attrs);
        assert_eq!(exact(r#"x:num="1500.25""#), Some(Exact::Number(1500.25)));
        assert_eq!(exact("x:num"), None, "the number is the text shown");
        assert_eq!(exact("x:str"), Some(Exact::AsShown));
        assert_eq!(exact(r#"x:str="a&amp;b""#), Some(Exact::Text("a&b".into())));
        assert_eq!(exact(r#"sdval="12" sdnum="1066;0;#.##0""#), Some(Exact::Number(12.0)));
        assert_eq!(exact(r#"sdval="12" sdnum="1066;0;@""#), Some(Exact::AsShown));
        assert_eq!(exact(r#"data-sheets-value="{&quot;1&quot;:2,&quot;2&quot;:&quot;0123&quot;}""#), Some(Exact::Text("0123".into())));
        assert_eq!(exact(r#"data-sheets-value='{"1":3,"3":1500}'"#), Some(Exact::Number(1500.0)));
        assert_eq!(exact(r#"data-sheets-value='{"1":4,"4":1}'"#), Some(Exact::Bool(true)));
        assert_eq!(exact(r#"style='mso-number-format:"\@"'"#), Some(Exact::AsShown));
        assert_eq!(exact(r"style=mso-number-format:\@;color:red"), Some(Exact::AsShown));
        assert_eq!((exact("class=xl65"), exact("class='a so'"), exact("class=xl66")), (Some(Exact::AsShown), Some(Exact::AsShown), None));
        for junk in ["", "=", "x:num=abc", "data-sheets-value={", "style=mso-number-format", "x:num=1e999"] {
            assert_eq!(exact(junk), None, "{junk}");
        }
    }

    #[test]
    fn a_page_says_its_language() {
        for (page, want) in [
            (r#"<!DOCTYPE html><html lang="en-GB">"#, Some(Locale::EnUs)),
            ("<html xmlns=x xml:lang=vi>", Some(Locale::ViVn)),
            (r#"<html><meta charset=utf-8><meta http-equiv="Content-Language" content="vi, en">"#, Some(Locale::ViVn)),
            (r#"<html lang="">"#, None),
            ("<html><p lang=en>", None),
            ("<html lang=fr>", None),
            ("<html lang=pt_BR>", Some(Locale::ViVn)),
            ("<html lang=es-MX>", None),
            ("<html lang=es-419>", None),
            ("<html lang=de-CH>", None),
            ("<html lang", None),
        ] {
            assert_eq!(locale(page), want, "{page}");
        }
    }
}
