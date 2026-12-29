//! NexusOffice: how a web page writes its numbers, by the numbers themselves. Many pages say
//! `lang="en"` because their template did.

use gridcraft_core::Locale;

/// The convention that some of `texts` can only be read in, when none can only be read in the
/// other. The order of the texts doesn't matter.
pub(crate) fn convention<'a>(texts: impl Iterator<Item = &'a str>) -> Option<Locale> {
    let (mut comma, mut point) = (false, false);
    for text in texts {
        match only(text) {
            Some(Locale::ViVn) => comma = true,
            Some(Locale::EnUs) => point = true,
            None => {}
        }
        if comma && point {
            return None;
        }
    }
    match (comma, point) {
        (true, false) => Some(Locale::ViVn),
        (false, true) => Some(Locale::EnUs),
        _ => None,
    }
}

/// The only convention `text` is a number in: `1.234.567` and `1.234,5` have a decimal comma,
/// `1,234,567` and `1,234.5` a decimal point. `1.500` is a number in both, `12,75` could be a list
/// (`12, 75`) as well as a number, and dates and versions (`1.2.3`) are none.
fn only(text: &str) -> Option<Locale> {
    let number = bare(text);
    // A few digits and marks: nothing longer is looked at.
    if number.is_empty() || number.len() > 40 || !number.bytes().all(|b| b.is_ascii_digit() || matches!(b, b'.' | b',')) {
        return None;
    }
    // A network address looks like an amount in the billions.
    if number.split('.').count() == 4 && number.split('.').all(|part| part.parse::<u8>().is_ok()) {
        return None;
    }
    let reads = |group: char, decimal: char| {
        let (whole, fraction) = number.split_once(decimal).map_or((number, None), |(whole, fraction)| (whole, Some(fraction)));
        let mut groups = whole.split(group);
        let first = groups.next().unwrap_or_default();
        let rest: Vec<&str> = groups.collect();
        let grouped = !rest.is_empty() && (1..=3).contains(&first.len()) && !first.starts_with('0') && rest.iter().all(|g| g.len() == 3);
        let plain_fraction = fraction.is_none_or(|f| !f.is_empty() && f.bytes().all(|b| b.is_ascii_digit()));
        // One group alone, or one mark alone, could be the other convention's.
        grouped && plain_fraction && (rest.len() > 1 || fraction.is_some())
    };
    match (reads('.', ','), reads(',', '.')) {
        (true, false) => Some(Locale::ViVn),
        (false, true) => Some(Locale::EnUs),
        _ => None,
    }
}

/// `text` without its sign, its currency and `%`.
fn bare(text: &str) -> &str {
    let around = |c: char| c.is_whitespace() || matches!(c, '+' | '-' | '−' | '(' | ')' | '%' | '$' | '€' | '£' | '¥' | '₫' | 'đ');
    let text = text.trim_matches(around);
    let end = text.len().saturating_sub(3);
    match (text.get(..end), text.get(end..)) {
        (Some(number), Some(unit)) if ["vnd", "usd", "eur"].iter().any(|known| unit.eq_ignore_ascii_case(known)) => number.trim_end_matches(around),
        _ => text,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_one_convention_reads_is_evidence() {
        for text in ["1.234.567", "1.234,5", "-1.234.567 ₫", "12.345.678 VND", "(1.234,50)", "1.234.567,89"] {
            assert_eq!(only(text), Some(Locale::ViVn), "{text}");
        }
        for text in ["1,234,567", "1,234.5", "$1,234,567.00", "1,234.5%"] {
            assert_eq!(only(text), Some(Locale::EnUs), "{text}");
        }
        for text in [
            "1.500",
            "1,500",
            "12,75",
            "12.75",
            "1.2.3",
            "10.11.2026",
            "192.168.100.200",
            "0.123.456",
            "1.234.56",
            "1.234,",
            "",
            "₫",
            "a1.234.567",
            "é",
        ] {
            assert_eq!(only(text), None, "{text}");
        }
    }

    #[test]
    fn evidence_for_both_is_none_at_all() {
        let read = |texts: &[&str]| convention(texts.iter().copied());
        assert_eq!(read(&["1.500", "1.234.567"]), Some(Locale::ViVn));
        assert_eq!(read(&["1.234.567", "1,234.5", "1.234,5"]), None);
        assert_eq!(read(&["1.500", "12,75"]), None);
    }
}
