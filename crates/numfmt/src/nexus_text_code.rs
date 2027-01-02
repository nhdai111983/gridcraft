//! NexusOffice: which way the format text of `TEXT` is written, where the decimal separator is a comma.
//!
//! Most workbooks in such a region are written on an en-US system, and their `TEXT(A1,"#,##0")` shows
//! garbage where the code is read the region's way, as Excel does. So a code that only makes sense in
//! en-US is read as en-US; any other is read the region's way. The result has the region's separators
//! either way: `1.234.567`.

use gridcraft_core::Locale;

use crate::parse::{delocalize_code, is_date_section, split_sections};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    EnUs,
    Regional,
    /// Three digits after the only separator (`0.000`): thousands in one way, decimals in the other.
    Either,
}

/// The format text of `TEXT` as the en-US code it means in `loc`.
pub(crate) fn text_code(code: &str, loc: Locale) -> String {
    if loc.decimal_separator() == '.' {
        return code.to_owned();
    }
    let sections = split_sections(code);
    // The separators of a date are literal characters, and its fractional seconds are the region's.
    let dates: Vec<bool> = sections.iter().map(|section| is_date_section(section)).collect();
    let read: Vec<Reading> = sections.iter().zip(&dates).filter(|(_, date)| !**date).filter_map(|(section, _)| reading(section)).collect();
    if !read.contains(&Reading::EnUs) || read.contains(&Reading::Regional) {
        return delocalize_code(code, loc);
    }
    let spelled = sections.iter().zip(dates).map(|(section, date)| if date { delocalize_code(section, loc) } else { section.clone() });
    spelled.collect::<Vec<_>>().join(";")
}

/// How the section of a number is written, by the separators among its digit placeholders; `None`
/// without one.
fn reading(section: &str) -> Option<Reading> {
    let Marks { inner, trailing } = marks(section);
    // The last separator with digits after it, and whether it is the only one before those digits.
    let Some(last) = inner.last().copied() else {
        // Nothing but separators after the last digit: `0,` scales by a thousand, `0.` ends in a point.
        return match trailing.as_slice() {
            [] => None,
            [',', ..] | ['.'] => Some(Reading::EnUs),
            _ => Some(Reading::Regional),
        };
    };
    let other = if last.sign == ',' { '.' } else { ',' };
    let (as_decimal, as_group) = if last.sign == '.' { (Reading::EnUs, Reading::Regional) } else { (Reading::Regional, Reading::EnUs) };
    if inner.iter().any(|mark| mark.sign == other) {
        // Both kinds: the last one is the decimal separator.
        return Some(as_decimal);
    }
    let one = inner.len() == 1;
    if trailing.contains(&other) {
        // `0.0,` and `0,0.` scale a decimal number; `#,##0.` and `#.##0,` end in a decimal separator.
        return Some(if one && last.digits != 3 { as_decimal } else { as_group });
    }
    Some(match (one && trailing.is_empty(), last.digits) {
        (false, _) => as_group,
        (true, 3) if last.after_hash => as_group,
        (true, 3) => Reading::Either,
        (true, _) => as_decimal,
    })
}

#[derive(Clone, Copy)]
struct Mark {
    sign: char,
    /// How many digit placeholders follow it.
    digits: usize,
    /// The first of them is `#`, as in `#,##0`: no decimals are written so.
    after_hash: bool,
}

/// The separators of a section, left to right.
struct Marks {
    /// Those with a digit placeholder somewhere after them.
    inner: Vec<Mark>,
    /// Those after the last placeholder.
    trailing: Vec<char>,
}

/// Quoted text, `\`, `_` and `*` escapes, `[...]` and an exponent don't count, nor does a separator with
/// no placeholder before it or right after it.
fn marks(section: &str) -> Marks {
    let chars: Vec<char> = section.chars().collect();
    let digit = |i: usize| chars.get(i).is_some_and(|c| matches!(c, '0' | '#' | '?'));
    let (mut inner, mut trailing) = (Vec::new(), Vec::new());
    let (mut quoted, mut seen) = (false, false);
    let mut i = 0;
    while let Some(&c) = chars.get(i) {
        i += 1;
        match c {
            '"' => quoted = !quoted,
            _ if quoted => {}
            '\\' | '_' | '*' => i += 1,
            '[' => i = chars.iter().skip(i).position(|c| *c == ']').map_or(i, |end| i + end + 1),
            'E' | 'e' if seen && matches!(chars.get(i), Some('+' | '-')) => break,
            '0' | '#' | '?' => {
                seen = true;
                // What looked trailing has digits after it.
                inner.extend(trailing.drain(..).map(|sign| Mark { sign, digits: 0, after_hash: false }));
            }
            ',' | '.' if digit(i) => {
                inner.extend(trailing.drain(..).map(|sign| Mark { sign, digits: 0, after_hash: false }));
                let digits = (i..chars.len()).take_while(|at| digit(*at)).count();
                inner.push(Mark { sign: c, digits, after_hash: chars.get(i) == Some(&'#') });
            }
            ',' | '.' if seen => trailing.push(c),
            _ => {}
        }
    }
    Marks { inner, trailing }
}
