//! NexusOffice: real faces for a document whose text the standard PDF fonts can't show.
//!
//! The standard fonts end at Western European letters, so Vietnamese came out as boxes. A document
//! is first drawn while [`watching`]: when a letter past those turns up, it is drawn again with
//! [`embedding`] on, and then every Latin letter in it, measured or drawn, is from a face that is
//! embedded in the file. A document without such a letter keeps the standard fonts.
//!
//! What is on belongs to the thread that draws, so that everything that measures text, however far
//! from the page, measures it in the face it will be drawn in.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use skrifa::instance::{Location, LocationRef, Size};
use skrifa::outline::DrawSettings;
use skrifa::raw::TableProvider as _;
use skrifa::{FontRef, GlyphId, MetadataProvider as _};

use crate::nexus_fonts::{self, Installed};
use crate::nexus_truetype::Outline;
use crate::{Font, needs_cid};

/// How far an upright face is slanted for italics, and how thick its letters are outlined for bold
/// (in 1/1000 em), where a family has no such face.
const SLANT: f32 = 0.212_556_56;
pub(crate) const EMBOLDEN: f32 = 30.0;

/// What a document is drawn with when its text needs more than the standard fonts.
pub struct Embedding {
    /// A font file with the Latin letters, for a computer with no better one. Vietnamese letters
    /// it lacks are composed from the ones it has.
    pub fallback: &'static [u8],
    /// Canonical composition (NFC): a letter typed with separate marks is drawn as one.
    pub compose: fn(&str) -> String,
    /// Where to look for fonts instead of where the system keeps them.
    pub folders: Option<Vec<PathBuf>>,
}

enum Mode {
    Off,
    /// The standard fonts are used; `true` once they couldn't show a letter.
    Watching(bool),
    On(Box<Registry>),
}

thread_local! {
    static MODE: RefCell<Mode> = const { RefCell::new(Mode::Off) };
}

/// Puts the mode from before back, also when drawing ends early.
struct Back(Mode);

impl Back {
    fn after(mode: Mode) -> Self {
        Self(MODE.replace(mode))
    }
}

impl Drop for Back {
    fn drop(&mut self) {
        MODE.set(std::mem::replace(&mut self.0, Mode::Off));
    }
}

/// Runs `draw` with the standard fonts, and tells whether they lacked a letter an embedded face has.
pub fn watching<R>(draw: impl FnOnce() -> R) -> (R, bool) {
    let _back = Back::after(Mode::Watching(false));
    let drawn = draw();
    (drawn, MODE.with_borrow(|mode| matches!(mode, Mode::Watching(true))))
}

/// Runs `draw` with every Latin letter in a face to embed.
pub fn embedding<R>(with: Embedding, draw: impl FnOnce() -> R) -> R {
    let _back = Back::after(Mode::On(Box::new(Registry::new(with))));
    draw()
}

/// Runs `draw` with the standard fonts' widths: an Arabic line sets its Latin parts in those.
pub(crate) fn plainly<R>(draw: impl FnOnce() -> R) -> R {
    let _back = Back::after(Mode::Off);
    draw()
}

/// Whether a letter or mark is one that Latin faces have and the standard fonts may not: Latin,
/// Greek and Cyrillic letters, combining marks and currency signs.
pub fn is_latin_face_letter(c: char) -> bool {
    matches!(u32::from(c), 0x100..=0x2AF | 0x300..=0x36F | 0x370..=0x52F | 0x1E00..=0x1FFF | 0x20A0..=0x20CF) && needs_cid(c)
}

/// Whether `text` has a letter that makes a document need [`embedding`].
pub fn needs_embedding(text: &str) -> bool {
    !text.is_ascii() && text.chars().any(is_latin_face_letter)
}

/// Notes, while watching, that `text` was to be shown in `font`. The Symbol font has the Greek letters
/// of a formula itself.
pub(crate) fn note(font: Font, text: &str) {
    if font != Font::Symbol && needs_embedding(text) {
        MODE.with_borrow_mut(|mode| {
            if let Mode::Watching(wanted) = mode {
                *wanted = true;
            }
        });
    }
}

