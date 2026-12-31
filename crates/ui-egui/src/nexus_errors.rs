//! NexusOffice: error and notice text in the interface language.
//!
//! The engine's errors and the file readers' warnings are English, and many carry a value (a file
//! name, a cell, a command id), so the exact catalogue lookup in [`Language::tr`] never matches
//! them. Message boxes, toasts and the info bar show them through [`tr_error`] and [`tr_warning`],
//! which try, in order:
//!
//! 1. text marked [`verbatim`] (a workbook's own data-validation message), shown as it is;
//! 2. a list of paragraphs (the import warnings of `file.open`), one paragraph at a time;
//! 3. a disabled command (`command `id` is not available right now: {reason}`): the reason alone;
//! 4. the catalogue row for the text itself;
//! 5. a row for one of [`TEMPLATES`], with its values read back by [`crate::i18n::unfill`];
//! 6. in Vietnamese, a file-system error (`{path}: … (os error 32)`) by its kind.
//!
//! In Vietnamese, text that is still English after that is never shown: the message box says
//! that the action failed (a notice, that some content was handled differently) and the English
//! goes to the log. Other languages keep upstream's behaviour: the untranslated English.

use crate::i18n::{Language, brand, unfill};

/// Marks text that is the workbook's own (a data-validation alert's message): never translated,
/// never replaced. [`tr_error`] and [`tr_warning`] drop the mark.
const VERBATIM: char = '\u{2063}';

/// `text` marked to be shown as it is (see [`VERBATIM`]).
pub fn verbatim(text: &str) -> String {
    format!("{VERBATIM}{text}")
}

/// Shown in Vietnamese instead of an error that has no translation.
pub const UNKNOWN_ERROR: &str = "Nexus Sheet couldn't complete this action.";
/// Shown in Vietnamese instead of an import warning or notice that has no translation.
pub const UNKNOWN_WARNING: &str = "Some content in the file was handled differently.";
/// Shown in Vietnamese instead of a question (overwrite, run a macro) that has no translation.
pub const UNKNOWN_QUESTION: &str = "Nexus Sheet needs your confirmation to go on.";

