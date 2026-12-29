//! What a header or footer's codes are called in its boxes: `&P` is `[Page Number]`, in the
//! interface language, and an ampersand is an ampersand.

use crate::i18n::Language;

/// The fields a box can hold: the file's code and the field's name.
const FIELDS: [(char, &str); 8] = [
    ('P', "Page Number"),
    ('N', "Number of Pages"),
    ('D', "Date"),
    ('T', "Time"),
    ('F', "File Name"),
    ('A', "Sheet Name"),
    ('Z', "File path"),
    ('G', "Picture"),
];

/// The fields with a button, in its order.
pub(super) const BUTTONS: [(char, &str); 6] =
    [('P', "Page Number"), ('N', "Number of Pages"), ('D', "Date"), ('T', "Time"), ('F', "File Name"), ('A', "Sheet Name")];

/// The name of the field `code` as a box shows it.
pub(super) fn name(code: char, lang: Language) -> String {
    let name = FIELDS.iter().find(|(c, _)| *c == code).map_or("", |(_, name)| *name);
    format!("[{}]", lang.tr(name))
}

/// A piece of a stored section.
enum Piece {
    Text(char),
    Field(char),
    /// A formatting code: `&B`, `&14`, `&"Arial,Bold"`, `&KFF0000`.
    Format(String),
}

fn pieces(section: &str) -> Vec<Piece> {
    let chars: Vec<char> = section.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        let Some(&code) = chars.get(i + 1).filter(|_| c == '&') else {
            // A lone `&` at the end prints nothing.
            if c != '&' {
                out.push(Piece::Text(c));
            }
            i += 1;
            continue;
        };
        let rest = chars.get(i + 2..).unwrap_or_default();
        let more = match code {
            '"' => rest.iter().position(|c| *c == '"').map_or(rest.len(), |end| end + 1),
            'K' | 'k' => rest.len().min(6),
            c if c.is_ascii_digit() => rest.iter().take(2).take_while(|c| c.is_ascii_digit()).count(),
            _ => 0,
        };
        out.push(if code == '&' {
            Piece::Text('&')
        } else if FIELDS.iter().any(|(field, _)| field.eq_ignore_ascii_case(&code)) {
            Piece::Field(code.to_ascii_uppercase())
        } else {
            Piece::Format(chars.iter().skip(i).take(2 + more).collect())
        });
        i += 2 + more;
    }
    out
}

/// The formatting a section starts with. The boxes don't show it; editing keeps it.
fn leading_format(section: &str) -> String {
    pieces(section).iter().map_while(|piece| if let Piece::Format(code) = piece { Some(code.as_str()) } else { None }).collect()
}

/// A stored section as its box shows it.
pub(super) fn readable(section: &str, lang: Language) -> String {
    let mut out = String::new();
    let mut started = false;
    for piece in pieces(section) {
        match piece {
            Piece::Format(_) if !started => continue,
            Piece::Format(code) => out.push_str(&format!("[{code}]")),
            Piece::Field(code) => out.push_str(&name(code, lang)),
            Piece::Text(c) => out.push(c),
        }
        started = true;
    }
    out
}

/// What the box's text `shown` is in the file, with the formatting `before` started with.
pub(super) fn stored(before: &str, shown: &str, lang: Language) -> String {
    let mut out = leading_format(before);
    if out.ends_with(|c: char| c.is_ascii_digit()) && shown.starts_with(|c: char| c.is_ascii_digit()) {
        // `&14` before "2026" would read as another size.
        out.push(' ');
    }
    let mut rest = shown;
    while let Some(c) = rest.chars().next() {
        if let Some((code, len)) =
            FIELDS.iter().map(|(code, _)| (*code, name(*code, lang))).find_map(|(code, name)| rest.starts_with(&name).then_some((code, name.len())))
        {
            out.push('&');
            out.push(code);
            rest = rest.get(len..).unwrap_or_default();
            continue;
        }
        if let Some((code, after)) = rest.strip_prefix("[&").and_then(|text| text.split_once(']'))
            && matches!(pieces(&format!("&{code}")).as_slice(), [Piece::Format(_)])
        {
            out.push('&');
            out.push_str(code);
            rest = after;
            continue;
        }
        out.push(c);
        if c == '&' {
            out.push('&');
        }
        rest = rest.get(c.len_utf8()..).unwrap_or_default();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_shows_names_and_the_file_keeps_codes() {
        let vi = Language::Vi;
        let shown = readable("Trang &P/&N, R&&D", vi);
        assert_eq!(shown, "Trang [Số trang]/[Tổng số trang], R&D");
        assert_eq!(stored("", &shown, vi), "Trang &P/&N, R&&D");
        // Text that only looks like a field is text.
        assert_eq!(stored("", "[Số trang", vi), "[Số trang");
    }

    #[test]
    fn formatting_from_a_file_survives_an_edit() {
        let vi = Language::Vi;
        let before = "&\"Arial,Bold\"&14Quý &I4&P";
        let shown = readable(before, vi);
        assert_eq!(shown, "Quý [&I]4[Số trang]");
        assert_eq!(stored(before, &shown, vi), before);
        assert_eq!(stored("&14Năm", "2026", vi), "&14 2026", "the size stays 14");
    }
}