fn with_registry<R>(f: impl FnOnce(&mut Registry) -> R) -> Option<R> {
    MODE.with_borrow_mut(|mode| match mode {
        Mode::On(registry) => Some(f(registry)),
        _ => None,
    })
}

/// The number of the family `name` while embedding.
pub(crate) fn family(name: &str) -> Option<u16> {
    with_registry(|r| r.family(name))
}

/// The number of a style of the family numbered `family`.
pub(crate) fn styled(family: u16, bold: bool, italic: bool) -> Option<u16> {
    with_registry(|r| r.styled(family, bold, italic))
}

/// The face `font` is drawn in while embedding.
fn face(font: Font) -> Option<(u16, Arc<Face>)> {
    with_registry(|r| r.face(font)).flatten()
}

/// `text` as it is drawn while embedding: composed, with one blank for a tab.
fn composed(text: &str) -> String {
    let marks = text.chars().any(|c| ('\u{300}'..='\u{36F}').contains(&c));
    let text = if marks { with_registry(|r| (r.with.compose)(text)).unwrap_or_else(|| text.to_owned()) } else { text.to_owned() };
    text.chars()
        .map(|c| match c {
            '\t' | '\n' | '\r' | '\u{85}' | '\u{2028}' | '\u{2029}' => ' ',
            c if c.is_control() => '?',
            c => c,
        })
        .collect()
}

/// Part of a line in one font.
pub(crate) enum Run {
    Face {
        number: u16,
        face: Arc<Face>,
        text: String,
    },
    /// Characters no Latin face has (Chinese, say).
    Cid(String),
}

/// `text` split by what it is drawn in, or `None` when `font` isn't embedded.
pub(crate) fn runs(font: Font, text: &str) -> Option<Vec<Run>> {
    let (main, main_face) = face(font)?;
    let text = composed(text);
    let mut out: Vec<Run> = Vec::new();
    for c in text.chars() {
        let (number, c) = with_registry(|r| r.holder(main, c))?;
        match (number, out.last_mut()) {
            (Some(n), Some(Run::Face { number, text, .. })) if *number == n => text.push(c),
            (None, Some(Run::Cid(text))) => text.push(c),
            (Some(n), _) => {
                let face = if n == main { main_face.clone() } else { with_registry(|r| r.faces.get(usize::from(n)).cloned())?? };
                out.push(Run::Face { number: n, face, text: c.to_string() });
            }
            (None, _) => out.push(Run::Cid(c.to_string())),
        }
    }
    Some(out)
}

/// The width of `text` in 1/1000 em while embedding: the sum of the widths the file states.
pub(crate) fn width(font: Font, text: &str) -> Option<u64> {
    let runs = runs(font, text)?;
    Some(
        runs.iter()
            .map(|run| match run {
                Run::Face { face, text, .. } => text.chars().map(|c| u64::from(face.width(c))).sum(),
                Run::Cid(text) => text.chars().count() as u64 * u64::from(crate::CID_WIDTH),
            })
            .sum(),
    )
}

/// The width of one character, when it is drawn as it stands.
pub(crate) fn char_width(font: Font, c: char) -> Option<u16> {
    let (main, _) = face(font)?;
    let c = composed(c.encode_utf8(&mut [0; 4])).chars().next()?;
    with_registry(|r| {
        let (number, c) = r.holder(main, c);
        number.and_then(|n| r.faces.get(usize::from(n))).map_or(crate::CID_WIDTH, |face| face.width(c))
    })
}

/// Whether `font` has a glyph for `c` of its own while embedding.
pub(crate) fn has(font: Font, c: char) -> Option<bool> {
    face(font).map(|(_, face)| face.has(c))
}

/// Whether the width of `text` is the sum of its characters': with marks to compose it isn't.
pub(crate) fn is_char_sum(text: &str) -> bool {
    !text.chars().any(|c| ('\u{300}'..='\u{36F}').contains(&c)) || with_registry(|_| ()).is_none()
}

/// How high the tallest Vietnamese capitals of `font` reach, in em, while embedding.
pub fn tallest(font: Font) -> Option<f32> {
    face(font).map(|(_, face)| face.tallest)
}