/// English messages with values in them, as the engine, the file readers and the interface
/// write them. More specific templates come first: the first one whose shape fits and that the
/// language translates is used. Each has a row in the catalogue (`i18n/vi.rs`).
///
/// Placeholders that hold a message of their own (`detail`, `reason`, `error`) are translated in
/// turn; `what` is an interface word (Sorting, Filtering) or a reason that may have a translation
/// of its own, and is shown as it is when it has none; `n_…` is a number with grouped digits,
/// written with the language's separator; `signature` is a function's syntax,
/// written with the language's argument separator. Other values (file and sheet names, cells,
/// counts) are shown as they are.
pub const TEMPLATES: &[&str] = &[
    // Protection.
    "{what} isn't allowed on this protected sheet (Review › Unprotect Sheet).",
    "The range \"{title}\" needs its password before it can be changed (Review › Allow Edit Ranges).",
    // Find and Replace.
    "We couldn't find what you were looking for: {what_text}",
    "All done. We made {count} replacements.",
    "{count} cell(s) found",
    // Web pages opened as workbooks.
    "'{name}' is a web page (HTML), not a workbook in the format its name says: its table was opened as a sheet. Save as .xlsx to keep your changes.",
    "This page has more than {count} tables. The first {count2} are open; the rest are not in the workbook.",
    "Duplicate rows removed: {n_removed}. Rows left: {n_left}.",
    "The replacement makes the text of {cell} too long.",
    // Formulas: the wrapper, then the parser's details, specific ones first.
    "There's a problem with this formula: {detail}",
    "{name} has too few arguments. Use {signature}",
    "{name} has too many arguments. Use {signature}",
    "unexpected character `{ch}`",
    "expected `,` or `)`, found {found}",
    "expected a reference after the sheet name, found {found}",
    "expected a number in array, found {found}",
    "array constants may only contain constants, found {found}",
    "expected `,`, `;` or `}`, found {found}",
    "expected {expected}, found {found}",
    "bad number `{text}`",
    "number too large `{text}`",
    "formula is longer than {max} characters",
    "unexpected `{word}`",
    "unexpected {token}",
    // Files.
    "We can't open '{name}': the encrypted file is damaged ({detail_text}).",
    "'{name}' uses {scheme} encryption, which Nexus Sheet can't open yet. Remove the password in Excel and try again.",
    "'{name}' is a legacy binary file but not an Excel workbook (no workbook stream). Nexus Sheet can't open it.",
    "We can't open '{name}': {detail}",
    "We can't import '{name}': {detail}",
    "{name}: unknown file format. Save as .xlsx, .csv, .tsv, .json or .html.",
    "{path}: only regular files can be opened",
    "The data is too large to import ({max} cells at most).",
    "Links of type \"{scheme}:\" aren't opened. Only http, https and mailto links are allowed.",
    "internal error in `{command}` (the workbook was kept as it was): {detail_text}",
    // The selection as a picture.
    "The selection is too large for a picture ({width} × {height} pixels). Select fewer cells.",
    "The picture couldn't be written: {detail_text}",
    "not a range: `{text}`",
    // Damaged files.
    "Lost: everything on sheet \"{sheet}\".",
    "Lost: row {from} of sheet \"{sheet}\", or a part of it.",
    "Lost: rows {from} to {to} of sheet \"{sheet}\".",
    "Lost: what sheet \"{sheet}\" held from row {from} on.",
    "Lost: the text of {cells} cells on sheet \"{sheet}\", the first at {first}.",
    "Lost: what sheet \"{sheet}\" had around its cells (merged cells, conditional formats, validation, drawings), all or some.",
    "Sheet \"{sheet}\" was read, but some of its values may be wrong: its checksum doesn't match.",
    "Lost: the part {part} (a drawing, chart, picture, table or comments).",
    "{more} more losses are not listed here.",
    "{path} is damaged; open it by itself first to see what can be read",
    // Text files with more than a sheet holds.
    "It has {n_rows} rows. The first {n_open} are in the workbook; the last {n_left} are not.",
    "Rows with data past column {col}, the last one of a sheet: {n_wide}. That data is not in the workbook.",
    "{path} holds more than one sheet can; open it by itself first to see what fits",
    // Import warnings.
    "{count} additional import warnings.",
    "Excel 2010 conditional format extension \"{kind}\" was partly skipped (only its solid fill is kept)",
    "Excel 2010 conditional format extension \"{kind}\" was skipped",
    "conditional format type \"{kind}\" is not supported",
    "an embedded object ({kind}) was skipped ({part}, object {n})",
    "grouped shapes are not supported and were skipped ({part}, object {n})",
    "a histogram, waterfall, treemap… chart without its chart part was skipped ({part}, object {n})",
    "chart {target} has no supported plot and was skipped",
    "macros (VBA project) could not be read and were dropped: {detail_text}",
    "column {col}: every date is ambiguous, so it was read month first ({example})",
    "column {col}: it holds both day-first and month-first dates ({day} and {month}), so its dates stay text",
    // PivotTables.
    "A calculated field can't use {function}: it builds an array.",
    "A PivotTable can have at most {max} row and column fields.",
    "A PivotTable can have at most {max} value fields.",
    "A PivotTable can have at most {max} calculated fields.",
    "A PivotTable report can have at most {max} value cells.",
    "There's no field named '{name}'.",
    "no sheet named `{name}`",
    "not a cell: `{text}`",
    // Data Analysis, Solver, Go To, names, scenarios, buttons and the macro runner.
    "Enter the known variance `{key}` (a positive number).",
    "Fourier Analysis needs 1, 2, 4, 8 … {max} input values (a power of two).",
    "Input X range must have {max} columns or fewer.",
    "Random Number Generation writes at most {max} numbers.",
    "Sampling takes at most {max} samples.",
    "The number of trials must be at most {max}.",
    "The output range {range} already holds data; pass overwrite: true to replace it.",
    "The range {range} already holds data ({cell} isn't empty); pass overwrite: true to replace it.",
    "A button can't run {id}: {what}.",
    "'{name}' can't run {id}: {what}.",
    "Run {id} from '{name}'? It {what}.",
    "Go To selects at most {max} areas.",
    "The timeline must hold numbers or dates ({cell} isn't one).",
    "There's no name \"{name}\" to paste.",
    "No {what} cells.",
    "A macro called '{name}' already exists. Pass `replace: true` to replace it.",
    "A macro called '{name}' already exists.",
    "There is no macro called '{name}'.",
    "Too many constraints (at most {max} cells).",
    "Too many constraints (at most {max}).",
    "Too many variable cells (at most {max}).",
    "The range is too large for a saved model (at most {max} cells).",
    "The saved model's options fill {range}, but {what}; choose another place to save it.",
    "The saved model's options need {width} cells to the right from {cell}; choose another place to save it.",
    "{cell} is a cell of the model",
    "{cell} holds the values of another formula",
    "{cell} isn't empty",
    "A scenario named '{name}' already exists on this sheet.",
    "Macro '{name}' is being debugged. Stop it first.",
    "A macro called “{name}” is kept from a newer version of Nexus Sheet. Choose another name.",
    "A macro called “{name}” already exists. Choose another name.",
    "Repeat and If steps can nest at most {max} deep.",
    "This macro is too large to keep in the workbook ({max} characters at most).",
    "The name '{name}' doesn't refer to a range.",
    "The table '{name}' has no data rows.",
    "There is no name or table called '{name}'.",
    "There is no sheet named '{name}'.",
    "If looks at one cell; {range} is {count} cells.",
    "It changed the size of the range Repeat {range} goes over.",
    "It deleted the cells of {what}.",
    "Macro '{name}' would write over cells that hold data ({cells}). Nothing was changed.",
    "Repeat over {range} has {count} {what}, more than its limit of {max}.",
    "The macro ran longer than {max} seconds and was stopped.",
    "The macro ran more than {max} steps and was stopped.",
    // Questions and macros.
    "The question was about “{book}”, which is no longer the active workbook, so nothing was done.",
    "Run macro '{name}'? It {asks}.",
    "Macro '{name}' would write over cells that hold data ({cells}). Overwrite them, or move the data out of the way?",
];

/// Templates whose `{detail}` could not be translated fall back to this shorter form (the same
/// values without the detail), rather than to [`UNKNOWN_ERROR`].
const SHORT: &[(&str, &str)] = &[
    ("There's a problem with this formula: {detail}", "There's a problem with this formula."),
    ("We can't open '{name}': {detail}", "We can't open '{name}': the file is damaged or isn't a workbook."),
    ("We can't import '{name}': {detail}", "We can't import '{name}': the file is damaged or isn't a workbook."),
];

