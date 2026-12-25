//! The entries of a zip file that may be cut short or damaged.

use std::io::Read as _;

use super::part_name;
use crate::package::MAX_ENTRIES;

const LOCAL: &[u8] = b"PK\x03\x04";
const CENTRAL: &[u8] = b"PK\x01\x02";
const END: &[u8] = b"PK\x05\x06";
const DESCRIPTOR: &[u8] = b"PK\x07\x08";
/// Bytes of a local header before the name.
const LOCAL_LEN: usize = 30;
/// Bytes of a directory entry before the name.
const CENTRAL_LEN: usize = 46;
/// Bytes of the end record, whose comment may take 65,535 more.
const END_LEN: usize = 22;
/// A 32-bit size or offset that stands in a zip64 record instead.
const ELSEWHERE: u32 = u32::MAX;

/// How much of an entry could be unpacked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum State {
    Whole,
    /// All of it, by its size, but its checksum is another's.
    BadChecksum,
    /// The data broke off, or its size and checksum are not known.
    Partial,
    TooLarge,
}

/// One file of the package, still packed.
pub(super) struct Entry<'a> {
    pub(super) name: String,
    method: u16,
    data: &'a [u8],
    crc: Option<u32>,
    size: Option<u64>,
}

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?))
}

fn is_at(b: &[u8], at: usize, what: &[u8]) -> bool {
    b.get(at..).is_some_and(|rest| rest.starts_with(what))
}

/// The place of the next `PK` record of a kind in `kinds` from `from` on.
fn next_record(b: &[u8], mut from: usize, kinds: &[&[u8]]) -> Option<usize> {
    while let Some(p) = b.get(from..)?.iter().position(|c| *c == b'P') {
        let at = from + p;
        if kinds.iter().any(|k| is_at(b, at, k)) {
            return Some(at);
        }
        from = at + 1;
    }
    None
}

/// The files of the package: from its directory, else from the headers in front of each file.
/// `None` when there are more than a package may have.
pub(super) fn entries(bytes: &[u8]) -> Option<Vec<Entry<'_>>> {
    directory(bytes).or_else(|| scan(bytes))
}

/// The files the zip's directory lists; `None` when it is gone or doesn't read to its end.
fn directory(bytes: &[u8]) -> Option<Vec<Entry<'_>>> {
    let lowest = bytes.len().saturating_sub(END_LEN + usize::from(u16::MAX));
    let end = (lowest..=bytes.len().checked_sub(END_LEN)?).rev().find(|at| is_at(bytes, *at, END))?;
    let count = u16_at(bytes, end + 10)?;
    let offset = u32_at(bytes, end + 16)?;
    if count == u16::MAX || offset == ELSEWHERE {
        return None;
    }
    let mut at = offset as usize;
    let mut out = Vec::new();
    for _ in 0..count {
        if !is_at(bytes, at, CENTRAL) {
            return None;
        }
        let (packed, size) = (u32_at(bytes, at + 20)?, u32_at(bytes, at + 24)?);
        let name_len = usize::from(u16_at(bytes, at + 28)?);
        let raw = bytes.get(at + CENTRAL_LEN..at + CENTRAL_LEN + name_len)?;
        let local = u32_at(bytes, at + 42)?;
        if packed == ELSEWHERE || size == ELSEWHERE || local == ELSEWHERE {
            return None;
        }
        // The header in front of the file has its own name and extra field; one that is damaged
        // beyond that is taken as having what the directory says.
        let local = local as usize;
        let own = is_at(bytes, local, LOCAL).then(|| Some((u16_at(bytes, local + 26)?, u16_at(bytes, local + 28)?))).flatten();
        let skip = own.map_or(name_len, |(n, x)| usize::from(n) + usize::from(x));
        let start = local.saturating_add(LOCAL_LEN).saturating_add(skip).min(bytes.len());
        let stop = start.saturating_add(packed as usize).min(bytes.len());
        if let Some(name) = part_name(raw) {
            let data = bytes.get(start..stop).unwrap_or_default();
            out.push(Entry { name, method: u16_at(bytes, at + 10)?, data, crc: u32_at(bytes, at + 16), size: Some(u64::from(size)) });
        }
        at = at.checked_add(CENTRAL_LEN + name_len + usize::from(u16_at(bytes, at + 30)?) + usize::from(u16_at(bytes, at + 32)?))?;
    }
    (!out.is_empty()).then_some(out)
}