struct Registry {
    with: Embedding,
    catalog: Option<Vec<Installed>>,
    families: Vec<String>,
    styles: HashMap<(u16, bool, bool), u16>,
    faces: Vec<Arc<Face>>,
    /// The faces of the fallback font, by style.
    bundled: HashMap<(bool, bool), u16>,
}

impl Registry {
    fn new(with: Embedding) -> Self {
        let catalog = with.folders.as_ref().map(|folders| nexus_fonts::scan(folders));
        Self { with, catalog, families: Vec::new(), styles: HashMap::new(), faces: Vec::new(), bundled: HashMap::new() }
    }

    fn family(&mut self, name: &str) -> u16 {
        let name = name.trim().to_lowercase();
        let at = self.families.iter().position(|known| *known == name).unwrap_or_else(|| {
            self.families.push(name);
            self.families.len() - 1
        });
        u16::try_from(at).unwrap_or(0)
    }

    fn face(&mut self, font: Font) -> Option<(u16, Arc<Face>)> {
        let number = match font {
            Font::Symbol => return None,
            Font::Embedded(number) => number,
            font => {
                let (name, bold, italic) = standing_for(font);
                let family = self.family(name);
                self.styled(family, bold, italic)
            }
        };
        self.faces.get(usize::from(number)).map(|face| (number, face.clone()))
    }

    fn styled(&mut self, family: u16, bold: bool, italic: bool) -> u16 {
        if let Some(number) = self.styles.get(&(family, bold, italic)) {
            return *number;
        }
        let name = self.families.get(usize::from(family)).cloned().unwrap_or_default();
        let found = candidates(&name).into_iter().find_map(|name| {
            let installed = match &self.catalog {
                Some(catalog) => nexus_fonts::best(catalog, &name, bold, italic).cloned(),
                None => nexus_fonts::find(&name, bold, italic),
            }?;
            // Two families that end in the same face share it.
            let source = (installed.path.clone(), installed.index, bold, italic);
            if let Some(at) = self.faces.iter().position(|face| face.source.as_ref() == Some(&source)) {
                return u16::try_from(at).ok();
            }
            let mut face = Face::new(nexus_fonts::read(&installed.path)?, &installed, bold, italic)?;
            face.source = Some(source);
            self.add(face)
        });
        let number = found.unwrap_or_else(|| self.bundled(bold, italic));
        self.styles.insert((family, bold, italic), number);
        number
    }

    fn add(&mut self, face: Face) -> Option<u16> {
        let number = u16::try_from(self.faces.len()).ok()?;
        self.faces.push(Arc::new(face));
        Some(number)
    }

    fn bundled(&mut self, bold: bool, italic: bool) -> u16 {
        if let Some(number) = self.bundled.get(&(bold, italic)) {
            return *number;
        }
        let face = Face::composing(self.with.fallback, bold, italic);
        let number = self.add(face).unwrap_or(0);
        self.bundled.insert((bold, italic), number);
        number
    }

    /// The face that draws `c` in a line set in the face `main`, and the character drawn: `None`
    /// for one no Latin face has.
    fn holder(&mut self, main: u16, c: char) -> (Option<u16>, char) {
        let Some(face) = self.faces.get(usize::from(main)) else { return (None, c) };
        if face.has(c) {
            return (Some(main), c);
        }
        // A blank of another width, where the face has none of its own.
        if c.is_whitespace() && !needs_cid(c) {
            return (Some(main), ' ');
        }
        let (bold, italic) = (face.bold, face.italic);
        let other = self.bundled(bold, italic);
        if self.faces.get(usize::from(other)).is_some_and(|face| face.has(c)) {
            return (Some(other), c);
        }
        if needs_cid(c) { (None, c) } else { (Some(main), '?') }
    }
}

/// The family and style a standard font stands for.
fn standing_for(font: Font) -> (&'static str, bool, bool) {
    const SANS: &str = "arial";
    const SERIF: &str = "times new roman";
    const MONO: &str = "courier new";
    match font {
        Font::Helvetica | Font::Symbol | Font::Embedded(_) => (SANS, false, false),
        Font::HelveticaBold => (SANS, true, false),
        Font::HelveticaOblique => (SANS, false, true),
        Font::HelveticaBoldOblique => (SANS, true, true),
        Font::TimesRoman => (SERIF, false, false),
        Font::TimesBold => (SERIF, true, false),
        Font::TimesItalic => (SERIF, false, true),
        Font::TimesBoldItalic => (SERIF, true, true),
        Font::Courier => (MONO, false, false),
        Font::CourierBold => (MONO, true, false),
        Font::CourierOblique => (MONO, false, true),
        Font::CourierBoldOblique => (MONO, true, true),
    }
}

