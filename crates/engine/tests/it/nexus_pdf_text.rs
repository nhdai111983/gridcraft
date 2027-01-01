//! NexusOffice: Vietnamese text in an exported PDF: every letter reads back, and stands where the
//! sheet puts it, whichever fonts this computer has.

#[path = "../../../pdf/src/nexus_read_back.rs"]
mod nexus_read_back;

use gridcraft_engine::Session;
use gridcraft_engine::core::Locale;
use nexus_read_back::{File, Line, read};
use serde_json::{Value as Json, json};

fn run(s: &mut Session, commands: &[(&str, Json)]) {
    for (id, params) in commands {
        s.execute(id, params.clone()).unwrap_or_else(|e| panic!("{id}: {e}"));
    }
}

fn bytes(s: &mut Session) -> Vec<u8> {
    let r = s.execute("file.exportPdf", json!({})).unwrap();
    gridcraft_engine::io::base64_decode(r["base64"].as_str().unwrap()).unwrap()
}

/// The line that says `text`.
fn line<'a>(file: &'a File, text: &str) -> &'a Line {
    file.lines.iter().find(|line| file.text(line) == text).unwrap_or_else(|| panic!("no {text:?} in {:?}", file.texts()))
}

fn set(cell: &str, input: &str) -> (&'static str, Json) {
    ("cell.set", json!({"cell": cell, "input": input}))
}

#[test]
fn whatever_prints_reads_back_and_no_standard_font_is_mixed_in() {
    let mut s = Session::new();
    s.new_workbook();
    run(
        &mut s,
        &[
            set("A1", "Họ và tên"),
            set("B1", "Thực lĩnh"),
            set("A2", "Trần Đức Huỳnh"),
            set("B2", "21250000"),
            set("A3", "Plain"),
            set("A4", "Le\u{302}\u{323} Thi\u{323} Mỹ Die\u{302}\u{303}m"),
            ("home.numberFormat", json!({"range": "B2", "code": "#,##0 \"₫\""})),
            ("home.bold", json!({"range": "A1:B1", "on": true})),
            ("home.italic", json!({"range": "A3", "on": true})),
            ("home.columnWidth", json!({"cols": "A:B", "chars": 30})),
            ("insert.chart", json!({"range": "A1:B2", "type": "column", "title": "Biểu đồ lương", "at": "A8", "width": 400, "height": 200})),
            ("insert.textBox", json!({"at": "A25", "width": 300, "height": 50, "text": "Hộp chữ của Ẩn"})),
            ("insert.equation", json!({"latex": "\\text{đườ}=x", "cell": "A30"})),
            ("pageLayout.pageSetup", json!({"header": "&LCông ty Ấn Độ Dương", "footer": "&CTrang &P trên &N, nội bộ"})),
        ],
    );
    let file = read(&bytes(&mut s));
    let texts = file.texts();
    for text in [
        "Họ và tên",
        "Thực lĩnh",
        "Trần Đức Huỳnh",
        "21,250,000 ₫",
        "Plain",
        "Lệ Thị Mỹ Diễm",
        "Biểu đồ lương",
        "Hộp chữ của Ẩn",
        "ờ",
        "Công ty Ấn Độ Dương",
        "Trang 1 trên 1, nội bộ",
    ] {
        assert!(texts.iter().any(|t| t == text), "{text:?} in {texts:?}");
    }
    assert!(file.standard.iter().all(|name| name == "Symbol"), "{:?}", file.standard);
    let font = |text: &str| line(&file, text).parts[0].0.clone();
    assert!(font("Họ và tên") != font("Trần Đức Huỳnh") && font("Plain") != font("Trần Đức Huỳnh"), "bold and italic have faces of their own");
    for (name, font) in file.fonts.values().map(|font| (&font.name, font)) {
        for (code, (bounds, advance)) in &font.glyphs {
            assert!(bounds.is_some() || font.unicode[code].is_whitespace(), "{name} draws {:?}", font.unicode[code]);
            assert!((advance - f32::from(font.widths[code])).abs() < 1.0);
        }
    }
}

#[test]
fn aligned_text_is_measured_in_the_font_it_is_drawn_in() {
    let mut s = Session::new();
    s.new_workbook();
    let long = "Ghi chú: số liệu đã được phòng Nhân sự đối chiếu, mọi thắc mắc xin gửi về trước ngày 05 để điều chỉnh kịp thời";
    run(
        &mut s,
        &[
            ("home.columnWidth", json!({"cols": "A:A", "chars": 30})),
            set("A1", "Thực lĩnh"),
            set("A2", "iiii"),
            set("A3", "Nguyễn Thị Ngọc Ánh"),
            set("A4", "WWWW"),
            set("A5", "Ưng Quỳnh"),
            set("A6", "18500000"),
            set("A7", long),
            set("A8", "Đỗ Hữu Nghĩa bị cắt ở mép ô bên cạnh vì tên rất dài"),
            set("B8", "Ấp"),
            ("home.wrapText", json!({"range": "A7", "on": true})),
            ("home.numberFormat", json!({"range": "A6", "code": "#,##0 \"₫\""})),
            ("selection.set", json!({"range": "A1:A2"})),
            ("home.alignRight", json!({})),
            ("selection.set", json!({"range": "A3:A5"})),
            ("home.alignCenter", json!({})),
        ],
    );
    let file = read(&bytes(&mut s));
    let right = |text: &str| line(&file, text).x + file.width(line(&file, text));
    let middle = |text: &str| line(&file, text).x + file.width(line(&file, text)) / 2.0;
    let near = |a: f32, b: f32| (a - b).abs() < 0.02;
    assert!(near(right("Thực lĩnh"), right("iiii")) && near(right("18,500,000 ₫"), right("iiii")), "one right edge");
    assert!(near(middle("Nguyễn Thị Ngọc Ánh"), middle("WWWW")) && near(middle("Ưng Quỳnh"), middle("WWWW")), "one middle");
    let wrapped: Vec<&Line> = file.lines.iter().filter(|line| long.contains(file.text(line).trim_end()) && !file.text(line).is_empty()).collect();
    assert!(wrapped.len() > 1, "{:?}", file.texts());
    assert_eq!(wrapped.iter().map(|line| file.text(line).trim_end().to_owned()).collect::<Vec<_>>().join(" "), long);
    assert!(wrapped.iter().all(|line| line.x + file.width(line) <= right("iiii") + 0.02), "no line is wider than its cell");
}