/// What a message box or toast shows for an error or message `message` in `lang`.
pub fn tr_error(lang: Language, message: &str) -> String {
    shown(lang, message, UNKNOWN_ERROR)
}

/// What the info bar shows for a notice or import warning `message` in `lang`.
pub fn tr_warning(lang: Language, message: &str) -> String {
    shown(lang, message, UNKNOWN_WARNING)
}

/// What a question prompt shows for the engine's question `message` in `lang`.
pub fn tr_question(lang: Language, message: &str) -> String {
    shown(lang, message, UNKNOWN_QUESTION)
}

fn shown(lang: Language, message: &str, unknown: &str) -> String {
    if let Some(text) = message.strip_prefix(VERBATIM) {
        return text.to_owned();
    }
    if lang == Language::En {
        return lang.tr_error_exact(message);
    }
    if message.contains("\n\n") {
        // Each paragraph on its own; several that can't be translated say so once.
        let fallback = lang.tr(UNKNOWN_WARNING).to_owned();
        let mut out: Vec<String> = Vec::new();
        for paragraph in message.split("\n\n").filter(|p| !p.trim().is_empty()) {
            let text = shown(lang, paragraph, UNKNOWN_WARNING);
            if !(text == fallback && out.contains(&fallback)) {
                out.push(text);
            }
        }
        return out.join("\n\n");
    }
    if let Some(text) = translate(lang, message) {
        return text;
    }
    let message = cleaned(message);
    if lang == Language::Vi && !reads_vietnamese(&message) {
        log::warn!("no Vietnamese text for the message {message:?}");
        return lang.tr(unknown).to_owned();
    }
    message
}

/// The engine's prefixes that are not for people: `command `id`: ` and `invalid parameters for
/// `id`: `.
fn cleaned(message: &str) -> String {
    if message.starts_with("command `") || message.starts_with("invalid parameters for `") { crate::clean_error(message) } else { message.to_owned() }
}

/// `message` in `lang`, or `None` when nothing translates it.
fn translate(lang: Language, message: &str) -> Option<String> {
    // A disabled command: only its reason is for people.
    if let Some(values) = unfill("command `{id}` is not available right now: {reason}", message) {
        let reason = values.iter().find(|(k, _)| *k == "reason").map(|(_, v)| *v).unwrap_or_default();
        return translate(lang, reason);
    }
    // A question the engine asks a program (`confirm: …`, `approve: …`), without its hint for programs.
    for prefix in ["confirm: ", "approve: "] {
        if let Some(rest) = message.strip_prefix(prefix) {
            let question = rest.split_once(" (run again with").map_or(rest, |(q, _)| q);
            return translate(lang, question);
        }
    }
    let message = cleaned(message);
    let message = message.as_str();
    if let Some(text) = row(lang, message) {
        return Some(text);
    }
    for &template in TEMPLATES {
        let Some(values) = unfill(template, message) else { continue };
        if row(lang, template).is_none() {
            continue;
        }
        let mut filled: Vec<(&str, String)> = Vec::with_capacity(values.len());
        let mut untranslated_detail = false;
        for (name, value) in values {
            let text = match name {
                "detail" | "reason" | "error" => match translate(lang, value) {
                    Some(text) => text,
                    None => {
                        untranslated_detail = true;
                        value.to_owned()
                    }
                },
                // An interface word (Sorting), or a reason that is a message of its own; one with
                // no translation is shown as it is.
                "what" => translate(lang, value).unwrap_or_else(|| value.to_owned()),
                "signature" if lang.formula_locale().list_separator() != ',' => {
                    value.replace(',', &lang.formula_locale().list_separator().to_string())
                }
                n if n.starts_with("n_") && lang == Language::Vi => value.replace(',', "."),
                _ => value.to_owned(),
            };
            filled.push((name, text));
        }
        let key = if untranslated_detail {
            match SHORT.iter().find(|(long, _)| *long == template) {
                Some(&(_, short)) if row(lang, short).is_some() => short,
                _ => continue,
            }
        } else {
            template
        };
        let pairs: Vec<(&str, &str)> = filled.iter().map(|(k, v)| (*k, v.as_str())).collect();
        return Some(lang.tr_fill(key, &pairs));
    }
    if lang == Language::Vi {
        return io_error_vi(message);
    }
    None
}

/// The catalogue's row for `key` in `lang`, if it has one.
fn row(lang: Language, key: &str) -> Option<String> {
    let label = key.rsplit_once('|').map_or(key, |(_, label)| label);
    let shown = lang.tr(key);
    (shown != brand(label)).then(|| shown.to_owned())
}

/// Whether `text` already reads as Vietnamese (an interface text translated where it was set),
/// rather than English with, say, a Vietnamese sheet name in it: at least a third of its words
/// carry a letter that English doesn't use.
fn reads_vietnamese(text: &str) -> bool {
    let words: Vec<&str> = text.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).collect();
    let marked = words.iter().filter(|w| w.chars().any(|c| c.is_alphabetic() && !c.is_ascii())).count();
    !words.is_empty() && marked * 3 >= words.len()
}

