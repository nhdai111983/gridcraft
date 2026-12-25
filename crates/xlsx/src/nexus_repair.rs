//! NexusOffice: opening a damaged `.xlsx`. A package cut short, a part whose compressed data or
//! markup breaks off, or one without its strings, styles or relationships is put together again
//! from what is left, as a new package that the ordinary reader reads. What could not be saved is
//! listed ([`Loss`]): nothing goes missing without a word.
//!
//! - [`salvage`] finds the zip entries, from the zip's directory or, without one, from the header
//!   in front of each entry, and unpacks each as far as it goes.
//! - [`mend`] cuts a part's markup back to its last whole element and closes what is open; in a
//!   sheet it goes on with the next row that can be read.
//!
//! The limits are those of an undamaged package ([`crate::package`]).

use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use gridcraft_model::Workbook;

use crate::package::{MAX_ENTRIES, MAX_PART, MAX_TOTAL, ZipOut, normalize, resolve, split_dir};
use crate::xml::{self, El, esc_attr};
use crate::{IoError, ReadOptions, ReadReport, read};

mod mend;
mod salvage;
#[cfg(test)]
mod tests;

use mend::{Kind, Mended, mend};
use salvage::{Entry, State};

const NS_RELS: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const NS_DOC_RELS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const NS_SHEET: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
/// Smallest file that is searched for damage on a thread of its own.
const THREAD_FROM: usize = 128 * 1024;
/// Most losses listed one by one.
const MAX_LOSSES: usize = 1000;

/// Something a damaged file held that is not in the opened workbook, or not for certain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Loss {
    /// Nothing of this sheet could be read: it is there, empty.
    Sheet { sheet: String },
    /// Rows `from` to `to` (as numbered on the sheet), in whole or in part. `to` is `None` when
    /// the file doesn't say where the sheet ended.
    Rows { sheet: String, from: u32, to: Option<u32> },
    /// Cells whose text was among the lost shared strings, the first at `first`.
    Texts { sheet: String, cells: usize, first: String },
    /// What stands around a sheet's cells: merged cells, conditional formats, validation, drawings.
    SheetExtras { sheet: String },
    /// The sheet was read whole, but its data doesn't match its checksum: a value may be wrong.
    Unverified { sheet: String },
    /// The shared strings were read whole, but don't match their checksum.
    TextsUnverified,
    /// The workbook's list of sheets is damaged: names and order may be a guess, and sheets or
    /// defined names may be gone.
    SheetNames,
    /// Number formats, fonts, fills and borders, all or some.
    Formats,
    /// Another part of the file: a drawing, a chart, a picture, comments, a table.
    Part { part: String },
}

impl Loss {
    /// A short name for programs.
    pub fn kind(&self) -> &'static str {
        match self {
            Loss::Sheet { .. } => "sheet",
            Loss::Rows { .. } => "rows",
            Loss::Texts { .. } => "texts",
            Loss::SheetExtras { .. } => "sheetExtras",
            Loss::Unverified { .. } => "unverified",
            Loss::TextsUnverified => "textsUnverified",
            Loss::SheetNames => "sheetNames",
            Loss::Formats => "formats",
            Loss::Part { .. } => "part",
        }
    }

    /// The loss in a sentence.
    pub fn sentence(&self) -> String {
        match self {
            Loss::Sheet { sheet } => format!("Lost: everything on sheet \"{sheet}\"."),
            Loss::Rows { sheet, from, to: Some(to) } if from == to => format!("Lost: row {from} of sheet \"{sheet}\", or a part of it."),
            Loss::Rows { sheet, from, to: Some(to) } => format!("Lost: rows {from} to {to} of sheet \"{sheet}\"."),
            Loss::Rows { sheet, from, to: None } => format!("Lost: what sheet \"{sheet}\" held from row {from} on."),
            Loss::Texts { sheet, cells, first } => format!("Lost: the text of {cells} cells on sheet \"{sheet}\", the first at {first}."),
            Loss::SheetExtras { sheet } => {
                format!("Lost: what sheet \"{sheet}\" had around its cells (merged cells, conditional formats, validation, drawings), all or some.")
            }
            Loss::TextsUnverified => "Texts were read, but some may be wrong: their checksum doesn't match.".into(),
            Loss::Unverified { sheet } => format!("Sheet \"{sheet}\" was read, but some of its values may be wrong: its checksum doesn't match."),
            Loss::SheetNames => "The list of sheets is damaged: names and order may be wrong, and sheets or defined names may be missing.".into(),
            Loss::Formats => "Lost: cell formats (number formats, fonts, fills, borders), all or some.".into(),
            Loss::Part { part } => format!("Lost: the part {part} (a drawing, chart, picture, table or comments)."),
        }
    }
}

