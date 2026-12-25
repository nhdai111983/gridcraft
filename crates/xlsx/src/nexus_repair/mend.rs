//! Making the markup of a damaged part whole: cut back to the last element that is complete, with
//! what is open closed behind it.

use crate::IoError;
use crate::xml::{MAX_DEPTH, to_utf8};

/// Most breaks in one sheet after which reading goes on.
const MAX_BREAKS: usize = 1000;

/// The start of a sheet whose own is lost.
const SHEET_ROOT: &[u8] = br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">"#;

/// What a part holds, which decides where it may be cut.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Sheet,
    /// Shared strings: cells name them by number, so one is kept whole or not at all.
    Strings,
    Other,
}

/// A part made whole.
pub(super) struct Mended {
    pub(super) xml: Vec<u8>,
    /// Whether anything was cut.
    pub(super) cut: bool,
    /// In a sheet: the rows that were cut, first and last, as numbered on the sheet.
    pub(super) gaps: Vec<(u32, Option<u32>)>,
    /// In a sheet: whether something outside the rows was cut.
    pub(super) extras: bool,
}

fn local(name: &[u8]) -> &[u8] {
    name.rsplit(|b| *b == b':').next().unwrap_or(name)
}

/// A tag, from its `<` at `start` to just behind its `>` at `end`.
struct Tag<'a> {
    start: usize,
    end: usize,
    form: Form,
    name: &'a [u8],
    /// What is between the name and the end of the tag.
    attrs: &'a [u8],
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Form {
    Start,
    Empty,
    End,
}

/// The next tag of an element from `at` on, past text, comments and the like. `None` when the
/// markup breaks off or is no markup.
fn next_tag(data: &[u8], mut at: usize) -> Option<Tag<'_>> {
    loop {
        let rest = data.get(at..)?;
        let text = rest.iter().position(|b| *b == b'<')?;
        if rest.get(..text)?.iter().any(|b| is_no_text(*b)) {
            return None;
        }
        let start = at + text;
        let tag = data.get(start + 1..)?;
        let skip =
            [(&b"!--"[..], &b"-->"[..]), (b"![CDATA[", b"]]>"), (b"?", b"?>"), (b"!", b">")].into_iter().find(|(open, _)| tag.starts_with(open));
        if let Some((open, close)) = skip {
            at = find(data, start + 1 + open.len(), close)? + close.len();
            continue;
        }
        let len = tag_len(tag)?;
        let inner = tag.get(..len)?;
        let (form, inner) = match (inner.strip_prefix(b"/"), inner.strip_suffix(b"/")) {
            (Some(end), _) => (Form::End, end),
            (None, Some(empty)) => (Form::Empty, empty),
            (None, None) => (Form::Start, inner),
        };
        let name_len = inner.iter().position(u8::is_ascii_whitespace).unwrap_or(inner.len());
        let (name, attrs) = inner.split_at_checked(name_len)?;
        let named = name.first().is_some_and(|b| b.is_ascii_alphabetic() || *b == b'_' || *b >= 0x80);
        return named.then_some(Tag { start, end: start + 1 + len + 1, form, name, attrs });
    }
}

/// A byte that no XML holds: the data went wrong there.
fn is_no_text(b: u8) -> bool {
    b < 0x20 && !matches!(b, b'\t' | b'\n' | b'\r')
}

/// The length of a tag up to its `>`; `None` when it has none or its quotes don't add up.
fn tag_len(tag: &[u8]) -> Option<usize> {
    let mut quote: Option<u8> = None;
    let mut closed = false;
    for (i, b) in tag.iter().enumerate() {
        if is_no_text(*b) {
            return None;
        }
        if let Some(q) = quote {
            if *b == q {
                (quote, closed) = (None, true);
            }
            continue;
        }
        // Behind a value comes a space or the end.
        if closed && !(b.is_ascii_whitespace() || matches!(b, b'/' | b'>' | b'?')) {
            return None;
        }
        closed = false;
        match b {
            b'>' => return Some(i),
            b'<' => return None,
            b'"' | b'\'' => quote = Some(*b),
            _ => {}
        }
    }
    None
}

impl Tag<'_> {
    fn attr(&self, key: &str) -> Option<String> {
        let mut rest = self.attrs;
        loop {
            let eq = rest.iter().position(|b| *b == b'=')?;
            let name = rest.get(..eq)?.trim_ascii();
            let value = rest.get(eq + 1..)?.trim_ascii_start();
            let quote = *value.first()?;
            let value = value.get(1..)?;
            let len = value.iter().position(|b| *b == quote)?;
            if name == key.as_bytes() {
                return Some(String::from_utf8_lossy(value.get(..len)?).into_owned());
            }
            rest = value.get(len + 1..)?;
        }
    }
}