/// A file-system error as the engine reports it (`{path}: {the system's message}`), in
/// Vietnamese, by its kind: the operating system's message is English on most systems.
pub fn io_error_vi(message: &str) -> Option<String> {
    if message.contains("files larger than 2 GB") {
        return Some("Chưa mở được tệp lớn hơn 2 GB.".into());
    }
    let lower = message.to_lowercase();
    let code = message.split_once("(os error ").and_then(|(_, rest)| rest.split_once(')')).and_then(|(n, _)| n.trim().parse::<i64>().ok());
    let has = |needles: &[&str]| needles.iter().any(|n| lower.contains(n));
    let kind = match code {
        Some(2 | 3) => "missing",
        Some(5 | 13) => "denied",
        Some(32 | 33) => "busy",
        Some(28 | 112) => "full",
        Some(_) => "other",
        None if has(&["being used by another process"]) => "busy",
        None if has(&["access is denied", "permission denied"]) => "denied",
        None if has(&["no such file", "cannot find the path", "cannot find the file"]) => "missing",
        None if has(&["no space left", "not enough space"]) => "full",
        None => return None,
    };
    // The path is what comes before the system's message: up to the last ": " ahead of it.
    let before = message.find("(os error ").map_or(message, |i| message.get(..i).unwrap_or(message));
    let path = before.rfind(": ").and_then(|i| message.get(..i)).unwrap_or("");
    // Either separator: a Windows path is reported with `\` whatever system reads the message.
    let file = path.rsplit(['/', '\\']).next().filter(|n| !n.is_empty());
    let name = |text: &str| file.map_or_else(|| text.replace(" \"{file}\"", ""), |f| text.replace("{file}", f));
    Some(match kind {
        "missing" => name("Không tìm thấy tệp hoặc thư mục \"{file}\"."),
        "denied" => name(
            "Không có quyền truy cập \"{file}\": tệp có thể đang mở trong một chương trình khác (như Excel), là tệp chỉ đọc, hoặc thư mục không cho phép ghi.",
        ),
        "busy" => name("Tệp \"{file}\" đang được một chương trình khác (như Excel) sử dụng. Hãy đóng tệp đó rồi thử lại."),
        "full" => name("Ổ đĩa đã đầy, không ghi được tệp \"{file}\"."),
        _ => {
            let code = code.map(|c| format!(" (mã lỗi hệ thống {c})")).unwrap_or_default();
            format!("{}{code}.", name("Không đọc hoặc ghi được tệp \"{file}\""))
        }
    })
}

/// What the writer adds to an "access denied" from Windows when it is the folder that refuses.
const FOLDER_REFUSES: &str = ". This folder doesn't let the app create files in it";

/// Why a save can't be made, when the person can do something about it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SaveTrouble {
    NoFolder,
    Full,
    Denied,
    Busy,
    /// Windows says "access denied" for a file another program has open, and for a folder that
    /// lets nothing be replaced.
    BusyOrDenied,
}

impl SaveTrouble {
    /// What the system's error `code` means for a save: other numbers on Windows than elsewhere.
    /// `folder`: the new file could not even be made beside the old one.
    fn of(code: i64, windows: bool, folder: bool) -> Option<Self> {
        Some(match (windows, code) {
            // The folder, the drive or the network place it is on is gone.
            (true, 2 | 3 | 15 | 20 | 21 | 53 | 55 | 59 | 64 | 67 | 121 | 1167 | 1222 | 1231 | 1232) | (false, 2 | 6 | 19) => Self::NoFolder,
            (true, 39 | 112) | (false, 28) => Self::Full,
            (true, 5) if !folder => Self::BusyOrDenied,
            (true, 5 | 19) | (false, 1 | 13 | 30) => Self::Denied,
            (true, 32 | 33 | 1224) | (false, 16 | 26) => Self::Busy,
            _ => return None,
        })
    }

    /// Why, and what to do. The commands are named as this app's menus name them.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::NoFolder => {
                ("không thấy thư mục chứa tệp. Có thể USB đã rút hoặc mất kết nối mạng", "cắm lại rồi bấm Lưu, hoặc dùng Lưu thành để lưu chỗ khác")
            }
            Self::Full => ("ổ đĩa đã đầy", "xóa bớt tệp rồi bấm Lưu, hoặc dùng Lưu thành để lưu sang ổ khác"),
            Self::Denied => ("không được phép ghi vào thư mục này", "dùng Lưu thành để lưu chỗ khác"),
            Self::Busy => ("tệp đang mở ở chương trình khác", "đóng tệp ở đó rồi bấm Lưu, hoặc dùng Lưu thành để lưu chỗ khác"),
            Self::BusyOrDenied => (
                "tệp có thể đang mở ở chương trình khác, hoặc thư mục không cho ghi",
                "đóng tệp ở chương trình kia rồi bấm Lưu, hoặc dùng Lưu thành để lưu chỗ khác",
            ),
        }
    }
}

/// What a save of the file `name` that failed with `error` says in Vietnamese: that it isn't
/// saved, why, that the document is still there, and what to do. `None` for an error the person
/// can't act on, which is said as any other. Without a `name` the file is the one `error` starts
/// with (`{path}: {the system's words} (os error N)`).
pub fn save_failed_vi(name: Option<&str>, error: &str) -> Option<String> {
    said_of_save(name, error, cfg!(windows))
}

