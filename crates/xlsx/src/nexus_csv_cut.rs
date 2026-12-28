//! NexusOffice: what a delimited text file holds past the last row and column of a sheet.

/// What a text file read into one sheet left out.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct CsvCut {
    /// The file's rows, up to its last one with data.
    pub rows: u64,
    /// Rows from the end of the file that are not in the sheet.
    pub rows_left: u64,
    /// Rows in the sheet whose data goes on past its last column.
    pub rows_wide: u64,
}

impl CsvCut {
    /// Counts what `text` has past `max_rows` and `max_cols`: `None` when that is blank or there
    /// is none. Splits as [`craft_csv::parse_records`] does, but keeps no field, so the rest of a
    /// long file costs no memory.
    pub(crate) fn find(text: &str, delim: char, quote: char, max_rows: u64, max_cols: u64) -> Option<Self> {
        let mut cut = Self::default();
        let (mut row, mut col) = (0u64, 0u64);
        // Of the row so far: whether it has data, and data past the last column.
        let (mut data, mut wide) = (false, false);
        // Of the field so far: whether it is blank, opened with a quote, and is inside the quotes.
        let (mut blank, mut opened, mut quoted) = (true, false, false);
        let mut chars = text.chars().peekable();
        loop {
            let c = chars.next();
            match c {
                Some(c) if quoted => {
                    if c != quote || chars.next_if_eq(&quote).is_some() {
                        blank = false;
                    } else {
                        quoted = false;
                    }
                    continue;
                }
                Some(c) if c == quote && blank && !opened => {
                    (quoted, opened) = (true, true);
                    continue;
                }
                Some(c) if c != delim && c != '\r' && c != '\n' => {
                    blank = false;
                    continue;
                }
                _ => {}
            }
            // The field ends here.
            data |= !blank;
            wide |= !blank && col >= max_cols;
            (blank, opened) = (true, false);
            if c == Some(delim) {
                col += 1;
                continue;
            }
            if c == Some('\r') {
                chars.next_if_eq(&'\n');
            }
            // The row ends here.
            row += 1;
            if data {
                cut.rows = row;
            }
            if wide && row <= max_rows {
                cut.rows_wide += 1;
            }
            (col, data, wide) = (0, false, false);
            if c.is_none() {
                break;
            }
        }
        cut.rows_left = cut.rows.saturating_sub(max_rows);
        (cut.rows_left > 0 || cut.rows_wide > 0).then_some(cut)
    }
}

#[cfg(test)]
mod tests {
    use super::CsvCut;
    use crate::{CsvOptions, read_csv_with_report};
    use gridcraft_core::MAX_ROWS;

    #[test]
    fn a_file_is_cut_only_when_data_is_left_out() {
        let full = "1\n".repeat(MAX_ROWS as usize);
        let unended = full.trim_end();
        let cut = |text: &str| {
            let (_, report) = read_csv_with_report(text.as_bytes(), &CsvOptions::default()).unwrap();
            assert_eq!(report.truncated, report.cut.is_some());
            report.cut
        };
        for end in ["", "\n", "\r\n", "\n\n\n", "\n,,\n\"\"\n"] {
            assert_eq!(cut(&format!("{unended}{end}")), None, "{end:?}");
        }
        // Blank rows in between are counted: they are rows of the file.
        let total = u64::from(MAX_ROWS) + 3;
        assert_eq!(cut(&format!("{full}\n\n7")), Some(CsvCut { rows: total, rows_left: 3, rows_wide: 0 }));
    }

    /// Rows and fields are told apart as the reader does, whatever the quotes hold.
    #[test]
    fn rows_and_columns_are_counted_as_the_reader_splits_them() {
        let pieces = ["a", ",", "\n", "\r\n", "\r", "\"", "\"\"", " "];
        for n in 0..pieces.len().pow(5) {
            let text: String = (0..5).map(|i| pieces[n / pieces.len().pow(i) % pieces.len()]).collect();
            let records = craft_csv::records(&text, ',', '"', 100, 100);
            let data = |r: &[String]| r.iter().any(|f| !f.is_empty());
            let rows = records.iter().rposition(|r| data(r)).map_or(0, |i| i as u64 + 1);
            let rows_wide = records.iter().take(1).filter(|r| data(r.get(1..).unwrap_or_default())).count() as u64;
            let want = CsvCut { rows, rows_left: rows.saturating_sub(1), rows_wide };
            let want = (want.rows_left > 0 || want.rows_wide > 0).then_some(want);
            assert_eq!(CsvCut::find(&text, ',', '"', 1, 1), want, "{text:?}");
        }
    }
}