/// What [`read_or_repair`] did to a damaged file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Repair {
    pub losses: Vec<Loss>,
}

/// Whether an XML part is damaged, though the reader may have passed over it: it closes what is
/// open at the end of a part, and goes on after a tag that is no tag, without a word. `stop` ends
/// the search early; a part or a package over the limits is not damage.
fn hides_damage(bytes: &[u8], stop: &AtomicBool) -> bool {
    let mut left = MAX_TOTAL;
    for e in salvage::entries(bytes).unwrap_or_default().iter().filter(|e| is_xml(&e.name)) {
        if stop.load(Ordering::Relaxed) {
            return false;
        }
        let mut sums = mend::Sums::default();
        let (size, state) = e.stream(MAX_PART.min(left), &mut |piece| sums.add(piece));
        left = left.saturating_sub(size);
        match state {
            State::TooLarge => return false,
            State::BadChecksum => return true,
            State::Partial if e.size_known() => return true,
            State::Whole | State::Partial if size > 0 && !sums.add_up() && !mend::whole(&e.unpack(MAX_PART).0) => return true,
            State::Whole | State::Partial => {}
        }
    }
    false
}

/// Reads the package, and meanwhile looks for damage the reader doesn't tell of: on a thread of
/// its own, so that a good file opens as fast as before.
fn read_and_look(bytes: &[u8], opts: ReadOptions<'_>) -> (Result<(Workbook, ReadReport), IoError>, bool) {
    let stop = AtomicBool::new(false);
    let read = || {
        let first = read::read_xlsx(bytes, opts);
        // What the reader says itself needs no search; nor does a limit.
        let settled = match &first {
            Ok((_, report)) => report.warnings.iter().any(|w| speaks_of_damage(w)).then_some(true),
            Err(e) => (!may_be_damage(e)).then_some(false).or_else(|| (!matches!(e, IoError::TooLarge(_))).then_some(true)),
        };
        stop.store(settled.is_some(), Ordering::Relaxed);
        (first, settled)
    };
    let look = || hides_damage(bytes, &stop);
    #[cfg(not(target_arch = "wasm32"))]
    if bytes.len() >= THREAD_FROM {
        let both = std::thread::scope(|scope| {
            let looking = std::thread::Builder::new().name("xlsx-check".into()).spawn_scoped(scope, look).ok()?;
            let (first, settled) = read();
            // A search that failed counts as none made: it is made again below.
            Some((first, settled.or_else(|| looking.join().ok())))
        });
        if let Some((first, found)) = both {
            return (first, found.unwrap_or_else(look));
        }
    }
    let (first, settled) = read();
    (first, settled.unwrap_or_else(look))
}

/// Whether an error may come from damage. A limit never does, but for one: a part that can't be
/// unpacked to its end is charged as the largest there may be, which can use up the package's
/// allowance. [`hides_damage`] then tells whether the package really is too large.
fn may_be_damage(e: &IoError) -> bool {
    match e {
        IoError::TooLarge(m) => m.contains("package expands to more than"),
        _ => true,
    }
}

fn is_xml(part: &str) -> bool {
    part.ends_with(".xml") || part.ends_with(".rels")
}