/// The families to try for `name` (in lower case), best first: itself, those with the same widths,
/// then the usual ones of its kind.
fn candidates(name: &str) -> Vec<String> {
    const SAME_WIDTHS: &[(&str, &[&str])] = &[
        ("calibri", &["carlito"]),
        ("cambria", &["caladea"]),
        ("georgia", &["gelasio"]),
        ("arial narrow", &["liberation sans narrow"]),
        ("arial", &["arimo", "liberation sans"]),
        ("helvetica", &["arial", "arimo", "liberation sans"]),
        ("times", &["times new roman", "tinos", "liberation serif"]),
        ("times new roman", &["tinos", "liberation serif"]),
        ("courier", &["courier new", "cousine", "liberation mono"]),
        ("courier new", &["cousine", "liberation mono"]),
    ];
    let usual: &[&str] = match crate::Font::standard_family_for(name) {
        crate::Family::Serif => &["times new roman", "tinos", "liberation serif", "noto serif", "dejavu serif"],
        crate::Family::Mono => &["courier new", "cousine", "liberation mono", "consolas", "menlo", "noto sans mono", "dejavu sans mono"],
        _ => &["arial", "arimo", "liberation sans", "segoe ui", "helvetica neue", "noto sans", "roboto", "dejavu sans"],
    };
    let same = SAME_WIDTHS.iter().find(|(of, _)| *of == name).map_or(&[] as &[&str], |(_, same)| same);
    let mut out: Vec<String> = Vec::new();
    for family in std::iter::once(name).filter(|name| !name.is_empty()).chain(same.iter().copied()).chain(usual.iter().copied()) {
        if !out.iter().any(|known| known == family) {
            out.push(family.to_owned());
        }
    }
    out
}

/// A glyph of a face: its number in the font and its width in 1/1000 em. Number 0 with a width is a
/// letter composed from others.
#[derive(Clone, Copy, Default)]
struct Slot {
    glyph: u16,
    width: u16,
}

/// A face to embed.
pub(crate) struct Face {
    bytes: std::borrow::Cow<'static, [u8]>,
    index: u32,
    location: Location,
    /// By UTF-16 unit.
    slots: Vec<Slot>,
    pub(crate) units_per_em: u16,
    pub(crate) name: String,
    pub(crate) ascent: f32,
    pub(crate) descent: f32,
    pub(crate) serif: bool,
    pub(crate) mono: bool,
    pub(crate) bold: bool,
    pub(crate) italic: bool,
    /// Drawn with an outline, as the family has no bold face.
    pub(crate) emboldened: bool,
    slant: f32,
    tallest: f32,
    source: Option<(PathBuf, u32, bool, bool)>,
}

/// Every Vietnamese letter past ASCII, in lower case and in capitals.
pub(crate) fn vietnamese_letters() -> impl Iterator<Item = char> {
    VOWELS.chars().filter(|c| !c.is_ascii()).chain(['đ']).flat_map(|c| [Some(c), c.to_uppercase().next()].into_iter().flatten())
}

/// The vowels, each with no tone and then the five: grave, acute, hook, tilde, dot below.
const VOWELS: &str = "aàáảãạăằắẳẵặâầấẩẫậeèéẻẽẹêềếểễệiìíỉĩịoòóỏõọôồốổỗộơờớởỡợuùúủũụưừứửữựyỳýỷỹỵ";