/// How many bytes, each looked at with the one after it, `is` says yes to. Counted in runs short
/// enough for a byte to hold the count, which the compiler does many at a time.
fn tally(data: &[u8], is: impl Fn(u8, u8) -> bool) -> usize {
    let next = data.get(1..).unwrap_or_default();
    data.chunks(255).zip(next.chunks(255)).map(|(a, b)| usize::from(a.iter().zip(b).map(|(a, b)| u8::from(is(*a, *b))).sum::<u8>())).sum()
}

/// Counts of a part's markup, taken piece by piece as it is unpacked, so none of it is kept.
#[derive(Default)]
pub(super) struct Sums {
    tags: usize,
    ends: usize,
    empty: usize,
    other: usize,
    closed: usize,
    quotes: usize,
    no_text: usize,
    /// The last byte of the piece before.
    last: u8,
}

impl Sums {
    pub(super) fn add(&mut self, piece: &[u8]) {
        let Some((first, last)) = piece.first().zip(piece.last()) else { return };
        let seam = [self.last, *first];
        for pairs in [&seam[..], piece] {
            self.ends += tally(pairs, |a, b| a == b'<' && b == b'/');
            self.empty += tally(pairs, |a, b| a == b'/' && b == b'>');
            self.other += tally(pairs, |a, b| a == b'<' && (b == b'!' || b == b'?'));
            // Single bytes by the second of each pair: a piece's first is the seam's second.
            self.tags += tally(pairs, |_, b| b == b'<');
            self.closed += tally(pairs, |_, b| b == b'>');
            self.quotes += tally(pairs, |_, b| b == b'"');
            self.no_text += tally(pairs, |_, b| is_no_text(b));
        }
        self.last = *last;
    }

    /// Whether the markup adds up: as many ends as starts, nothing in it that is no text, and
    /// quotes in pairs. A part that was cut, or lost a piece, doesn't. Far quicker than [`whole`],
    /// and what it says yes to needs no closer look; a no may only mean an unusual way of writing.
    pub(super) fn add_up(&self) -> bool {
        self.tags == 2 * self.ends + self.empty + self.other && self.tags == self.closed && self.quotes.is_multiple_of(2) && self.no_text == 0
    }
}

/// Whether the markup of a part is whole: each element closed in its turn, up to the root. The
/// reader is lenient about this and says nothing of what it passed over.
pub(super) fn whole(data: &[u8]) -> bool {
    let data = to_utf8(data);
    let mut open: Vec<&[u8]> = Vec::new();
    let mut at = 0;
    loop {
        let Some(tag) = next_tag(&data, at) else { return false };
        at = tag.end;
        match tag.form {
            Form::Start => open.push(tag.name),
            Form::Empty => {}
            Form::End => {
                if open.pop() != Some(tag.name) {
                    return false;
                }
            }
        }
        if open.is_empty() {
            return true;
        }
        if open.len() > MAX_DEPTH {
            return false;
        }
    }
}

/// The row a reference such as `A1:G500` ends in.
fn last_row(reference: &str) -> Option<u32> {
    let end = reference.rsplit(':').next()?;
    end.trim_start_matches(|c: char| !c.is_ascii_digit()).parse().ok()
}

fn find(data: &[u8], from: usize, what: &[u8]) -> Option<usize> {
    let rest = data.get(from..)?;
    let first = *what.first()?;
    let mut at = 0;
    while let Some(p) = rest.get(at..)?.iter().position(|b| *b == first) {
        at += p;
        if rest.get(at..).is_some_and(|r| r.starts_with(what)) {
            return Some(from + at);
        }
        at += 1;
    }
    None
}

/// Reading rows: where the sheet is, for saying what is lost.
#[derive(Default)]
struct Rows {
    /// The last row whose start was read, and whether it was read to its end.
    last: u32,
    open: bool,
    /// Where the last row starts.
    start: usize,
    /// The last row by the sheet's own account.
    declared: Option<u32>,
    /// Whether the rows have begun.
    begun: bool,
}

impl Rows {
    fn first_lost(&self) -> u32 {
        if self.open { self.last.max(1) } else { self.last.saturating_add(1) }
    }
}

/// How one run over the markup ended.
enum End {
    /// The root element was closed, at this place.
    Whole(usize),
    /// It broke; everything up to here is whole, with this many elements open.
    Broken { good: usize, depth: usize },
    /// Nested deeper than any part may be: a limit, not damage.
    TooDeep,
}

