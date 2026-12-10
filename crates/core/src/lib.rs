//! GridCraft core types: cell addresses, values and Excel's coercion rules, error values,
//! date serials, regional formats and typed-input parsing. No dependencies on the rest of the workspace.
#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::unimplemented, clippy::todo, clippy::unreachable)]
#![forbid(unsafe_code)]

pub mod addr;
pub mod arith;
mod collate;
pub mod color;
pub mod date;
pub mod locale;
pub mod parse;
pub mod region;
pub mod value;

pub use addr::{
    CategoryLevels, CellRef, MAX_CELL_CHARS, MAX_COLS, MAX_ROWS, RangeRef, category_levels, col_to_letters, letters_to_col, quote_sheet,
    sheet_needs_quotes, split_areas, split_sheet, unquote_sheet,
};
pub use collate::{
    Collation, TextKey, TextProbe, TextSet, canonical, contains_folded, contains_prefolded, ends_with_folded, ends_with_prefolded, fold_key,
    starts_with_folded, starts_with_prefolded, text_eq, text_eq_prefolded, text_key,
};
pub use date::DateSystem;
pub use locale::{Locale, coercion_locale, coercion_scope};
pub use region::Region;
pub use value::{
    Array, CellError, MAX_TEXT_CHARS, Value, cap_text, cap_value, compare, compare_numbers, compare_text, compare_text_with, compare_with,
    number_to_text, sort_compare, sort_compare_with,
};