impl Face {
    /// The face `installed` in the file `bytes`, or `None` when it can't be used here: damaged, not
    /// allowed in documents, or without the Vietnamese letters.
    fn new(bytes: Vec<u8>, installed: &Installed, bold: bool, italic: bool) -> Option<Self> {
        let weight = if installed.any_weight { Some(if bold { 700.0 } else { 400.0 }) } else { None };
        let mut face = Self::read(bytes.into(), installed.index, weight)?;
        face.emboldened = bold && weight.is_none() && installed.weight < 600;
        face.slant = if italic && !installed.italic { SLANT } else { 0.0 };
        (face.bold, face.italic) = (bold, italic);
        let usable =
            (' '..='~').chain(vietnamese_letters()).all(|c| face.has(c)) && ['a', 'ễ', 'Đ'].iter().all(|c| face.outline(*c).bounds().is_some());
        usable.then(|| face.measured())
    }

    /// The font the app comes with, its missing Vietnamese letters composed.
    fn composing(bytes: &'static [u8], bold: bool, italic: bool) -> Self {
        let mut face = Self::read(bytes.into(), 0, None).unwrap_or_else(|| Self {
            bytes: (&[] as &[u8]).into(),
            index: 0,
            location: Location::default(),
            slots: Vec::new(),
            units_per_em: 1000,
            name: "Sans".into(),
            ascent: 800.0,
            descent: -200.0,
            serif: false,
            mono: false,
            bold,
            italic,
            emboldened: false,
            slant: 0.0,
            tallest: 1.0,
            source: None,
        });
        (face.bold, face.italic, face.emboldened) = (bold, italic, bold);
        face.slant = if italic { SLANT } else { 0.0 };
        for c in vietnamese_letters().chain(['₫']).collect::<Vec<_>>() {
            if !face.has(c)
                && let Some(base) = parts(c).map(|(base, _)| base).or((c == '₫').then_some('đ'))
                && let Some(width) = face.slot(base).map(|slot| slot.width)
                && let Some(slot) = face.slots.get_mut(c as usize)
            {
                *slot = Slot { glyph: 0, width };
            }
        }
        face.measured()
    }

    fn measured(mut self) -> Self {
        let top = ['Ấ', 'Ẩ', 'Ắ', 'Ẳ', 'Ẵ', 'Ỗ', 'Ổ'].iter().filter_map(|c| self.outline(*c).bounds()).fold(0.0_f32, |top, b| top.max(b[3]));
        self.tallest = (top / f32::from(self.units_per_em)).clamp(0.8, 1.6);
        self
    }

    fn read(bytes: std::borrow::Cow<'static, [u8]>, index: u32, weight: Option<f32>) -> Option<Self> {
        let font = FontRef::from_index(&bytes, index).ok()?;
        if !may_embed(&font) {
            return None;
        }
        let units_per_em = font.head().ok()?.units_per_em();
        if !(16..=16_384).contains(&units_per_em) {
            return None;
        }
        let location = font.axes().location(weight.map(|weight| ("wght", weight)));
        let metrics = font.metrics(Size::unscaled(), &location);
        let widths = font.glyph_metrics(Size::unscaled(), &location);
        let mut slots = vec![Slot::default(); 0x1_0000];
        for (c, glyph) in font.charmap().mappings() {
            let (Ok(glyph), Some(slot)) = (u16::try_from(glyph.to_u32()), slots.get_mut(c as usize)) else { continue };
            let width = widths.advance_width(GlyphId::from(glyph)).unwrap_or(0.0) * 1000.0 / f32::from(units_per_em);
            *slot = Slot { glyph, width: width.round().clamp(0.0, 10_000.0) as u16 };
        }
        let name = |id| font.localized_strings(id).english_or_first().map(|s| s.to_string());
        let name = name(skrifa::string::StringId::POSTSCRIPT_NAME).or_else(|| name(skrifa::string::StringId::FAMILY_NAME)).unwrap_or_default();
        let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-').take(64).collect();
        let (serif, mono) = match Font::standard_family_for(&name) {
            crate::Family::Serif => (true, false),
            crate::Family::Mono => (false, true),
            _ => (false, false),
        };
        let (ascent, descent) = (metrics.ascent, metrics.descent);
        Some(Self {
            index,
            location,
            slots,
            units_per_em,
            name: if name.is_empty() { "Font".into() } else { name },
            ascent,
            descent,
            serif,
            mono,
            bold: false,
            italic: false,
            emboldened: false,
            slant: 0.0,
            tallest: 1.0,
            source: None,
            bytes,
        })
    }