/// Whether a warning of the reader speaks of damage that [`repair`] can do more about.
fn speaks_of_damage(warning: &str) -> bool {
    warning.starts_with("missing part ")
        || warning.starts_with("skipped ")
        || warning.starts_with("shared strings are damaged")
        || warning.ends_with("has no part; skipped")
        || warning.contains("could not be read")
        || warning == "no styles part"
}

/// Reads a package; one that is damaged is repaired and read again. The third value says what was
/// lost, and is `None` for a file that needed no repair (a file that only lacks a picture or the
/// like opens as it always did, with the reader's warnings).
pub fn read_or_repair<'a>(bytes: &[u8], opts: impl Into<ReadOptions<'a>>) -> Result<(Workbook, ReadReport, Option<Repair>), IoError> {
    let opts = opts.into();
    let (first, damaged) = read_and_look(bytes, opts);
    let whole = |r: Result<(Workbook, ReadReport), IoError>| r.map(|(wb, report)| (wb, report, None));
    if !damaged {
        return whole(first);
    }
    let Ok(Some(Rebuilt { package, losses, relinked })) = repair(bytes) else { return whole(first) };
    if !relinked
        && losses.iter().all(|l| matches!(l, Loss::Part { .. }))
        && let Ok((wb, mut report)) = first
    {
        for l in &losses {
            let Loss::Part { part } = l else { continue };
            if !report.warnings.iter().any(|w| w.contains(part.as_str())) {
                report.warn(l.sentence());
            }
        }
        return Ok((wb, report, None));
    }
    match read::read_xlsx(&package, opts) {
        Ok((wb, mut report)) => {
            // Said better by the losses.
            report.warnings.retain(|w| !w.starts_with("missing part ") && w != "no styles part");
            Ok((wb, report, Some(Repair { losses })))
        }
        Err(limit @ IoError::TooLarge(_)) => Err(limit),
        Err(_) => whole(first),
    }
}

/// A damaged package put together again.
struct Rebuilt {
    package: Vec<u8>,
    losses: Vec<Loss>,
    /// Whether strings or styles that nothing pointed at any more were found.
    relinked: bool,
}

/// A relationship as written in a rels part.
struct Link {
    id: String,
    ty: String,
    target: String,
    external: bool,
}

fn kind_of(ty: &str) -> &str {
    ty.rsplit('/').next().unwrap_or(ty)
}

fn links(root: &El) -> Vec<Link> {
    root.kids("Relationship")
        .filter_map(|r| {
            Some(Link {
                id: r.attr("Id")?.to_string(),
                ty: r.attr("Type").unwrap_or("").to_string(),
                target: r.attr("Target")?.to_string(),
                external: r.attr("TargetMode") == Some("External"),
            })
        })
        .collect()
}

/// The part a rels part belongs to: `xl/_rels/workbook.xml.rels` → `xl/workbook.xml`.
fn owner(rels: &str) -> String {
    let (dir, file) = split_dir(rels);
    let dir = dir.strip_suffix("_rels").unwrap_or(dir);
    format!("{dir}{}", file.strip_suffix(".rels").unwrap_or(file))
}

fn rels_of(part: &str) -> String {
    let (dir, file) = split_dir(part);
    if dir.is_empty() { format!("_rels/{file}.rels") } else { format!("{dir}/_rels/{file}.rels") }
}

/// The number at the end of a part's name (`sheet12.xml` → 12), to sort by.
fn number(part: &str) -> u32 {
    let stem = part.strip_suffix(".xml").unwrap_or(part);
    let digits = stem.len() - stem.trim_end_matches(|c: char| c.is_ascii_digit()).len();
    stem.get(stem.len() - digits..).and_then(|d| d.parse().ok()).unwrap_or(0)
}

/// The entries of the damaged package, each unpacked when asked for.
struct Parts<'a> {
    entries: Vec<Entry<'a>>,
    index: HashMap<String, usize>,
    unpacked: u64,
}

