//! NexusOffice: Vietnamese letters in equations.
//!
//! The layout engine takes a letter with two marks apart. It has no dot below and no horn, and
//! drops them from such a letter: "đường" became "đưong". Each of those letters goes through the
//! layout as one letter it doesn't know, which it leaves whole, and is put back afterwards.

use gridcraft_math::{Item, MathError, MathList};

/// The small letters with two marks, and the capitals that would lose one.
const LETTERS: &str = "ằắẵặầấẫậềếễệồốỗộờớỡừứữẶẬỆỘỜỚỠỪỨỮ";

/// The first of the private characters that stand for [`LETTERS`]; like them, each is three bytes
/// long, so that an error points at the same place in the source.
const FIRST: u32 = 0xE0A0;

fn stand_in(c: char) -> Option<char> {
    let at = LETTERS.chars().position(|letter| letter == c)?;
    char::from_u32(FIRST + u32::try_from(at).ok()?)
}

fn letter(c: char) -> Option<char> {
    LETTERS.chars().nth(usize::try_from(u32::from(c).checked_sub(FIRST)?).ok()?)
}

/// Lays out the equation `latex`, as [`gridcraft_math::layout`] does, with no Vietnamese letter
/// losing a mark.
pub fn layout_equation(latex: &str) -> Result<MathList, MathError> {
    // A source over the limit isn't looked through.
    if latex.len() > gridcraft_math::MAX_SOURCE_BYTES
        || !latex.chars().any(|c| !c.is_ascii() && stand_in(c).is_some())
        || latex.chars().any(|c| letter(c).is_some())
    {
        return gridcraft_math::layout(latex);
    }
    let source: String = latex.chars().map(|c| stand_in(c).unwrap_or(c)).collect();
    let mut list = gridcraft_math::layout(&source)?;
    for item in &mut list.items {
        if let Item::Glyph(glyph) = item
            && let Some(whole) = letter(glyph.ch)
        {
            glyph.ch = whole;
        }
    }
    Ok(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn letters(latex: &str) -> String {
        let list = layout_equation(latex).expect("an equation");
        list.items.iter().filter_map(|item| if let Item::Glyph(glyph) = item { Some(glyph.ch) } else { None }).collect()
    }

    #[test]
    fn no_letter_with_two_marks_loses_one() {
        for c in LETTERS.chars() {
            assert_eq!(letters(&format!("\\text{{{c}}}")), c.to_string());
            assert_eq!(c.len_utf8(), stand_in(c).map_or(0, char::len_utf8), "errors point at the same place");
        }
        assert_eq!(letters("\\frac{\\text{đường}}{\\text{thuận}}"), "đườngthuận");
        assert!(letters("\\text{\u{E0A0}ờ}").starts_with('\u{E0A0}'), "someone's own private letter stays");
    }
}
