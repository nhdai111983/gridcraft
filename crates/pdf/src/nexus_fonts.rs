//! NexusOffice: the fonts installed on this computer, found by family name for a PDF export.
//!
//! Only the tables that name a face are read while looking, never a whole font folder. Damaged and
//! unreadable files are passed over, as if they weren't there.

use std::collections::HashSet;
use std::io::{Read as _, Seek as _, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use skrifa::raw::{FontData, FontRead as _, tables};

/// The largest font file read.
const MAX_FILE: u64 = 64 << 20;
/// Limits on what one folder tree and one file may hold.
const MAX_FILES: usize = 20_000;
const MAX_FACES: u32 = 64;
const MAX_TABLES: u16 = 128;
const MAX_TABLE: u32 = 1 << 20;

/// One face of an installed font file.
#[derive(Clone, Debug)]
pub(crate) struct Installed {
    /// The families it goes by, in any language, in lower case: first the four-style family
    /// ("Arial Narrow"), then the typographic one ("Arial").
    families: Vec<String>,
    /// How many of `families` are four-style ones.
    close: usize,
    pub(crate) path: PathBuf,
    pub(crate) index: u32,
    pub(crate) weight: u16,
    pub(crate) italic: bool,
    /// Normal width is 5.
    width: u16,
    /// A variable font with a weight axis.
    pub(crate) any_weight: bool,
}

pub(crate) fn read(path: &Path) -> Option<Vec<u8>> {
    let file = std::fs::File::open(path).ok()?;
    if file.metadata().ok()?.len() > MAX_FILE {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= MAX_FILE).then_some(bytes)
}

fn folders() -> Vec<PathBuf> {
    let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty()).map(PathBuf::from);
    let home = var("HOME").or_else(|| var("USERPROFILE"));
    let mut out: Vec<PathBuf> = Vec::new();
    if cfg!(target_arch = "wasm32") {
    } else if cfg!(windows) {
        out.push(var("WINDIR").unwrap_or_else(|| PathBuf::from("C:\\Windows")).join("Fonts"));
        out.extend(var("LOCALAPPDATA").map(|d| d.join("Microsoft").join("Windows").join("Fonts")));
    } else if cfg!(target_os = "macos") {
        out.extend(["/System/Library/Fonts/Supplemental", "/System/Library/Fonts", "/Library/Fonts"].map(PathBuf::from));
        out.extend(home.map(|h| h.join("Library/Fonts")));
    } else {
        out.extend(["/usr/share/fonts", "/usr/local/share/fonts"].map(PathBuf::from));
        out.extend(var("XDG_DATA_HOME").or_else(|| home.as_ref().map(|h| h.join(".local/share"))).map(|d| d.join("fonts")));
        out.extend(home.map(|h| h.join(".fonts")));
    }
    out
}

/// The files the usual families are in on Windows: regular, bold, italic, bold italic.
const WINDOWS_FILES: &[(&str, [&str; 4])] = &[
    ("arial", ["arial", "arialbd", "ariali", "arialbi"]),
    ("calibri", ["calibri", "calibrib", "calibrii", "calibriz"]),
    ("times new roman", ["times", "timesbd", "timesi", "timesbi"]),
    ("courier new", ["cour", "courbd", "couri", "courbi"]),
    ("tahoma", ["tahoma", "tahomabd", "tahoma", "tahomabd"]),
    ("verdana", ["verdana", "verdanab", "verdanai", "verdanaz"]),
    ("segoe ui", ["segoeui", "segoeuib", "segoeuii", "segoeuiz"]),
    ("consolas", ["consola", "consolab", "consolai", "consolaz"]),
    ("georgia", ["georgia", "georgiab", "georgiai", "georgiaz"]),
];

/// The face of the family `name` (in lower case) for a style, where fonts are installed. The usual
/// files are tried first: a look at every font takes a while on a computer with many.
pub(crate) fn find(name: &str, bold: bool, italic: bool) -> Option<Installed> {
    static CATALOG: OnceLock<Vec<Installed>> = OnceLock::new();
    if let Some((_, files)) = WINDOWS_FILES.iter().find(|(family, _)| cfg!(windows) && *family == name)
        && let Some(file) = files.get(usize::from(bold) + 2 * usize::from(italic))
    {
        let faces: Vec<Installed> = folders().iter().flat_map(|folder| faces_in(&folder.join(format!("{file}.ttf")))).collect();
        if let Some(face) = best(&faces, name, bold, italic) {
            return Some(face.clone());
        }
    }
    best(CATALOG.get_or_init(|| scan(&folders())), name, bold, italic).cloned()
}