#[test]
fn a_sheet_without_such_letters_keeps_the_standard_fonts() {
    let mut s = Session::new();
    s.new_workbook();
    run(&mut s, &[set("A1", "Café"), set("A2", "1200"), ("home.bold", json!({"range": "A1", "on": true}))]);
    let plain = bytes(&mut s);
    let file = read(&plain);
    assert!(file.fonts.is_empty() && file.standard.iter().any(|name| name == "Helvetica-Bold"), "{:?}", file.standard);
    let text = String::from_utf8_lossy(&plain);
    assert!(!text.contains("FontFile2") && !text.contains("FlateDecode") && text.contains("(1200) Tj"));
    // Another sheet's text doesn't matter unless it prints too.
    run(&mut s, &[("home.insertSheet", json!({})), set("A1", "Nguyễn")]);
    assert!(!read(&bytes(&mut s)).fonts.is_empty());
}

#[test]
fn a_text_file_prints_on_the_region_s_paper() {
    let page = |locale: Locale| {
        let mut s = Session::new();
        s.set_locale(locale);
        let csv = gridcraft_engine::io::base64_encode("Họ tên,Lương\nNguyễn Ánh,5\n".as_bytes());
        s.execute("file.open", json!({"base64": csv, "name": "v.csv"})).unwrap();
        assert!(!s.active().unwrap().is_dirty(), "nothing to save");
        read(&bytes(&mut s)).pages[0]
    };
    let (vietnam, america) = (page(Locale::ViVn), page(Locale::EnUs));
    assert!((vietnam.0 - 595.3).abs() < 1.0 && (vietnam.1 - 841.9).abs() < 1.0, "A4: {vietnam:?}");
    assert!((america.0 - 612.0).abs() < 1.0 && (america.1 - 792.0).abs() < 1.0, "Letter: {america:?}");
}

/// On a computer with no fonts the letters are put together from the interface font's.
#[test]
fn without_any_font_installed_every_letter_is_whole_and_fits_its_row() {
    use gridcraft_pdf::nexus_faces::{Embedding, embedding};
    const LETTERS: [&str; 12] =
        ["aàáảãạ", "ăằắẳẵặ", "âầấẩẫậ", "eèéẻẽẹ", "êềếểễệ", "iìíỉĩị", "oòóỏõọ", "ôồốổỗộ", "ơờớởỡợ", "uùúủũụ", "ưừứửữự", "yỳýỷỹỵ"];
    let with = Embedding { fallback: epaint_default_fonts::UBUNTU_LIGHT, compose: str::to_owned, folders: Some(Vec::new()) };
    let all = format!("{0}{1}đĐ₫", LETTERS.concat(), LETTERS.concat().to_uppercase());
    let pdf = embedding(with, || {
        let mut doc = gridcraft_pdf::PdfDoc::new();
        doc.add_page(900.0, 100.0).text(10.0, 50.0, 10.0, gridcraft_pdf::Font::Helvetica, [0, 0, 0], &all);
        doc.finish().unwrap()
    });
    let file = read(&pdf);
    assert_eq!(file.texts(), [all]);
    let font = file.fonts.values().next().unwrap();
    let bounds = |c: char| font.glyphs[&u16::try_from(u32::from(c)).unwrap()].0.unwrap_or_else(|| panic!("{c} is blank"));
    for group in LETTERS.iter().flat_map(|group| [(*group).to_owned(), group.to_uppercase()]) {
        let letters: Vec<char> = group.chars().collect();
        let plain = bounds(letters[0]);
        for tone in &letters[1..5] {
            let toned = bounds(*tone);
            // An i has its dot where the tone goes.
            assert!(toned[3] > plain[3] || letters[0] == 'i', "{tone} has its tone");
            assert!(toned[3] <= 1000.0, "{tone} is no taller than a row: {toned:?}");
        }
        // A small y has it beside its tail, the others under the letter.
        let dotted = bounds(letters[5]);
        assert!(if letters[0] == 'y' { dotted != plain } else { dotted[1] < plain[1].min(0.0) }, "{} has its dot", letters[5]);
    }
}