    fn slot(&self, c: char) -> Option<Slot> {
        self.slots.get(c as usize).copied().filter(|slot| slot.glyph != 0 || slot.width != 0)
    }

    pub(crate) fn has(&self, c: char) -> bool {
        self.slot(c).is_some()
    }

    /// The width of `c` in 1/1000 em; what is drawn adds up to exactly these.
    pub(crate) fn width(&self, c: char) -> u16 {
        self.slot(c).map_or(0, |slot| slot.width)
    }

    /// The outline of `c` in font units, as it is drawn; empty for a blank.
    pub(crate) fn outline(&self, c: char) -> Outline {
        let outline = match self.slot(c) {
            Some(Slot { glyph: 0, .. }) => self.compose(c),
            Some(Slot { glyph, .. }) => self.glyph(glyph),
            None => Outline::default(),
        };
        if self.slant == 0.0 { outline } else { outline.slanted(self.slant) }
    }

    fn glyph(&self, glyph: u16) -> Outline {
        let mut outline = Outline::default();
        let Ok(font) = FontRef::from_index(&self.bytes, self.index) else { return outline };
        let Some(glyph) = font.outline_glyphs().get(GlyphId::from(glyph)) else { return outline };
        let settings = DrawSettings::unhinted(Size::unscaled(), LocationRef::from(&self.location));
        if glyph.draw(settings, &mut outline).is_err() || outline.full() {
            return Outline::default();
        }
        outline
    }

    /// The outline of a letter in the font, upright.
    fn letter(&self, c: char) -> Outline {
        self.slot(c).filter(|slot| slot.glyph != 0).map(|slot| self.glyph(slot.glyph)).unwrap_or_default()
    }

    /// What the letter `accented` has more than `plain`: its mark.
    fn mark(&self, accented: char, plain: char) -> Outline {
        let (all, base) = (self.letter(accented), self.letter(plain));
        Outline::of(all.contours.into_iter().filter(|contour| !base.contours.contains(contour)).collect())
    }

    /// A Vietnamese letter the font lacks, put together from the letters and signs it has: the
    /// letter with its hat, and the tone over or under it.
    fn compose(&self, c: char) -> Outline {
        let em = f32::from(self.units_per_em);
        if c == '₫' {
            let letter = self.letter('đ');
            let Some([left, _, right, _]) = letter.bounds() else { return letter };
            let (top, bottom) = (-0.08 * em, -0.14 * em);
            let bar = vec![(left, bottom, true), (left, top, true), (right, top, true), (right, bottom, true)];
            return letter.with(Outline::of(vec![bar]));
        }
        let Some((base, tone)) = parts(c) else { return Outline::default() };
        let capital = c.is_uppercase();
        let plain = if capital { 'A' } else { 'a' };
        let pick = |small: char, large: char| if capital { large } else { small };
        // Over an i the tone takes the dot's place.
        let letter = self.letter(if base == 'i' && tone != Tone::Dot && self.has('ı') { 'ı' } else { base });
        let mark = match tone {
            Tone::Grave => self.mark(pick('à', 'À'), plain),
            Tone::Acute => self.mark(pick('á', 'Á'), plain),
            Tone::Tilde => self.mark(pick('ã', 'Ã'), plain),
            Tone::Dot => self.letter('.'),
            // The upper part of a small question mark.
            Tone::Hook => {
                let sign = self.letter('?');
                let high = sign.contours.into_iter().max_by(|a, b| {
                    let top = |contour: &[(f32, f32, bool)]| contour.iter().fold(f32::MIN, |top, point| top.max(point.1));
                    top(a).total_cmp(&top(b))
                });
                let hook = Outline::of(high.into_iter().collect());
                let height = hook.bounds().map_or(1.0, |[_, d, _, u]| (u - d).max(1.0));
                let hook = hook.placed(0.18 * em / height, 0.0, 0.0);
                // Made small its line is thin: a few copies side by side are as thick as the others.
                let side = 0.022 * em;
                [(0.0, side), (side, 0.0), (side, side)].iter().fold(hook.clone(), |all, (dx, dy)| all.with(hook.clone().placed(1.0, *dx, *dy)))
            }
        };
        let (Some([left, bottom, right, top]), Some([ml, md, mr, mu])) = (letter.bounds(), mark.bounds()) else { return letter };
        // The horn of ơ and ư is beside the letter: the tone stands over the letter alone.
        let plain_width = self.letter(hornless(base)).bounds().map_or(right - left, |[l, _, r, _]| r - l);
        let middle = left + plain_width.min(right - left) / 2.0 - (ml + mr) / 2.0;
        // A tone in the bowl of a breve needs less room than one over a letter.
        let gap = if matches!(base, 'ă' | 'Ă') { 0.02 } else { 0.055 } * em;
        // On a pointed hat the tone stands at its right, which keeps the letter in its line.
        let pointed = matches!(base, 'â' | 'ê' | 'ô' | 'Â' | 'Ê' | 'Ô') && matches!(tone, Tone::Grave | Tone::Acute | Tone::Hook);
        let (dx, dy) = match tone {
            // Beside the tail of a y.
            Tone::Dot if base == 'y' => (middle + 0.18 * em, -gap - mu),
            Tone::Dot => (middle, bottom.min(0.0) - 0.055 * em - mu),
            _ if pointed => (middle + 0.21 * em, top - 0.09 * em - md),
            _ => (middle, top + gap - md),
        };
        self.within_the_line(letter.with(mark.placed(1.0, dx, dy)))
    }