impl Parts<'_> {
    fn has(&self, part: &str) -> bool {
        self.index.contains_key(&part.to_ascii_lowercase())
    }

    fn unpack(&mut self, part: &str) -> Result<Option<(Vec<u8>, State)>, IoError> {
        let Some(entry) = self.index.get(&part.to_ascii_lowercase()).and_then(|i| self.entries.get(*i)) else { return Ok(None) };
        let left = MAX_TOTAL.saturating_sub(self.unpacked);
        let (data, state) = entry.unpack(MAX_PART.min(left));
        self.unpacked = self.unpacked.saturating_add(data.len() as u64);
        // Over a limit nothing is repaired: the reader's own error stands.
        if state == State::TooLarge {
            return Err(IoError::TooLarge(format!("{part} expands to more than the limits allow")));
        }
        Ok(Some((data, state)))
    }

    /// An XML part, mended; `None` when it is absent or nothing of it is left. The flag says
    /// whether it was damaged.
    fn xml(&mut self, part: &str) -> Result<Option<(El, bool)>, IoError> {
        let Some((data, state)) = self.unpack(part)? else { return Ok(None) };
        let Some(m) = mend(&data, Kind::Other)? else { return Ok(None) };
        Ok(xml::parse(&m.xml).ok().map(|el| (el, m.cut || state != State::Whole)))
    }
}

/// One `<sheet>` of the workbook part, and the part that holds it.
struct SheetEntry {
    name: String,
    part: Option<String>,
}