/// The face that goes by `name` nearest to the style: upright for upright first, then the weight.
pub(crate) fn best<'a>(faces: &'a [Installed], name: &str, bold: bool, italic: bool) -> Option<&'a Installed> {
    let want = if bold { 700 } else { 400 };
    let rank = |face: &Installed| -> Option<(bool, bool, u16, u16, bool)> {
        let at = face.families.iter().position(|family| family == name)?;
        let off = if face.any_weight { 0 } else { face.weight.abs_diff(want) };
        // A face in another width, or lighter or heavier than another style of the family, isn't it.
        Some((face.italic != italic, at >= face.close, face.width.abs_diff(5), off, face.any_weight))
    };
    faces.iter().filter_map(|face| Some((rank(face)?, face))).min_by(|(a, x), (b, y)| a.cmp(b).then_with(|| x.path.cmp(&y.path))).map(|(_, f)| f)
}

/// Every face under `folders`. A folder reached twice, through a link, is read once.
pub(crate) fn scan(folders: &[PathBuf]) -> Vec<Installed> {
    let (mut out, mut seen, mut files) = (Vec::new(), HashSet::new(), 0);
    let mut stack = folders.to_vec();
    while let Some(folder) = stack.pop() {
        if !seen.insert(std::fs::canonicalize(&folder).unwrap_or_else(|_| folder.clone())) {
            continue;
        }
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
                continue;
            }
            let font =
                path.extension().and_then(|e| e.to_str()).is_some_and(|e| ["ttf", "otf", "ttc", "otc"].iter().any(|x| e.eq_ignore_ascii_case(x)));
            if font && files < MAX_FILES {
                files += 1;
                out.extend(faces_in(&path));
            }
        }
    }
    out
}

/// The faces of the font file at `path`; none when it can't be read as one.
pub(crate) fn faces_in(path: &Path) -> Vec<Installed> {
    let Ok(mut file) = std::fs::File::open(path) else { return Vec::new() };
    let mut at = |offset: u32, len: u32| -> Option<Vec<u8>> {
        file.seek(SeekFrom::Start(offset.into())).ok()?;
        let mut bytes = vec![0; usize::try_from(len).ok()?];
        file.read_exact(&mut bytes).ok()?;
        Some(bytes)
    };
    let Some(start) = at(0, 12) else { return Vec::new() };
    let offsets = if start.starts_with(b"ttcf") {
        let count = word32(&start, 8).unwrap_or(0).min(MAX_FACES);
        at(12, count * 4).map(|bytes| (0..count as usize).filter_map(|i| word32(&bytes, i * 4)).collect()).unwrap_or_default()
    } else {
        vec![0]
    };
    offsets.into_iter().zip(0..).filter_map(|(offset, index)| face_at(&mut at, offset, path, index)).collect()
}

fn word16(bytes: &[u8], at: usize) -> Option<u16> {
    bytes.get(at..)?.first_chunk().copied().map(u16::from_be_bytes)
}

fn word32(bytes: &[u8], at: usize) -> Option<u32> {
    bytes.get(at..)?.first_chunk().copied().map(u32::from_be_bytes)
}

fn face_at(at: &mut impl FnMut(u32, u32) -> Option<Vec<u8>>, offset: u32, path: &Path, index: u32) -> Option<Installed> {
    let count = word16(&at(offset, 12)?, 4)?.min(MAX_TABLES);
    let list = at(offset.checked_add(12)?, u32::from(count) * 16)?;
    let place = |tag: &[u8; 4]| {
        let entry = list.as_chunks::<16>().0.iter().find(|entry| entry.starts_with(tag))?;
        Some((word32(entry, 8)?, word32(entry, 12)?)).filter(|(_, len)| *len <= MAX_TABLE)
    };
    let (start, len) = place(b"name")?;
    let bytes = at(start, len)?;
    let (close, wide) = family_names(&bytes)?;
    let (start, len) = place(b"OS/2")?;
    let os2 = at(start, len)?;
    let any_weight = place(b"fvar").and_then(|(start, len)| at(start, len)).is_some_and(|bytes| bytes.windows(4).any(|tag| tag == b"wght"));
    let mut families = close.clone();
    families.extend(wide.into_iter().filter(|name| !close.contains(name)));
    Some(Installed {
        close: close.len(),
        families,
        path: path.to_path_buf(),
        index,
        weight: word16(&os2, 4)?,
        width: word16(&os2, 6)?,
        italic: word16(&os2, 62)? & 1 != 0,
        any_weight,
    })
}

/// The four-style and the typographic family names in a `name` table, in lower case.
fn family_names(bytes: &[u8]) -> Option<(Vec<String>, Vec<String>)> {
    let table = tables::name::Name::read(FontData::new(bytes)).ok()?;
    let mut out = (Vec::new(), Vec::new());
    for record in table.name_record().iter().take(1024) {
        let list: &mut Vec<String> = match record.name_id().to_u16() {
            1 => &mut out.0,
            16 => &mut out.1,
            _ => continue,
        };
        let Ok(name) = record.string(table.string_data()) else { continue };
        let name: String = name.chars().take(128).flat_map(char::to_lowercase).collect();
        if !name.is_empty() && list.len() < 16 && !list.contains(&name) {
            list.push(name);
        }
    }
    (!out.0.is_empty() || !out.1.is_empty()).then_some(out)
}