/// Reads `data` from `base` on, with `open` the elements open there.
fn run(data: &[u8], base: usize, kind: Kind, open: &mut Vec<Vec<u8>>, rows: &mut Rows) -> End {
    let (mut at, mut good, mut depth) = (base, base, open.len());
    let begin = |rows: &mut Rows, tag: &Tag<'_>| {
        rows.last = tag.attr("r").and_then(|r| r.parse().ok()).unwrap_or_else(|| rows.last.saturating_add(1));
        (rows.open, rows.start) = (tag.form == Form::Start, tag.start);
    };
    loop {
        let Some(tag) = next_tag(data, at) else { return End::Broken { good, depth } };
        at = tag.end;
        match tag.form {
            Form::Start | Form::Empty => {
                match (open.len(), local(tag.name)) {
                    (1, b"sheetData") => rows.begun = true,
                    (1, b"dimension") => rows.declared = tag.attr("ref").as_deref().and_then(last_row),
                    (2, b"row") => begin(rows, &tag),
                    _ => {}
                }
                if tag.form == Form::Start {
                    if open.len() >= MAX_DEPTH {
                        return End::TooDeep;
                    }
                    open.push(tag.name.to_vec());
                    // The outer elements are kept open; deeper ones only count once they are whole.
                    if open.len() > if kind == Kind::Sheet { 2 } else { 1 } {
                        continue;
                    }
                }
            }
            Form::End => {
                if open.last().is_none_or(|top| top.as_slice() != tag.name) {
                    return End::Broken { good, depth };
                }
                open.pop();
                if open.len() == 2 {
                    rows.open = false;
                }
            }
        }
        if open.is_empty() {
            return End::Whole(at);
        }
        if kind != Kind::Strings || open.len() == 1 {
            (good, depth) = (at, open.len());
        }
    }
}

fn close(out: &mut Vec<u8>, open: &mut Vec<Vec<u8>>, down_to: usize) {
    while open.len() > down_to {
        let Some(name) = open.pop() else { break };
        out.extend_from_slice(b"</");
        out.extend_from_slice(&name);
        out.push(b'>');
    }
}

/// Makes the markup in `data` whole. In a sheet's part reading goes on after a break,
/// with the next row. `None` when there is not even a root element.
pub(super) fn mend(data: &[u8], kind: Kind) -> Result<Option<Mended>, IoError> {
    let data = to_utf8(data);
    let data = data.as_ref();
    let mut open: Vec<Vec<u8>> = Vec::new();
    let mut rows = Rows::default();
    let mut m = Mended { xml: Vec::with_capacity(data.len()), cut: false, gaps: Vec::new(), extras: false };
    let (mut base, mut breaks) = (0, 0);
    loop {
        match run(data, base, kind, &mut open, &mut rows) {
            End::TooDeep => return Err(IoError::TooLarge(format!("XML nested deeper than {MAX_DEPTH} levels"))),
            End::Whole(end) => {
                m.xml.extend_from_slice(data.get(base..end).unwrap_or_default());
                return Ok(Some(m));
            }
            End::Broken { good, depth } => {
                m.cut = true;
                m.xml.extend_from_slice(data.get(base..good).unwrap_or_default());
                open.truncate(depth);
                if open.is_empty() {
                    // The root's own tag is damaged. A sheet still has its rows.
                    let at = if kind == Kind::Sheet && base == 0 { find_tag(data, 0, b"", b"sheetData") } else { None };
                    let Some(at) = at else { return Ok(None) };
                    m.xml = SHEET_ROOT.to_vec();
                    m.extras = true;
                    open.push(b"worksheet".to_vec());
                    (base, rows.begun) = (at, true);
                    continue;
                }
                if kind != Kind::Sheet {
                    close(&mut m.xml, &mut open, 0);
                    return Ok(Some(m));
                }
                if open.get(1).is_none_or(|n| local(n) != b"sheetData") {
                    m.extras = true;
                    // Broken in front of the rows: they may still be there.
                    let start = if rows.begun { None } else { find_tag(data, good, open.first().map_or(&b""[..], Vec::as_slice), b"sheetData") };
                    let Some(at) = start else {
                        if !rows.begun {
                            m.gaps.push((1, rows.declared));
                        }
                        close(&mut m.xml, &mut open, 0);
                        return Ok(Some(m));
                    };
                    close(&mut m.xml, &mut open, 1);
                    (base, rows.begun) = (at, true);
                    continue;
                }
                close(&mut m.xml, &mut open, 2);
                breaks += 1;
                let next = if breaks <= MAX_BREAKS {
                    next_row(data, good.max(rows.start + 1), open.get(1).map_or(&b"sheetData"[..], Vec::as_slice))
                } else {
                    None
                };
                let lost = rows.first_lost();
                match next {
                    // Between two rows that were both read.
                    Some((_, Some(row))) if !rows.open && row <= lost => {}
                    Some((_, Some(row))) => m.gaps.push((lost, Some(row.saturating_sub(1).max(lost)))),
                    _ if !rows.open && rows.declared.is_some_and(|d| d < lost) => {}
                    _ => m.gaps.push((lost, rows.declared.filter(|d| *d >= lost))),
                }
                let Some((at, row)) = next else {
                    m.extras = true;
                    close(&mut m.xml, &mut open, 0);
                    return Ok(Some(m));
                };
                base = at;
                (rows.last, rows.open, rows.start) = (row.map_or(lost, |r| r.saturating_sub(1)), false, at);
            }
        }
    }
}