/// Puts a damaged package together again: the new package and what is not in it. `None` when no
/// workbook and no worksheet is left.
fn repair(bytes: &[u8]) -> Result<Option<Rebuilt>, IoError> {
    let Some(entries) = salvage::entries(bytes) else { return Err(IoError::TooLarge(format!("more than {MAX_ENTRIES} zip entries"))) };
    let mut index = HashMap::new();
    for (i, e) in entries.iter().enumerate() {
        index.entry(e.name.to_ascii_lowercase()).or_insert(i);
    }
    let mut parts = Parts { entries, index, unpacked: 0 };
    let mut losses: Vec<Loss> = Vec::new();
    // Parts written anew, in place of the file's.
    let mut fresh: Vec<(String, Vec<u8>)> = Vec::new();

    let root = parts.xml("_rels/.rels")?.map(|(el, _)| links(&el)).unwrap_or_default();
    let named = root.iter().find(|l| kind_of(&l.ty) == "officeDocument").map(|l| resolve("", &l.target));
    let book = named.clone().filter(|p| parts.has(p)).unwrap_or_else(|| "xl/workbook.xml".into());
    if named.as_deref() != Some(book.as_str()) {
        fresh.push(("_rels/.rels".into(), rels_xml(&[(String::from("rId1"), format!("{NS_DOC_RELS}/officeDocument"), format!("/{book}"), false)])));
    }
    let dir = split_dir(&book).0.to_string();
    let mut sheet_parts: Vec<String> =
        parts.entries.iter().map(|e| e.name.clone()).filter(|n| split_dir(n).0.ends_with("worksheets") && n.ends_with(".xml")).collect();
    sheet_parts.sort_by_key(|p| (number(p), p.clone()));
    sheet_parts.dedup();

    let book_xml = parts.xml(&book)?;
    if book_xml.is_none() && sheet_parts.is_empty() {
        return Ok(None);
    }
    let book_rels = rels_of(&book);
    let (mut book_links, links_damaged) = match parts.xml(&book_rels)? {
        Some((el, damaged)) => (links(&el), damaged),
        None => (Vec::new(), true),
    };
    let sheets = match book_xml.as_ref().and_then(|(el, _)| el.child("sheets")).map(|s| s.kids("sheet").collect::<Vec<_>>()) {
        Some(listed) if !listed.is_empty() => {
            if book_xml.as_ref().is_some_and(|(_, damaged)| *damaged) {
                losses.push(Loss::SheetNames);
            }
            pair_sheets(&listed, &dir, &sheet_parts, &mut book_links, &mut losses)
        }
        _ => {
            losses.push(Loss::SheetNames);
            book_links.retain(|l| kind_of(&l.ty) != "worksheet");
            let (xml, sheets) = new_book(&sheet_parts, &mut book_links);
            fresh.push((book.clone(), xml));
            sheets
        }
    };
    for (kind, file) in [("styles", "styles.xml"), ("sharedStrings", "sharedStrings.xml"), ("theme", "theme/theme1.xml")] {
        let part = if dir.is_empty() { file.to_string() } else { format!("{dir}/{file}") };
        if parts.has(&part) && !book_links.iter().any(|l| kind_of(&l.ty) == kind) {
            book_links.push(Link { id: format!("nx-{kind}"), ty: format!("{NS_DOC_RELS}/{kind}"), target: format!("/{part}"), external: false });
        }
    }
    let relinked = book_links.iter().any(|l| matches!(l.id.as_str(), "nx-styles" | "nx-sharedStrings"));
    if links_damaged
        || fresh.iter().any(|(p, _)| *p == book)
        || book_links.iter().any(|l| l.id.starts_with("nx-"))
        || losses.contains(&Loss::SheetNames)
    {
        let list: Vec<_> = book_links.iter().map(|l| (l.id.clone(), l.ty.clone(), l.target.clone(), l.external)).collect();
        fresh.push((book_rels.clone(), rels_xml(&list)));
    }
    let part_of = |kind: &str| book_links.iter().find(|l| kind_of(&l.ty) == kind).map(|l| resolve(&dir, &l.target));
    let (styles, strings) = (part_of("styles"), part_of("sharedStrings"));
    if styles.as_ref().map_or(links_damaged, |p| !parts.has(p)) {
        losses.push(Loss::Formats);
    }
    // How many strings are left. They are named by number: past a break the numbers no longer
    // hold, so nothing after it is used.
    let string_data = strings.as_ref().map(|p| parts.unpack(p)).transpose()?.flatten();
    let string_count = match string_data {
        Some((data, _)) => mend(&data, Kind::Strings)?.map_or(0, |m| mend::strings(&m.xml)),
        None => 0,
    };
    let (package, losses) = write_all(parts, &Plan { sheets, styles, strings, string_count, fresh }, losses)?;
    Ok(Some(Rebuilt { package, losses, relinked }))
}

/// What the new package is written from, besides the parts themselves.
struct Plan {
    sheets: Vec<SheetEntry>,
    styles: Option<String>,
    strings: Option<String>,
    string_count: usize,
    fresh: Vec<(String, Vec<u8>)>,
}

