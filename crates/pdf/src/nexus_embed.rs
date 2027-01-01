//! NexusOffice: text in embedded faces, and those faces in the file.
//!
//! A character's code in the content stream is its UTF-16 unit, whatever the face, so the text of a
//! page reads as what it is; a map in each font leads from the code to the glyph.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

use craft_pdf::classic::Writer;
use craft_pdf::filters::encode_flate;

use crate::nexus_faces::{EMBOLDEN, Face, Run};
use crate::nexus_truetype::{Glyph, build};
use crate::{CID_FONT, Error, Rgb, n, pdf_utf16_string, push_rgb};

/// The faces a page's text is in, by number, each with the characters it shows.
#[derive(Default)]
pub(crate) struct Used(BTreeMap<u16, (Arc<Face>, BTreeSet<char>)>);

impl Used {
    fn add(&mut self, number: u16, face: &Arc<Face>, text: &str) {
        self.0.entry(number).or_insert_with(|| (face.clone(), BTreeSet::new())).1.extend(text.chars());
    }

    pub(crate) fn extend(&mut self, other: &Self) {
        for (number, (face, chars)) in &other.0 {
            self.0.entry(*number).or_insert_with(|| (face.clone(), BTreeSet::new())).1.extend(chars);
        }
    }

    /// Writes a page's content: compressed in a document with embedded faces, as it is in others.
    pub(crate) fn write_content(&self, id: u32, content: &[u8], out: &mut Writer) -> Result<(), Error> {
        if self.0.is_empty() { out.stream(id, "", content).map_err(Error::from) } else { compressed(id, "", content, out) }
    }

    /// Writes the faces and returns their entries in a page's font resources.
    pub(crate) fn write(&self, next: &mut u32, out: &mut Writer) -> Result<String, Error> {
        let mut resources = String::new();
        for (number, (face, chars)) in &self.0 {
            let id = *next;
            *next += 6;
            write_face(id, face, chars, out)?;
            let _ = write!(resources, "/N{number} {id} 0 R ");
        }
        Ok(resources)
    }
}

/// The operators that show `runs` at the text matrix `matrix`, without the fill colour; `true` when
/// they change the graphics state, which the caller then saves and restores.
pub(crate) fn show(runs: &[Run], matrix: &str, size: f32, color: Rgb, used: &mut Used) -> (String, bool) {
    let mut out = format!("BT\n{matrix} Tm\n");
    let (mut bold, mut changed) = (false, false);
    for run in runs {
        let emboldened = matches!(run, Run::Face { face, .. } if face.emboldened);
        if emboldened && !changed {
            push_rgb(&mut out, color, true);
            let _ = write!(out, "\n{} w 1 j [] 0 d\n", n(EMBOLDEN * size / 1000.0));
            changed = true;
        }
        if emboldened != bold {
            out.push_str(if emboldened { "2 Tr\n" } else { "0 Tr\n" });
            bold = emboldened;
        }
        let (font, text) = match run {
            Run::Face { number, face, text } => {
                used.add(*number, face, text);
                (format!("/N{number}"), text)
            }
            Run::Cid(text) => (format!("/F{}", CID_FONT + 1), text),
        };
        let _ = writeln!(out, "{font} {} Tf {} Tj", n(size), pdf_utf16_string(text));
    }
    out.push_str("ET");
    (out, changed)
}

