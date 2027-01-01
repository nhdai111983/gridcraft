//! Tests: reads back what a PDF made here says, from the file alone: its fonts, and its text.
//! Also compiled into the engine's tests.

use std::collections::BTreeMap;

use skrifa::{GlyphId, MetadataProvider as _};

/// An embedded font as the file describes it.
pub(crate) struct Font {
    pub(crate) name: String,
    /// The advance of each code, in 1/1000 em.
    pub(crate) widths: BTreeMap<u16, u16>,
    /// What each code reads as.
    pub(crate) unicode: BTreeMap<u16, char>,
    /// The box of what each code draws, in 1/1000 em, and the advance in the font program.
    pub(crate) glyphs: BTreeMap<u16, (Option<[f32; 4]>, f32)>,
}

/// A line of text: where it starts from the left, its size and its parts, each with
/// the font's resource name.
pub(crate) struct Line {
    pub(crate) x: f32,
    pub(crate) size: f32,
    pub(crate) parts: Vec<(String, Vec<u16>)>,
}

pub(crate) struct File {
    /// By resource name ("N0").
    pub(crate) fonts: BTreeMap<String, Font>,
    pub(crate) lines: Vec<Line>,
    /// The names of the fonts that aren't embedded.
    pub(crate) standard: Vec<String>,
    /// The size of each page.
    pub(crate) pages: Vec<(f32, f32)>,
}

impl File {
    /// The text of `line` as the fonts' maps give it.
    pub(crate) fn text(&self, line: &Line) -> String {
        line.parts
            .iter()
            .flat_map(|(font, codes)| {
                let font = self.fonts.get(font);
                codes
                    .iter()
                    .map(move |code| font.map_or(char::from_u32(u32::from(*code)), |font| font.unicode.get(code).copied()).unwrap_or('\u{FFFD}'))
            })
            .collect()
    }

    pub(crate) fn texts(&self) -> Vec<String> {
        self.lines.iter().map(|line| self.text(line)).collect()
    }

    /// How wide `line` is drawn, in points.
    pub(crate) fn width(&self, line: &Line) -> f32 {
        let units: u32 = line
            .parts
            .iter()
            .flat_map(|(font, codes)| {
                codes.iter().map(|code| self.fonts.get(font).and_then(|font| font.widths.get(code)).map_or(1000, |w| u32::from(*w)))
            })
            .sum();
        units as f32 * line.size / 1000.0
    }
}

fn find(bytes: &[u8], what: &[u8]) -> Option<usize> {
    bytes.windows(what.len()).position(|w| w == what)
}

/// Every object: its dictionary (or other body) and its stream, decompressed.
fn objects(pdf: &[u8]) -> BTreeMap<u32, (String, Vec<u8>)> {
    let mut out = BTreeMap::new();
    let mut at = 0;
    while let Some(start) = find(&pdf[at..], b" 0 obj").map(|i| i + at) {
        let digits = pdf[..start].iter().rev().take_while(|b| b.is_ascii_digit()).count();
        let id: u32 = std::str::from_utf8(&pdf[start - digits..start]).unwrap().parse().unwrap_or(0);
        let body = start + 6;
        let end = find(&pdf[body..], b"endobj").unwrap() + body;
        let stream = find(&pdf[body..end], b"stream\n").map(|i| i + body);
        let dict = String::from_utf8_lossy(&pdf[body..stream.unwrap_or(end)]).into_owned();
        // A stream is as long as it says: its bytes may hold any word.
        let (data, after) = stream.map_or((Vec::new(), end), |stream| {
            let length: usize = number(&dict, "/Length ").unwrap() as usize;
            let data = &pdf[stream + 7..stream + 7 + length];
            let data = if dict.contains("/FlateDecode") {
                let chain = [(craft_pdf::filters::Filter::from_name(b"FlateDecode"), craft_pdf::filters::Params::default())];
                craft_pdf::filters::decode(&chain, data, 1 << 26).unwrap()
            } else {
                data.to_vec()
            };
            (data, stream + 7 + length)
        });
        out.insert(id, (dict, data));
        at = after;
    }
    out
}

fn number(dict: &str, key: &str) -> Option<f32> {
    let rest = &dict[dict.find(key)? + key.len()..];
    rest[..rest.find(|c: char| !(c.is_ascii_digit() || c == '.' || c == '-')).unwrap_or(rest.len())].parse().ok()
}

fn codes(hex: &str) -> Vec<u16> {
    hex.as_bytes().chunks(4).map(|code| u16::from_str_radix(std::str::from_utf8(code).unwrap(), 16).unwrap()).collect()
}