fn write_all(mut parts: Parts<'_>, plan: &Plan, mut losses: Vec<Loss>) -> Result<(Vec<u8>, Vec<Loss>), IoError> {
    let mut zip = ZipOut::new();
    for (name, data) in &plan.fresh {
        zip.add(name, data)?;
    }
    let sheet_of: HashMap<String, &str> =
        plan.sheets.iter().filter_map(|s| Some((s.part.as_deref()?.to_ascii_lowercase(), s.name.as_str()))).collect();
    let is = |name: &str, part: &Option<String>| part.as_deref().is_some_and(|p| p.eq_ignore_ascii_case(name));
    for s in plan.sheets.iter().filter(|s| s.part.as_deref().is_none_or(|p| !parts.has(p))) {
        losses.push(Loss::Sheet { sheet: s.name.clone() });
    }
    let mut names: Vec<String> = parts.entries.iter().map(|e| e.name.clone()).collect();
    let mut done: HashSet<String> = plan.fresh.iter().map(|(n, _)| n.to_ascii_lowercase()).collect();
    names.retain(|n| done.insert(n.to_ascii_lowercase()));
    let mut wanted: Vec<String> = Vec::new();
    for name in names {
        let Some((data, state)) = parts.unpack(&name)? else { continue };
        let sheet = sheet_of.get(&name.to_ascii_lowercase()).copied();
        if !(is_xml(&name) || name.ends_with(".vml")) {
            // A picture or another binary part: whole, or not at all.
            if state == State::Whole {
                zip.add(&name, &data)?
            } else {
                losses.push(Loss::Part { part: name })
            }
            continue;
        }
        if name.ends_with(".vml") && state == State::Whole {
            // Legacy drawings are not well-formed XML; they pass as they are.
            zip.add(&name, &data)?;
            continue;
        }
        let kind = match sheet {
            Some(_) => Kind::Sheet,
            None if is(&name, &plan.strings) => Kind::Strings,
            None => Kind::Other,
        };
        let Some(m) = mend(&data, kind)? else {
            losses.push(match sheet {
                Some(sheet) => Loss::Sheet { sheet: sheet.into() },
                None if is(&name, &plan.styles) => Loss::Formats,
                None if is(&name, &plan.strings) => continue,
                None => Loss::Part { part: name },
            });
            continue;
        };
        if name.ends_with(".rels")
            && let Ok(el) = xml::parse(&m.xml)
        {
            let from = owner(&name);
            wanted.extend(links(&el).into_iter().filter(|l| !l.external).map(|l| resolve(split_dir(&from).0, &l.target)));
        }
        if let Some(sheet) = sheet {
            sheet_losses(sheet, &m, state, plan, &mut losses);
        } else if is(&name, &plan.strings) {
            // Lost texts are counted where cells use them.
            if !m.cut && state == State::BadChecksum {
                losses.push(Loss::TextsUnverified);
            }
        } else if (m.cut || state == State::BadChecksum) && !unseen(&name) {
            losses.push(if is(&name, &plan.styles) { Loss::Formats } else { Loss::Part { part: name.clone() } });
        }
        zip.add(&name, &m.xml)?;
    }
    // Parts something points at that are not there, sheets, styles and strings apart.
    for part in wanted {
        let known = plan.fresh.iter().any(|(n, _)| *n == part)
            || sheet_of.contains_key(&part.to_ascii_lowercase())
            || is(&part, &plan.styles)
            || is(&part, &plan.strings);
        if !parts.has(&part) && !known && !unseen(&part) {
            losses.push(Loss::Part { part });
        }
    }
    Ok((zip.finish()?, tidy(losses)))
}

/// Parts whose loss nobody sees: file properties, and content types, which are written anew.
fn unseen(part: &str) -> bool {
    part.starts_with("docProps/") || part == "[Content_Types].xml"
}

fn sheet_losses(sheet: &str, m: &Mended, state: State, plan: &Plan, losses: &mut Vec<Loss>) {
    let sheet = sheet.to_string();
    losses.extend(m.gaps.iter().map(|(from, to)| Loss::Rows { sheet: sheet.clone(), from: *from, to: *to }));
    let cells = mend::cells(&m.xml, plan.string_count);
    if let Some((cells, first)) = cells.texts {
        losses.push(Loss::Texts { sheet: sheet.clone(), cells, first });
    }
    if cells.formats && plan.styles.is_none() {
        losses.push(Loss::Formats);
    }
    if m.extras {
        losses.push(Loss::SheetExtras { sheet: sheet.clone() });
    }
    if m.gaps.is_empty() && (m.cut && !m.extras || state == State::BadChecksum) {
        losses.push(Loss::Unverified { sheet });
    }
}

