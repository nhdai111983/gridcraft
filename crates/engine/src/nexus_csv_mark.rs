//! NexusOffice: the byte order mark at the start of a text file (.csv, .tsv). Without one, spreadsheet
//! programs on Windows read the file in the system's code page, and "Nguyễn" opens as "Nguyá»…n".

use gridcraft_model::Workbook;

/// U+FEFF in UTF-8.
const MARK: &[u8] = &[0xEF, 0xBB, 0xBF];

/// Whether a file starts with the mark.
pub(crate) fn starts(file: &[u8]) -> bool {
    file.starts_with(MARK)
}

/// The text file of `wb`, with the mark when it has a letter past ASCII or was read with one. Any other
/// is the same in every code page and stays without.
pub(crate) fn marked(wb: &Workbook, text: Vec<u8>) -> Vec<u8> {
    if starts(&text) || (text.is_ascii() && !wb.csv_mark) { text } else { [MARK, &text].concat() }
}