fn write_face(id: u32, face: &Face, chars: &BTreeSet<char>, out: &mut Writer) -> Result<(), Error> {
    let scale = f32::from(face.units_per_em) / 1000.0;
    let thousandth = |v: f32| n((v / scale).round());
    let glyphs: Vec<Glyph> =
        chars.iter().map(|c| Glyph { advance: (f32::from(face.width(*c)) * scale).round() as u16, outline: face.outline(*c) }).collect();
    let bounds = glyphs
        .iter()
        .filter_map(|glyph| glyph.outline.bounds())
        .fold([0.0_f32; 4], |[l, d, r, u], b| [l.min(b[0]), d.min(b[1]), r.max(b[2]), u.max(b[3])]);
    let file = build(face.units_per_em, face.ascent.round() as i16, face.descent.round() as i16, &glyphs);

    // Which glyph each code is: two bytes a code, up to the last one used.
    let last = chars.last().map_or(0, |c| *c as usize);
    let mut map = vec![0_u8; (last + 1) * 2];
    let (mut widths, mut unicode) = (String::new(), String::new());
    let codes: Vec<(u32, u16)> = chars.iter().zip(1_u16..).map(|(c, glyph)| (u32::from(*c), glyph)).collect();
    for (code, glyph) in &codes {
        if let Some(entry) = map.get_mut(*code as usize * 2..*code as usize * 2 + 2) {
            entry.copy_from_slice(&glyph.to_be_bytes());
        }
    }
    let mut before = None;
    for c in chars {
        let code = u32::from(*c);
        if before.is_none_or(|before| before + 1 != code) {
            let _ = write!(widths, "{}{code} [", if before.is_some() { "] " } else { "" });
        } else {
            widths.push(' ');
        }
        let _ = write!(widths, "{}", face.width(*c));
        before = Some(code);
    }
    if before.is_some() {
        widths.push(']');
    }
    for group in codes.chunks(100) {
        let _ = writeln!(unicode, "{} beginbfchar", group.len());
        for (code, _) in group {
            let _ = writeln!(unicode, "<{code:04X}> <{code:04X}>");
        }
        unicode.push_str("endbfchar\n");
    }
    let unicode = format!(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n{unicode}endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n"
    );

    let style = match (face.bold, face.italic) {
        (false, false) => "",
        (true, false) => ",Bold",
        (false, true) => ",Italic",
        (true, true) => ",BoldItalic",
    };
    // A name already says the style of a face of its own.
    let style = if face.name.to_ascii_lowercase().contains("bold") || face.name.to_ascii_lowercase().contains("italic") { "" } else { style };
    let name = format!("{}+{}{style}", tag(&codes), face.name);
    let flags = 4 | u32::from(face.mono) | u32::from(face.serif) << 1 | u32::from(face.italic) << 6;
    let [font, descendant, descriptor, file_id, map_id, unicode_id] = [id, id + 1, id + 2, id + 3, id + 4, id + 5];
    out.object(
        font,
        &format!(
            "<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{descendant} 0 R] /ToUnicode {unicode_id} 0 R >>"
        ),
    )?;
    out.object(
        descendant,
        &format!(
            "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {descriptor} 0 R /DW 0 /W [{widths}] /CIDToGIDMap {map_id} 0 R >>"
        ),
    )?;
    out.object(
        descriptor,
        &format!(
            "<< /Type /FontDescriptor /FontName /{name} /Flags {flags} /FontBBox [{} {} {} {}] /ItalicAngle {} /Ascent {} /Descent {} /CapHeight {} /StemV {} /FontFile2 {file_id} 0 R >>",
            thousandth(bounds[0]),
            thousandth(bounds[1]),
            thousandth(bounds[2]),
            thousandth(bounds[3]),
            if face.italic { -12 } else { 0 },
            thousandth(face.ascent),
            thousandth(face.descent),
            thousandth(face.outline('H').bounds().map_or(0.7 * 1000.0 * scale, |b| b[3])),
            if face.bold { 140 } else { 80 },
        ),
    )?;
    compressed(file_id, &format!("/Length1 {}", file.len()), &file, out)?;
    compressed(map_id, "", &map, out)?;
    compressed(unicode_id, "", unicode.as_bytes(), out)
}

/// A compressed stream object.
fn compressed(id: u32, entries: &str, data: &[u8], out: &mut Writer) -> Result<(), Error> {
    out.stream(id, format!("{entries} /Filter /FlateDecode").trim_start(), &encode_flate(data)).map_err(Error::from)
}

/// The six letters that mark a subset, different for different characters.
fn tag(codes: &[(u32, u16)]) -> String {
    let mut hash = codes.iter().fold(0xCBF2_9CE4_8422_2325_u64, |hash, (code, _)| (hash ^ u64::from(*code)).wrapping_mul(0x0100_0000_01B3));
    (0..6)
        .map(|_| {
            let letter = u8::try_from(hash % 26).unwrap_or(0);
            hash /= 26;
            char::from(b'A' + letter)
        })
        .collect()
}