/// The losses once each, the gravest first, and no more than can be read.
fn tidy(losses: Vec<Loss>) -> Vec<Loss> {
    let rank = |l: &Loss| match l {
        Loss::Sheet { .. } => 0,
        Loss::Rows { .. } => 1,
        Loss::Texts { .. } => 2,
        Loss::SheetNames => 3,
        Loss::SheetExtras { .. } => 4,
        Loss::Unverified { .. } | Loss::TextsUnverified => 5,
        Loss::Formats => 6,
        Loss::Part { .. } => 7,
    };
    let mut out: Vec<Loss> = Vec::new();
    let mut seen = HashSet::new();
    for l in losses {
        if seen.insert(l.sentence()) {
            out.push(l);
        }
    }
    out.sort_by_key(rank);
    out.truncate(MAX_LOSSES);
    out
}

/// Finds the part of each listed sheet. One whose relationship is gone takes the next sheet part
/// that no other sheet has, in the order of their numbers, and gets a new relationship.
fn pair_sheets(listed: &[&El], dir: &str, sheet_parts: &[String], book_links: &mut Vec<Link>, losses: &mut Vec<Loss>) -> Vec<SheetEntry> {
    let target = |id: Option<&str>, links: &[Link]| {
        let link = links.iter().find(|l| Some(l.id.as_str()) == id)?;
        Some((resolve(dir, &link.target), kind_of(&link.ty).to_string()))
    };
    let taken: HashSet<String> = listed.iter().filter_map(|s| target(s.attr("id"), book_links)).map(|(part, _)| part).collect();
    let mut free = sheet_parts.iter().filter(|p| !taken.contains(*p));
    let mut out = Vec::new();
    for s in listed {
        let name = s.attr("name").unwrap_or("").to_string();
        match target(s.attr("id"), book_links) {
            Some((part, kind)) if kind == "worksheet" => out.push(SheetEntry { name, part: Some(part) }),
            // A chart sheet or the like: not a worksheet's rows to lose.
            Some(_) => {}
            None => {
                if !losses.contains(&Loss::SheetNames) {
                    losses.push(Loss::SheetNames);
                }
                let part = free.next().cloned();
                if let (Some(part), Some(id)) = (&part, s.attr("id")) {
                    book_links.push(Link { id: id.into(), ty: format!("{NS_DOC_RELS}/worksheet"), target: format!("/{part}"), external: false });
                }
                out.push(SheetEntry { name, part });
            }
        }
    }
    out
}

/// A workbook part that lists `sheet_parts`, named by their numbers.
fn new_book(sheet_parts: &[String], book_links: &mut Vec<Link>) -> (Vec<u8>, Vec<SheetEntry>) {
    let mut sheets = String::new();
    let mut out = Vec::new();
    for (i, part) in sheet_parts.iter().enumerate() {
        let n = i + 1;
        let name = format!("Sheet{n}");
        sheets.push_str(&format!("<sheet name=\"{name}\" sheetId=\"{n}\" r:id=\"nx-sheet{n}\"/>"));
        book_links.push(Link { id: format!("nx-sheet{n}"), ty: format!("{NS_DOC_RELS}/worksheet"), target: format!("/{part}"), external: false });
        out.push(SheetEntry { name, part: Some(part.clone()) });
    }
    (format!("<workbook xmlns=\"{NS_SHEET}\" xmlns:r=\"{NS_DOC_RELS}\"><sheets>{sheets}</sheets></workbook>").into_bytes(), out)
}

fn rels_xml(list: &[(String, String, String, bool)]) -> Vec<u8> {
    let mut s = format!("<Relationships xmlns=\"{NS_RELS}\">");
    for (id, ty, target, external) in list {
        let mode = if *external { " TargetMode=\"External\"" } else { "" };
        s.push_str(&format!("<Relationship Id=\"{}\" Type=\"{}\" Target=\"{}\"{mode}/>", esc_attr(id), esc_attr(ty), esc_attr(target)));
    }
    s.push_str("</Relationships>");
    s.into_bytes()
}

/// The name of an entry as the reader looks it up; `None` for a folder.
fn part_name(raw: &[u8]) -> Option<String> {
    let name = normalize(&String::from_utf8_lossy(raw));
    (!name.is_empty() && !raw.ends_with(b"/")).then_some(name)
}