/// The files found by the header in front of each.
fn scan(bytes: &[u8]) -> Option<Vec<Entry<'_>>> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(at) = next_record(bytes, from, &[LOCAL]) {
        if out.len() >= MAX_ENTRIES {
            return None;
        }
        from = at + LOCAL.len();
        let field = |o: usize| u32_at(bytes, at + o);
        let (Some(flags), Some(method), Some(crc), Some(packed), Some(size), Some(names)) =
            (u16_at(bytes, at + 6), u16_at(bytes, at + 8), field(14), field(18), field(22), field(26))
        else {
            break;
        };
        let (name_len, extra_len) = ((names & 0xFFFF) as usize, (names >> 16) as usize);
        let Some(raw) = bytes.get(at + LOCAL_LEN..at + LOCAL_LEN + name_len) else { break };
        let start = (at + LOCAL_LEN + name_len + extra_len).min(bytes.len());
        // Written as a stream, the sizes and the checksum stand after the data.
        let later = flags & 8 != 0 && packed == 0;
        let (stop, crc, size) = if later || packed == ELSEWHERE {
            find_end(bytes, start)
        } else {
            (start.saturating_add(packed as usize).min(bytes.len()), Some(crc), Some(u64::from(size)))
        };
        if let Some(name) = part_name(raw) {
            out.push(Entry { name, method, data: bytes.get(start..stop).unwrap_or_default(), crc, size });
        }
        // A size past the end of the file may be a wrong one: look for the next header behind
        // this one's rather than give up.
        from = if stop < bytes.len() { stop.max(from) } else { start.max(from) };
    }
    Some(out)
}

/// Where data of unknown length that starts at `start` ends, with the checksum and size after it.
fn find_end(bytes: &[u8], start: usize) -> (usize, Option<u32>, Option<u64>) {
    let mut from = start;
    while let Some(at) = next_record(bytes, from, &[DESCRIPTOR, LOCAL, CENTRAL]) {
        let packed = at - start;
        if is_at(bytes, at, DESCRIPTOR) {
            if u32_at(bytes, at + 8).is_some_and(|p| p as usize == packed) {
                // Sizes of eight bytes each, as zip64 has them, put zeros where the size would be.
                let wide = u32_at(bytes, at + 12) == Some(0) && packed > 0 && !is_at(bytes, at + 16, b"PK");
                return (at, u32_at(bytes, at + 4), u32_at(bytes, at + if wide { 16 } else { 12 }).map(u64::from));
            }
            from = at + 1;
            continue;
        }
        // The same record without its signature.
        if let Some(d) = at.checked_sub(12).filter(|d| *d >= start)
            && u32_at(bytes, d + 4).is_some_and(|p| p as usize == d - start)
        {
            return (d, u32_at(bytes, d), u32_at(bytes, d + 8).map(u64::from));
        }
        return (at, None, None);
    }
    (bytes.len(), None, None)
}

impl Entry<'_> {
    pub(super) fn size_known(&self) -> bool {
        self.size.is_some() && self.crc.is_some()
    }

    /// Unpacks the entry as far as it goes, `limit` bytes at most.
    pub(super) fn unpack(&self, limit: u64) -> (Vec<u8>, State) {
        let mut out = Vec::new();
        let (_, state) = self.stream(limit, &mut |piece| out.extend_from_slice(piece));
        if state == State::TooLarge { (Vec::new(), state) } else { (out, state) }
    }

    /// Hands the entry's bytes to `sink` as they are unpacked, `limit` at most; how many there were.
    pub(super) fn stream(&self, limit: u64, sink: &mut dyn FnMut(&[u8])) -> (u64, State) {
        if self.size.is_some_and(|s| s > limit) {
            return (0, State::TooLarge);
        }
        let Ok(packed) = u32::try_from(self.data.len()) else { return (0, State::TooLarge) };
        // The entry alone, behind a header made for what is left of it.
        let mut header = LOCAL.to_vec();
        for field in [20u16, 0, self.method, 0, 0x21] {
            header.extend_from_slice(&field.to_le_bytes());
        }
        let size = self.size.and_then(|s| u32::try_from(s).ok()).unwrap_or(0);
        for field in [self.crc.unwrap_or(0), packed, size] {
            header.extend_from_slice(&field.to_le_bytes());
        }
        header.extend_from_slice(&1u16.to_le_bytes());
        header.extend_from_slice(&0u16.to_le_bytes());
        header.push(b'p');
        let mut source = header.as_slice().chain(self.data);
        let Ok(Some(mut file)) = zip::read::read_zipfile_from_stream(&mut source) else { return (0, State::Partial) };
        let mut size = 0u64;
        let mut buf = [0u8; 16 * 1024];
        let ended = loop {
            match file.read(&mut buf) {
                Ok(0) => break true,
                Ok(n) => {
                    size = size.saturating_add(n as u64);
                    if size > limit {
                        return (size, State::TooLarge);
                    }
                    sink(buf.get(..n).unwrap_or_default());
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(_) => break false,
            }
        };
        let state = match (ended && self.crc.is_some(), self.size == Some(size)) {
            (true, true) => State::Whole,
            (false, true) => State::BadChecksum,
            _ => State::Partial,
        };
        (size, state)
    }
}