/// The next start tag called `name`, with the prefix that `like` has, from `from` on.
fn find_tag(data: &[u8], from: usize, like: &[u8], name: &[u8]) -> Option<usize> {
    let prefix = like.get(..like.len() - local(like).len()).unwrap_or_default();
    let tag = [b"<", prefix, name].concat();
    let mut at = from;
    while let Some(p) = find(data, at, &tag) {
        if data.get(p + tag.len()).is_some_and(|b| b.is_ascii_whitespace() || matches!(b, b'>' | b'/')) {
            return Some(p);
        }
        at = p + 1;
    }
    None
}

/// Where a sheet can be read again from `from` on: at the next row, with its number, or else at
/// the end of the rows. `rows` is the name of the open element that holds them.
fn next_row(data: &[u8], from: usize, rows: &[u8]) -> Option<(usize, Option<u32>)> {
    let mut at = from;
    while let Some(p) = find_tag(data, at, rows, b"row") {
        let rest = data.get(p..).unwrap_or_default();
        let head = rest.get(..rest.iter().position(|b| *b == b'>').unwrap_or(0)).unwrap_or_default();
        let number = find(head, 0, b" r=\"").and_then(|q| {
            let digits: String = head.get(q + 4..)?.iter().take_while(|b| b.is_ascii_digit()).map(|b| char::from(*b)).collect();
            digits.parse().ok()
        });
        // A row without its number would land on another row's place.
        if number.is_some() {
            return Some((p, number));
        }
        at = p + 1;
    }
    let end = [b"</", rows, b">"].concat();
    find(data, from, &end).map(|p| (p, None))
}

/// The tags of a part that is whole.
fn tags(xml: &[u8]) -> impl Iterator<Item = Tag<'_>> {
    let mut at = 0;
    std::iter::from_fn(move || {
        let tag = next_tag(xml, at)?;
        at = tag.end;
        Some(tag)
    })
}

/// How many shared strings a (mended) part has.
pub(super) fn strings(xml: &[u8]) -> usize {
    let mut depth = 0usize;
    let mut n = 0;
    for tag in tags(xml) {
        n += usize::from(depth == 1 && tag.form != Form::End && local(tag.name) == b"si");
        match tag.form {
            Form::Start => depth += 1,
            Form::End => depth = depth.saturating_sub(1),
            Form::Empty => {}
        }
    }
    n
}

/// What the cells of a sheet need from the package's other parts.
#[derive(Default)]
pub(super) struct Cells {
    /// Cells that name a shared string that is gone: how many, and the first one's reference.
    pub(super) texts: Option<(usize, String)>,
    /// Whether a cell has a format of its own.
    pub(super) formats: bool,
}

/// Looks through the cells of a (mended) sheet, when `strings` shared strings are left.
pub(super) fn cells(sheet: &[u8], strings: usize) -> Cells {
    let mut out = Cells::default();
    // The reference of the cell being read, if it names a shared string, and where its value starts.
    let mut cell: Option<String> = None;
    let mut value = None;
    for tag in tags(sheet) {
        match (tag.form, local(tag.name)) {
            (Form::Start | Form::Empty, b"c") => {
                out.formats |= tag.attr("s").is_some_and(|s| s != "0");
                cell = (tag.form == Form::Start && tag.attr("t").as_deref() == Some("s")).then(|| tag.attr("r").unwrap_or_default());
            }
            (Form::End, b"c") => cell = None,
            (Form::Start, b"v") => value = Some(tag.end),
            (Form::End, b"v") => {
                let text = value.take().and_then(|from| sheet.get(from..tag.start)).map(String::from_utf8_lossy);
                let index = text.and_then(|t| t.trim().parse::<usize>().ok());
                if let (Some(at), Some(_)) = (&cell, index.filter(|i| *i >= strings)) {
                    let (n, _) = out.texts.get_or_insert_with(|| (0, at.clone()));
                    *n += 1;
                }
            }
            _ => {}
        }
    }
    out
}