pub(crate) fn read(pdf: &[u8]) -> File {
    let objects = objects(pdf);
    let object = |dict: &str, key: &str| number(dict, key).and_then(|id| objects.get(&(id as u32)));
    let mut file = File { fonts: BTreeMap::new(), lines: Vec::new(), standard: Vec::new(), pages: Vec::new() };
    for (dict, _) in objects.values() {
        if let Some(name) = dict.split("/Subtype /Type1 /BaseFont /").nth(1) {
            file.standard.push(name.split([' ', '>']).next().unwrap().to_owned());
        }
    }
    for (dict, _) in objects.values().filter(|(dict, _)| dict.contains("/Type /Page ")) {
        let size: Vec<f32> = dict.split("/MediaBox [").nth(1).unwrap().split(']').next().unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
        file.pages.push((size[2], size[3]));
        let resources = dict.split("/Font << ").nth(1).unwrap().split(">>").next().unwrap();
        for entry in resources.split('/').filter(|entry| entry.starts_with('N')) {
            let mut entry = entry.split(' ');
            let (name, id) = (entry.next().unwrap().to_owned(), entry.next().unwrap().parse::<u32>().unwrap());
            file.fonts.entry(name).or_insert_with(|| font(&objects[&id].0, &object));
        }
        let (_, content) = object(dict, "/Contents ").unwrap();
        lines(&String::from_utf8_lossy(content), &mut file.lines);
    }
    file
}

fn font<'a>(dict: &str, object: &impl Fn(&str, &str) -> Option<&'a (String, Vec<u8>)>) -> Font {
    let (descendant, _) = object(dict, "/DescendantFonts [").unwrap();
    let (descriptor, _) = object(descendant, "/FontDescriptor ").unwrap();
    let (_, program) = object(descriptor, "/FontFile2 ").unwrap();
    let (_, map) = object(descendant, "/CIDToGIDMap ").unwrap();
    let (_, cmap) = object(dict, "/ToUnicode ").unwrap();
    let cmap = String::from_utf8_lossy(cmap);
    let unicode: BTreeMap<u16, char> = cmap
        .lines()
        .filter(|line| line.starts_with('<') && line.matches('<').count() == 2 && !line.contains("FFFF"))
        .map(|line| {
            let hex: Vec<u16> = line.split(['<', '>', ' ']).filter(|part| !part.is_empty()).flat_map(codes).collect();
            (hex[0], char::from_u32(u32::from(hex[1])).unwrap())
        })
        .collect();
    let mut widths = BTreeMap::new();
    let list = descendant.split("/W [").nth(1).unwrap().split("/CIDToGIDMap").next().unwrap();
    for group in list.split(']').filter(|group| group.contains('[')) {
        let (first, group) = group.split_once('[').unwrap();
        let first: u16 = first.trim().parse().unwrap();
        widths.extend(group.split_whitespace().zip(first..).map(|(w, code)| (code, w.parse::<u16>().unwrap())));
    }
    let face = skrifa::FontRef::new(program).unwrap();
    let size = skrifa::instance::Size::new(1000.0);
    let metrics = face.glyph_metrics(size, skrifa::instance::LocationRef::default());
    let glyphs = unicode
        .keys()
        .map(|code| {
            let at = usize::from(*code) * 2;
            let glyph = GlyphId::from(u16::from_be_bytes([map[at], map[at + 1]]));
            assert_ne!(glyph.to_u32(), 0, "every code has a glyph");
            let mut pen = skrifa::outline::pen::ControlBoundsPen::new();
            let settings = skrifa::outline::DrawSettings::unhinted(size, skrifa::instance::LocationRef::default());
            face.outline_glyphs().get(glyph).unwrap().draw(settings, &mut pen).unwrap();
            (*code, (pen.bounding_box().map(|b| [b.x_min, b.y_min, b.x_max, b.y_max]), metrics.advance_width(glyph).unwrap()))
        })
        .collect();
    let name = dict.split("/BaseFont /").nth(1).unwrap().split(' ').next().unwrap().to_owned();
    Font { name, widths, unicode, glyphs }
}

fn lines(content: &str, out: &mut Vec<Line>) {
    for block in content.split("BT\n").skip(1) {
        let block = block.split("ET").next().unwrap();
        let mut line = Line { x: 0.0, size: 0.0, parts: Vec::new() };
        let mut font = String::new();
        let mut words: Vec<&str> = Vec::new();
        for word in block.split_whitespace() {
            match word {
                "Tm" => line.x = words[words.len() - 2].parse().unwrap(),
                "Tf" => {
                    font = words[words.len() - 2].trim_start_matches('/').to_owned();
                    line.size = words[words.len() - 1].parse().unwrap();
                }
                "Tj" if words.last().is_some_and(|w| w.starts_with('<')) => {
                    line.parts.push((font.clone(), codes(words[words.len() - 1].trim_matches(['<', '>']))));
                }
                _ => {}
            }
            words.push(word);
        }
        if !line.parts.is_empty() {
            out.push(line);
        }
    }
}
