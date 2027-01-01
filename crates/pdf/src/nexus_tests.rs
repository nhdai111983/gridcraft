//! Embedded faces, read back from the finished file. The fonts "installed" here are made by the
//! tests: a box for every letter, each of its own width.

use std::path::{Path, PathBuf};

use crate::nexus_faces::{Embedding, embedding, subset_allowed, vietnamese_letters, watching};
use crate::nexus_read_back::read;
use crate::nexus_truetype::{Glyph, Outline, build};
use crate::{Font, PdfDoc, TextDirection, text_width, width_is_char_sum};

/// A font file of the family `family`. `style` is its weight, whether it slants, and its licence bits.
fn font_file(family: &str, style: (u16, bool, u16)) -> Vec<u8> {
    let (weight, italic, fs_type) = style;
    let letters: std::collections::BTreeSet<char> = (' '..='~').chain(vietnamese_letters()).collect();
    let glyphs: Vec<Glyph> = letters
        .iter()
        .zip(0_u16..)
        .map(|(c, i)| {
            let advance = 1000 + i * 7;
            let (right, top) = (f32::from(advance) - 100.0, if *c == ' ' { 0.0 } else { 1400.0 });
            let corners = vec![(100.0, 0.0, true), (100.0, top, true), (right, top, true), (right, 0.0, true)];
            Glyph { advance, outline: Outline::of(if *c == ' ' { Vec::new() } else { vec![corners] }) }
        })
        .collect();
    let plain = build(2048, 1900, -500, &glyphs);

    let word = |v: u32| v.to_be_bytes();
    let mut cmap = [[0, 0, 0, 1].as_slice(), &[0, 3, 0, 10, 0, 0, 0, 12], &[0, 12, 0, 0]].concat();
    cmap.extend([word(16 + 12 * letters.len() as u32), word(0), word(letters.len() as u32)].concat());
    for (c, glyph) in letters.iter().zip(1..) {
        cmap.extend([word(*c as u32), word(*c as u32), word(glyph)].concat());
    }
    let name: Vec<u8> = family.encode_utf16().flat_map(u16::to_be_bytes).collect();
    let length = (name.len() as u16).to_be_bytes();
    let names = [&[0, 0, 0, 1, 0, 18, 0, 3, 0, 1, 4, 9, 0, 1][..], &length, &[0, 0], &name].concat();
    let mut os2 = vec![0; 96];
    os2[1] = 4;
    os2[4..6].copy_from_slice(&weight.to_be_bytes());
    os2[7] = 5;
    os2[8..10].copy_from_slice(&fs_type.to_be_bytes());
    os2[63] = u8::from(italic);

    // The tables of `plain`, which are in order, and the three more that a font on a computer has.
    let field = |at: usize| u32::from_be_bytes(plain[at..at + 4].try_into().unwrap()) as usize;
    let mut tables: Vec<([u8; 4], Vec<u8>)> = (0..6)
        .map(|i| 12 + 16 * i)
        .map(|at| (plain[at..at + 4].try_into().unwrap(), plain[field(at + 8)..field(at + 8) + field(at + 12)].to_vec()))
        .collect();
    tables.extend([(*b"OS/2", os2), (*b"cmap", cmap), (*b"name", names)]);
    tables.sort();
    let mut out = vec![0, 1, 0, 0, 0, 9, 0, 128, 0, 3, 0, 16];
    let mut at = 12 + 16 * tables.len();
    for (tag, data) in &tables {
        out.extend([*tag, word(0), word(at as u32), word(data.len() as u32)].concat());
        at += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    out
}

/// A folder of fonts, removed when it is dropped.
struct Folder(PathBuf);

impl Folder {
    fn new(files: &[(&str, Vec<u8>)]) -> Self {
        static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let folder = std::env::temp_dir().join(format!("nexus-pdf-fonts-{}-{n}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        for (name, bytes) in files {
            std::fs::write(folder.join(name), bytes).unwrap();
        }
        Self(folder)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn with(folder: &Path) -> Embedding {
    // Enough of a composition for the tests: "ễ" from "ê" and its tone.
    Embedding { fallback: &[], compose: |text| text.replace("e\u{302}\u{303}", "ễ"), folders: Some(vec![folder.to_path_buf()]) }
}

const STYLES: [(bool, bool); 4] = [(false, false), (true, false), (false, true), (true, true)];

#[test]
fn every_vietnamese_letter_reads_back_in_each_style_of_its_family() {
    let files: Vec<(String, Vec<u8>)> = STYLES
        .iter()
        .map(|&(bold, italic)| (format!("{bold}{italic}.ttf"), font_file("Chữ Thử", (if bold { 700 } else { 400 }, italic, 0))))
        .collect();
    let files: Vec<(&str, Vec<u8>)> = files.iter().map(|(name, bytes)| (name.as_str(), bytes.clone())).collect();
    let folder = Folder::new(&files);
    let all: String = vietnamese_letters().collect();
    assert_eq!(all.chars().count(), 134, "67 letters, small and capital");
    let (pdf, widths) = embedding(with(&folder.0), || {
        let mut doc = PdfDoc::new();
        let page = doc.add_page(600.0, 800.0);
        let fonts = STYLES.map(|(bold, italic)| Font::styled(Font::family_for("Chữ thử"), bold, italic));
        for (font, y) in fonts.iter().zip([100.0, 200.0, 300.0, 400.0]) {
            page.text(50.0, y, 12.0, *font, [0, 0, 0], &all);
        }
        (doc.finish().unwrap(), fonts.map(|font| text_width(font, 12.0, &all)))
    });
    let file = read(&pdf);
    assert_eq!(file.pages, [(600.0, 800.0)]);
    assert!(file.standard.is_empty(), "no standard font beside them: {:?}", file.standard);
    assert_eq!(file.texts(), vec![all.clone(); 4]);
    assert_eq!(file.lines.iter().map(|line| &line.parts[0].0).collect::<std::collections::BTreeSet<_>>().len(), 4, "a font for each style");
    for (line, measured) in file.lines.iter().zip(widths) {
        assert!((file.width(line) - measured).abs() < 0.001, "drawn as wide as measured");
    }
    for font in file.fonts.values() {
        for (code, (bounds, advance)) in &font.glyphs {
            assert!(bounds.is_some(), "{} draws {:?}", font.name, font.unicode[code]);
            assert!((advance - f32::from(font.widths[code])).abs() < 1.0, "the program's advance is the one stated");
        }
    }
}

#[test]
fn separate_marks_are_drawn_and_measured_as_one_letter() {
    let folder = Folder::new(&[("a.ttf", font_file("Arial", (400, false, 0)))]);
    embedding(with(&folder.0), || {
        let (apart, one) = ("Nguye\u{302}\u{303}n", "Nguyễn");
        assert_eq!(text_width(Font::Helvetica, 10.0, apart), text_width(Font::Helvetica, 10.0, one));
        assert!(!width_is_char_sum(Font::Helvetica, apart, TextDirection::Auto) && width_is_char_sum(Font::Helvetica, one, TextDirection::Auto));
        let mut doc = PdfDoc::new();
        doc.add_page(300.0, 300.0).text(10.0, 10.0, 10.0, Font::Helvetica, [0, 0, 0], apart);
        assert_eq!(read(&doc.finish().unwrap()).texts(), [one]);
    });
}

/// The name of the font `Font::Helvetica` is drawn in, by the widths of the test fonts' letters.
fn drawn_in(folder: &Folder, font: Font) -> Option<(u32, bool)> {
    embedding(with(&folder.0), || {
        let mut doc = PdfDoc::new();
        doc.add_page(300.0, 300.0).text(10.0, 10.0, 10.0, font, [0, 0, 0], "aễ");
        let pdf = doc.finish().unwrap();
        let file = read(&pdf);
        let width = file.fonts.values().next()?.widths.get(&u16::try_from(u32::from('a')).ok()?).copied()?;
        Some((u32::from(width), String::from_utf8_lossy(&pdf).contains("FontFile2")))
    })
}

#[test]
fn a_font_that_is_damaged_or_not_to_be_embedded_gives_way_to_the_next() {
    let good = font_file("Liberation Sans", (400, false, 8));
    let expected = drawn_in(&Folder::new(&[("good.ttf", good.clone())]), Font::Helvetica);
    assert!(expected.is_some());
    for fs_type in [0x0002, 0x0100, 0x0200] {
        let folder = Folder::new(&[("arial.ttf", font_file("Arial", (400, false, fs_type))), ("good.ttf", good.clone())]);
        assert_eq!(drawn_in(&folder, Font::Helvetica), expected, "licence bits {fs_type:#x}");
    }
    let whole = font_file("Arial", (400, false, 0));
    // Cut anywhere, or with its bytes changed, a font never stops the export.
    for at in (0..whole.len()).step_by(whole.len() / 60) {
        let mut spoilt = whole.clone();
        for byte in spoilt.iter_mut().skip(at).take(24) {
            *byte ^= 0xA5;
        }
        let folder = Folder::new(&[("cut.ttf", whole[..at].to_vec()), ("spoilt.ttf", spoilt), ("good.ttf", good.clone())]);
        assert!(drawn_in(&folder, Font::Helvetica).is_some(), "at {at}");
    }
    assert!(subset_allowed(1, 0x0006) && !subset_allowed(4, 0x0006), "before version 3 the least restrictive counts");
}

#[test]
fn a_missing_style_is_made_from_the_family_s_own() {
    let folder = Folder::new(&[("a.ttf", font_file("Arial", (400, false, 0))), ("b.ttf", font_file("Courier New", (700, true, 0)))]);
    let bounds = |font: Font| {
        embedding(with(&folder.0), || {
            let mut doc = PdfDoc::new();
            doc.add_page(300.0, 300.0).text(10.0, 10.0, 10.0, font, [0, 0, 0], "ễ");
            let pdf = doc.finish().unwrap();
            let file = read(&pdf);
            file.fonts.values().next().and_then(|font| font.glyphs.values().next().and_then(|glyph| glyph.0)).unwrap()
        })
    };
    let (upright, slanted) = (bounds(Font::Helvetica), bounds(Font::HelveticaOblique));
    assert!(slanted[2] > upright[2] + 50.0 && slanted[3] == upright[3], "{upright:?} slants to {slanted:?}");
}

#[test]
fn text_the_standard_fonts_have_keeps_them() {
    let draw = || {
        let mut doc = PdfDoc::new();
        doc.add_page(300.0, 300.0).text(10.0, 10.0, 10.0, Font::Helvetica, [0, 0, 0], "Café – 1,500 €");
        doc.finish().unwrap()
    };
    let (watched, lacking) = watching(draw);
    assert!(!lacking);
    assert_eq!(watched, draw());
    assert!(!String::from_utf8_lossy(&watched).contains("FontFile2"));
    let (_, lacking) = watching(|| Font::Helvetica.can_encode('ễ'));
    assert!(lacking, "asking counts too: an equation asks before it draws");
    let (_, lacking) = watching(|| {
        PdfDoc::new().add_page(300.0, 300.0).text(10.0, 10.0, 10.0, Font::Symbol, [0, 0, 0], "α");
        Font::Symbol.can_encode('α')
    });
    assert!(!lacking, "a formula's Greek letters are in the Symbol font");
}

#[test]
fn chinese_in_a_vietnamese_line_keeps_its_own_font() {
    let folder = Folder::new(&[("a.ttf", font_file("Arial", (400, false, 0)))]);
    embedding(with(&folder.0), || {
        let mut doc = PdfDoc::new();
        doc.add_page(300.0, 300.0).text(10.0, 10.0, 10.0, Font::Helvetica, [0, 0, 0], "Huế 顺化 đẹp");
        let file = read(&doc.finish().unwrap());
        assert_eq!(file.texts(), ["Huế 顺化 đẹp"]);
        assert_eq!(file.lines[0].parts.len(), 3);
        assert!((file.width(&file.lines[0]) - text_width(Font::Helvetica, 10.0, "Huế 顺化 đẹp")).abs() < 0.001);
    });
}