    /// A capital with two marks made no taller than a line has room for: what stands over the letter is
    /// made lower, as faces drawn with Vietnamese in mind do.
    fn within_the_line(&self, outline: Outline) -> Outline {
        let Some([_, _, _, capital]) = self.letter('H').bounds() else { return outline };
        let most = 0.98 * f32::from(self.units_per_em);
        let top = outline.bounds().map_or(0.0, |bounds| bounds[3]);
        if top <= most || capital >= most {
            return outline;
        }
        let lower = |y: f32| if y > capital { capital + (y - capital) * (most - capital) / (top - capital) } else { y };
        Outline::of(outline.contours.into_iter().map(|contour| contour.into_iter().map(|(x, y, on)| (x, lower(y), on)).collect()).collect())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Grave,
    Acute,
    Hook,
    Tilde,
    Dot,
}

/// The letter without its tone, and the tone.
fn parts(c: char) -> Option<(char, Tone)> {
    let small = c.to_lowercase().next()?;
    let at = VOWELS.chars().position(|v| v == small)?;
    let tone = [Tone::Grave, Tone::Acute, Tone::Hook, Tone::Tilde, Tone::Dot].get((at % 6).checked_sub(1)?).copied()?;
    let base = VOWELS.chars().nth(at - at % 6)?;
    Some((if c.is_uppercase() { base.to_uppercase().next()? } else { base }, tone))
}

fn hornless(c: char) -> char {
    match c {
        'ơ' => 'o',
        'ư' => 'u',
        'Ơ' => 'O',
        'Ư' => 'U',
        other => other,
    }
}

/// Whether the font's licence bits let its outlines go into a document as a subset.
///
/// The rules are upstream GridCraft's, for the faces of shaped scripts: a restricted font is never
/// embedded, and one that forbids subsets or outlines isn't either. From version 3 of the table
/// exactly one permission may be set; before it, the least restrictive one counts.
fn may_embed(font: &FontRef<'_>) -> bool {
    font.os2().map_or(true, |os2| subset_allowed(os2.version(), os2.fs_type()))
}

pub(crate) fn subset_allowed(version: u16, fs_type: u16) -> bool {
    const RESTRICTED: u16 = 0x0002;
    const PREVIEW_AND_PRINT: u16 = 0x0004;
    const EDITABLE: u16 = 0x0008;
    const NO_SUBSETTING: u16 = 0x0100;
    const BITMAP_ONLY: u16 = 0x0200;
    if fs_type & (NO_SUBSETTING | BITMAP_ONLY) != 0 {
        return false;
    }
    let usage = fs_type & 0x000F;
    if version >= 3 {
        return matches!(usage, 0 | PREVIEW_AND_PRINT | EDITABLE);
    }
    usage & (PREVIEW_AND_PRINT | EDITABLE) != 0 || usage & RESTRICTED == 0
}