fn said_of_save(name: Option<&str>, error: &str, windows: bool) -> Option<String> {
    let at = error.rfind("(os error ")?;
    let (before, rest) = (error.get(..at)?, error.get(at + "(os error ".len()..)?);
    let (code, after) = rest.split_once(')')?;
    let folder = after == FOLDER_REFUSES;
    if !(folder || after.trim_matches(['.', ' ']).is_empty()) {
        return None;
    }
    let (why, what_now) = SaveTrouble::of(code.trim().parse().ok()?, windows, folder)?.words();
    log::warn!("a save failed: {error}");
    let path = name.or_else(|| before.rfind(": ").and_then(|end| before.get(..end))).unwrap_or_default();
    // Either separator: a Windows path is written with `\` whatever system reads the message.
    let file = path.rsplit(['/', '\\']).next().unwrap_or_default().trim();
    let file = if file.is_empty() { String::new() } else { format!(" “{file}”") };
    Some(format!("Chưa lưu được{file}: {why}. Tài liệu vẫn đang mở: {what_now}."))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Whoever pressed Save is told that it isn't saved, why, that the work is still there, and
    /// what to do, whichever system says so in whatever language.
    #[test]
    fn a_failed_save_says_why_and_what_to_do() {
        let says = |code: i64, windows: bool| said_of_save(None, &format!("C:\\Sổ sách\\Sổ quỹ.xlsx: Lỗi. (os error {code})"), windows);
        for (codes, windows, why, what_now) in [
            (&[2, 3, 15, 21, 53, 55, 64, 67, 1167, 1222][..], true, "không thấy thư mục", "cắm lại"),
            (&[2], false, "không thấy thư mục", "cắm lại"),
            (&[39, 112], true, "đã đầy", "xóa bớt"),
            (&[28], false, "đã đầy", "xóa bớt"),
            (&[19], true, "không được phép ghi", "Lưu thành"),
            (&[5], true, "có thể đang mở ở chương trình khác, hoặc thư mục không cho ghi", "đóng tệp"),
            (&[1, 13, 30], false, "không được phép ghi", "Lưu thành"),
            (&[32, 33], true, "chương trình khác", "đóng tệp"),
        ] {
            for &code in codes {
                let said = says(code, windows).unwrap_or_else(|| panic!("{code} says nothing"));
                assert!(said.starts_with("Chưa lưu được “Sổ quỹ.xlsx”: "), "{said}");
                assert!(said.contains("Tài liệu vẫn đang mở") && said.contains("Lưu thành"), "{said}");
                assert!(said.contains(why) && said.contains(what_now), "{code}: {said}");
            }
        }
        assert_eq!(says(9999, true), None, "said as any other error");
        assert_eq!(says(5, false), None, "elsewhere 5 is a failing drive");
        // The folder refuses the new file itself: nothing is open anywhere.
        let refused = said_of_save(None, &format!("C:\\Sổ sách\\a.x: Từ chối. (os error 5){FOLDER_REFUSES}"), true).unwrap_or_default();
        assert!(refused.contains("không được phép ghi vào thư mục") && !refused.contains("chương trình khác"), "{refused}");
        assert!(include_str!("../../engine/src/nexus_save.rs").contains(FOLDER_REFUSES), "the writer says it otherwise");
        // An export that is refused so says what it said.
        let export = "/a/b.pdf: Permission denied (os error 13)";
        assert_eq!(tr_error(VI, &format!("{export}{FOLDER_REFUSES}")), tr_error(VI, export));
        assert_eq!(said_of_save(None, "Sorting isn't allowed", false), None);
        assert!(said_of_save(Some("/a/b.xlsx"), "No such file (os error 2)", false).is_some_and(|said| said.contains("“b.xlsx”")));
    }

    const VI: Language = Language::Vi;

    /// Vietnamese letters English doesn't use, so a translated text is told from its English.
    fn has_vietnamese(text: &str) -> bool {
        text.chars().any(|c| "ăâđêôơưĂÂĐÊÔƠƯ".contains(c) || ('\u{1EA0}'..='\u{1EF9}').contains(&c))
    }

    /// Save on a drive that is gone: the box says what to do. An export or an open says what it did.
    #[test]
    fn only_a_save_says_what_to_do_next() {
        let mut session = gridcraft_engine::Session::new();
        session.new_workbook();
        let mut app = crate::SheetApp::new(session, crate::Services::default());
        app.ui.language = VI;
        let path = std::env::temp_dir().join(format!("nexus-no-such-{}", std::process::id())).join("Sổ quỹ.xlsx");
        let mut shown = |id: &str| {
            app.message = None;
            app.run_or_alert(id, serde_json::json!({"path": path.to_string_lossy()}));
            let (_, message) = app.message.clone().expect("a message");
            tr_error(VI, &message)
        };
        for id in ["file.save", "file.saveAs"] {
            let said = shown(id);
            assert!(said.starts_with("Chưa lưu được “Sổ quỹ.xlsx”: không thấy thư mục"), "{id}: {said}");
        }
        assert!(!shown("file.open").contains("Chưa lưu"));
        assert_eq!((VI.tr("Save"), VI.tr("Save As")), ("Lưu", "Lưu thành"), "the commands are named as in the menus");
    }

    #[test]
    fn raw_engine_errors_are_vietnamese() {
        for raw in [
            "command `edit.undo` is not available right now: nothing to undo",
            "command `edit.pasteSpecial` is not available right now: the clipboard is empty",
            "The cell or chart you're trying to change is on a protected sheet.",
            "Sorting isn't allowed on this protected sheet (Review › Unprotect Sheet).",
            "We couldn't find what you were looking for: doanh thu",
            "There's a problem with this formula: unexpected character `,`",
            "ROUND has too few arguments. Use ROUND(number, num_digits)",
            "invalid parameters for `data.validation`: a list validation needs `formula1`",
            "A sheet name can't contain any of these characters: : \\ / ? * [ ]",
            "C:\\Sổ sách\\Báo cáo.xlsx: The process cannot access the file because it is being used by another process. (os error 32)",
            "/home/a/b.xlsx: Permission denied (os error 13)",
            "files larger than 2 GB aren't supported",
            "Something new the catalogue has never seen.",
        ] {
            let shown = tr_error(VI, raw);
            assert!(has_vietnamese(&shown), "{raw:?} => {shown:?}");
            assert!(!shown.contains('`'), "no code names on screen: {raw:?} => {shown:?}");
        }
    }

    #[test]
    fn overlapping_tables_say_what_went_wrong() {
        // Not the catch-all text: the person learns the new table overlaps an existing one.
        let generic = tr_error(VI, "Something new the catalogue has never seen.");
        let shown = tr_error(VI, "A table can't overlap another table.");
        assert!(has_vietnamese(&shown) && shown != generic, "{shown}");
    }

    /// What the PivotTable commands answer when they refuse, as the engine writes it.
    const PIVOT_ERRORS: &[&str] = &[
        "The reference isn't valid.",
        "The reference isn't valid. Select a cell in a range with labeled columns, or pass `source`.",
        "The PivotTable field name is not valid. To create a PivotTable, you must use data that is organized as a list with labeled columns.",
        "The table needs a header row to be used as a PivotTable source.",
        "The source range is too large for a PivotTable.",
        "A PivotTable with that name already exists.",
        "The PivotTable report will not fit on the sheet. Choose a different location.",
        "The PivotTable report will not fit on the sheet.",
        "The PivotTable report is too large.",
        "The PivotTable report is out of date. Refresh it first.",
        "The stored report no longer matches the source. Refresh the PivotTable.",
        "The PivotTable has no report.",
        "A PivotTable report cannot overlap another PivotTable report.",
        "The PivotTable report can't overlap its source data. Choose a different location.",
        "A PivotTable report cannot overlap a table.",
        "There's no such PivotTable.",
        "There's no such sheet.",
        "The workbook is protected and cannot be changed.",
        "Show Details is turned off for this PivotTable.",
        "The field you are moving cannot be placed in that PivotTable area.",
        "A calculated field can only be placed in the Values area.",
        "A calculated field can't use Distinct Count.",
        "A calculated field can't refer to cells or tables; use field names.",
        "A calculated field can't use SEQUENCE: it builds an array.",
        "A PivotTable can have at most 256 row and column fields.",
        "A PivotTable can have at most 256 value fields.",
        "A PivotTable can have at most 64 calculated fields.",
        "A PivotTable report can have at most 1000000 value cells.",
        "PivotTable field name already exists.",
        "There's no such calculated field.",
        "There's no field named 'Doanh thu'.",
        "The name isn't valid.",
        "You must select at least one item.",
        "Cannot group that selection.",
        "The formula is empty.",
        "The formula is too long.",
        "The formula has an unterminated text value.",
        "The formula has an unterminated field name.",
        "The formula contains an error.",
        "Refresh the PivotTable before adding a PivotChart.",
        "Add a field to the Values area and one to Rows or Columns before creating a PivotChart.",
        "invalid parameters for `insert.pivotTable`: no sheet named `Báo cáo`",
        "invalid parameters for `insert.pivotTable`: not a cell: `đây`",
    ];

    #[test]
    fn pivot_table_refusals_say_why() {
        let generic = tr_error(VI, "Something new the catalogue has never seen.");
        for raw in PIVOT_ERRORS {
            let shown = tr_error(VI, raw);
            assert!(shown != generic && shown != *raw, "{raw:?} => {shown:?}");
            assert!(!shown.contains('`'), "no code names on screen: {raw:?} => {shown:?}");
        }
        // What the person gave is still there to recognise.
        for (raw, value) in [
            ("There's no field named 'Doanh thu'.", "Doanh thu"),
            ("invalid parameters for `insert.pivotTable`: no sheet named `Báo cáo`", "Báo cáo"),
            ("A PivotTable can have at most 256 value fields.", "256"),
        ] {
            assert!(tr_error(VI, raw).contains(value), "{raw:?} => {:?}", tr_error(VI, raw));
        }
    }

    /// The sentences the engine's commands can refuse with, read from the engine's source: the
    /// string literals that read as a sentence (a capital first, a full stop or a question mark
    /// last) on the lines that build an error. Each comes with its file.
    fn engine_error_sentences() -> Vec<(String, String)> {
        fn sources(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
            let mut entries: Vec<_> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()).collect();
            entries.sort();
            for path in entries {
                if path.is_dir() {
                    sources(&path, out);
                } else if path.extension().is_some_and(|e| e == "rs") {
                    out.push(path);
                }
            }
        }
        /// The string literals of one line of Rust, unescaped.
        fn literals(line: &str) -> Vec<String> {
            let chars: Vec<char> = line.chars().collect();
            let (mut out, mut i) = (Vec::new(), 0);
            while i < chars.len() {
                // A quote as a character ('"') opens nothing.
                if chars[i] == '\'' && chars.get(i + 1) == Some(&'"') && chars.get(i + 2) == Some(&'\'') {
                    i += 3;
                    continue;
                }
                if chars[i] != '"' {
                    i += 1;
                    continue;
                }
                let mut text = String::new();
                i += 1;
                while i < chars.len() && chars[i] != '"' {
                    if chars[i] == '\\' {
                        i += 1;
                        match chars.get(i) {
                            Some('n') => text.push('\n'),
                            Some(c) => text.push(*c),
                            None => {}
                        }
                    } else {
                        text.push(chars[i]);
                    }
                    i += 1;
                }
                i += 1;
                out.push(text);
            }
            out
        }
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../engine/src");
        let mut files = Vec::new();
        sources(&root, &mut files);
        let mut out: Vec<(String, String)> = Vec::new();
        for file in files {
            let name = file.strip_prefix(&root).unwrap().to_string_lossy().replace('\\', "/");
            if name.contains("tests") {
                continue;
            }
            let text = std::fs::read_to_string(&file).unwrap();
            let code = text.split("#[cfg(test)]").next().unwrap_or_default();
            for line in code.lines().filter(|l| ["Err(", "other(", "ok_or", "map_err", "bad(", "EngineError"].iter().any(|m| l.contains(m))) {
                for literal in literals(line) {
                    let sentence =
                        literal.starts_with(|c: char| c.is_ascii_uppercase()) && literal.contains(' ') && literal.ends_with(['.', '!', '?']);
                    if sentence && !out.iter().any(|(_, seen)| *seen == literal) {
                        out.push((name.clone(), literal));
                    }
                }
            }
        }
        out
    }

    /// `literal` as the engine sends it: each `{…}` of the format string filled with a value
    /// (a constant of the engine's with its own text).
    fn filled(literal: &str) -> String {
        let literal = literal.replace("{OVERWRITE_ERROR}", gridcraft_engine::cmd::analysis::OVERWRITE_ERROR);
        let (mut out, mut rest) = (String::new(), literal.as_str());
        while let Some(open) = rest.find('{') {
            let Some(close) = rest[open..].find('}') else { break };
            out.push_str(&rest[..open]);
            out.push('7');
            rest = &rest[open + close + 1..];
        }
        out + rest
    }

    /// Sentences of [`engine_error_sentences`] left without Vietnamese on purpose, each with why.
    const LEFT_IN_ENGLISH: &[(&str, &str)] = &[];

    /// A person never gets the catch-all sentence for a refusal the engine explains: every
    /// sentence it can answer with has Vietnamese text, or is listed with the reason it has none.
    #[test]
    fn every_refusal_the_engine_explains_has_vietnamese_text() {
        let generic = tr_error(VI, "Something new the catalogue has never seen.");
        let sentences = engine_error_sentences();
        assert!(sentences.len() > 100, "the engine's source was read: {} sentences", sentences.len());
        let mut missing = Vec::new();
        for (file, literal) in &sentences {
            let listed = LEFT_IN_ENGLISH.iter().any(|(text, _)| text == literal);
            let translated = tr_error(VI, &filled(literal)) != generic;
            if !translated && !listed {
                missing.push(format!("{file}: {literal:?}"));
            }
            assert!(!(translated && listed), "{literal:?} has Vietnamese text now: take it off the list");
        }
        assert!(missing.is_empty(), "{} refusals without Vietnamese text:\n{}", missing.len(), missing.join("\n"));
        for (text, why) in LEFT_IN_ENGLISH {
            assert!(sentences.iter().any(|(_, literal)| literal == text), "{text:?} is no longer in the engine: take it off the list");
            assert!(!why.is_empty(), "{text:?} needs its reason");
        }
    }

    #[test]
    fn values_survive_translation() {
        let shown = tr_error(VI, "We couldn't find what you were looking for: doanh thu");
        assert!(shown.contains("doanh thu"), "{shown}");
        let shown = tr_error(VI, "C:\\Sổ sách\\Báo cáo.xlsx: Access is denied. (os error 5)");
        assert!(shown.contains("Báo cáo.xlsx") && !shown.contains("C:\\"), "the file's name, not its folder: {shown}");
        // The function's syntax is written with the separator a Vietnamese formula takes.
        let shown = tr_error(VI, "ROUND has too few arguments. Use ROUND(number, num_digits)");
        assert!(shown.contains("ROUND(number; num_digits)"), "{shown}");
        // The protected action is named in the interface language too.
        let shown = tr_error(VI, "Filtering isn't allowed on this protected sheet (Review › Unprotect Sheet).");
        assert!(!shown.contains("Filtering"), "{shown}");
    }

    #[test]
    fn an_untranslated_formula_detail_keeps_the_vietnamese_wrapper() {
        let shown = tr_error(VI, "There's a problem with this formula: something only a new parser says");
        assert!(has_vietnamese(&shown) && !shown.contains("something only"), "{shown}");
    }

    #[test]
    fn import_warnings_are_translated_paragraph_by_paragraph() {
        let list =
            "macros (VBA project) were kept but not executed\n\nan unknown warning\n\nanother unknown warning\n\n3 additional import warnings.";
        let shown = tr_error(VI, list);
        let paragraphs: Vec<&str> = shown.split("\n\n").collect();
        assert!(paragraphs.iter().all(|p| has_vietnamese(p)), "{shown}");
        // The two unknown warnings are said once, not twice.
        assert!(paragraphs.len() < list.split("\n\n").count(), "{shown}");
        assert!(shown.contains('3'), "{shown}");
    }

    #[test]
    fn every_loss_of_a_damaged_file_is_told_in_vietnamese() {
        use gridcraft_engine::nexus_repair::{Loss, NOTHING_LOST, REPAIRED};
        let sheet = || "Sổ \"quỹ\"".to_string();
        let losses = [
            Loss::Sheet { sheet: sheet() },
            Loss::Rows { sheet: sheet(), from: 8, to: Some(8) },
            Loss::Rows { sheet: sheet(), from: 8, to: Some(20) },
            Loss::Rows { sheet: sheet(), from: 8, to: None },
            Loss::Texts { sheet: sheet(), cells: 3, first: "C6".into() },
            Loss::SheetExtras { sheet: sheet() },
            Loss::Unverified { sheet: sheet() },
            Loss::TextsUnverified,
            Loss::SheetNames,
            Loss::Formats,
            Loss::Part { part: "xl/drawings/drawing1.xml".into() },
        ];
        // A new kind of loss has to be added here (and to the list above) before this compiles.
        for loss in &losses {
            match loss {
                Loss::Sheet { .. } | Loss::Rows { .. } | Loss::Texts { .. } | Loss::SheetExtras { .. } | Loss::Unverified { .. } => {}
                Loss::TextsUnverified | Loss::SheetNames | Loss::Formats | Loss::Part { .. } => {}
            }
        }
        // The message box as a whole, with more losses than it lists.
        let many = losses.iter().cloned().chain((1..=30).map(|n| Loss::Rows { sheet: sheet(), from: n * 10, to: Some(n * 10 + 5) })).collect();
        let shown = tr_error(VI, &gridcraft_engine::nexus_repair::message(&gridcraft_engine::nexus_repair::Repair { losses: many }));
        assert!(!["Lost", "losses", "listed", "sheet"].iter().any(|word| shown.contains(word)), "{shown}");
        assert!(!shown.contains(VI.tr(UNKNOWN_ERROR)) && shown.contains("chưa liệt kê"), "{shown}");
        let said = losses.iter().map(Loss::sentence).chain([REPAIRED.to_string(), NOTHING_LOST.to_string()]);
        for text in said {
            assert!(translate(VI, &text).is_some(), "no Vietnamese text for {text:?}");
            assert_eq!(tr_error(VI, &text).contains("quỹ"), text.contains("quỹ"), "{text:?} keeps the sheet's name");
        }
    }

    #[test]
    fn text_that_is_already_vietnamese_or_verbatim_stays() {
        let vi = "Bảng tính có mật khẩu không được tự lưu bản khôi phục.";
        assert_eq!(tr_error(VI, vi), vi);
        let own = "Please enter a code from the list";
        assert_eq!(tr_error(VI, &verbatim(own)), own, "a workbook's own validation message");
        assert_eq!(tr_warning(VI, &verbatim(own)), own);
    }

    #[test]
    fn other_languages_keep_untranslated_english() {
        assert_eq!(tr_error(Language::En, "nothing to undo"), "nothing to undo");
        assert_eq!(tr_error(Language::PtBr, "Printer Office: permission denied"), "Printer Office: permission denied");
        assert_eq!(tr_error(Language::En, "command `x`: Select a chart first."), "Select a chart first.");
    }

    #[test]
    fn every_template_has_a_vietnamese_row_with_its_values() {
        let names = |s: &str| {
            let mut v: Vec<String> = s.split('{').skip(1).filter_map(|r| r.split_once('}').map(|(n, _)| n.to_string())).collect();
            v.sort();
            v
        };
        for template in TEMPLATES.iter().chain(SHORT.iter().map(|(_, short)| short)) {
            let shown = row(VI, template).unwrap_or_else(|| panic!("no Vietnamese row for {template:?}"));
            // A translation may leave a value out (the parser's token names), never invent one.
            let english = names(template);
            assert!(names(&shown).iter().all(|n| english.contains(n)), "{template:?} => {shown:?}");
        }
    }

    #[test]
    fn io_errors_name_the_kind() {
        let busy = io_error_vi("D:\\a.xlsx: The process cannot access the file because it is being used by another process. (os error 32)");
        let denied = io_error_vi("D:\\a.xlsx: Access is denied. (os error 5)");
        let missing = io_error_vi("/x/a.xlsx: No such file or directory (os error 2)");
        let full = io_error_vi("/x/a.xlsx: No space left on device (os error 28)");
        let all = [busy, denied, missing, full];
        assert!(all.iter().all(Option::is_some));
        for (i, a) in all.iter().enumerate() {
            for b in all.iter().skip(i + 1) {
                assert_ne!(a, b, "each kind says something of its own");
            }
        }
        assert_eq!(io_error_vi("Sorting isn't allowed"), None, "not a file error");
    }
}
