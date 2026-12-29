//! NexusOffice: which warnings of an opened file need a message box. The bar under the ribbon has
//! room for the rest, so nothing is said in both places.

/// What the sentences say that tell of nothing lost: the file is all there, only handled in a way
/// worth knowing. A warning that isn't one of these gets the box.
const NOTHING_LOST: &[&str] = &[
    "is a web page (HTML), not a workbook in the format its name says",
    "macros (VBA project) were kept but not executed",
    "links to external workbooks were kept;",
    "they are kept for saving",
];

/// Most warnings a box lists.
const LISTED: usize = 5;

/// Whether `warning` can wait in the bar.
fn waits(warning: &str) -> bool {
    warning == crate::io::DECRYPTED_NOTICE || NOTHING_LOST.iter().any(|said| warning.contains(said))
}

/// The message box about `warnings`, if one is needed: what was lost or cut.
pub(crate) fn message(warnings: &[String]) -> Option<String> {
    let lost: Vec<&str> = warnings.iter().map(String::as_str).filter(|w| !waits(w)).collect();
    if lost.is_empty() {
        return None;
    }
    let mut message = lost.iter().take(LISTED).copied().collect::<Vec<_>>().join("\n\n");
    if lost.len() > LISTED {
        message.push_str(&format!("\n\n{} additional import warnings.", lost.len() - LISTED));
    }
    Some(message)
}

/// The warnings the bar shows: those `box_says` nothing about.
pub(crate) fn for_the_bar<'a>(warnings: &'a [String], box_says: Option<&str>) -> Vec<&'a str> {
    let said = |warning: &str| box_says.is_some_and(|message| message.split("\n\n").any(|part| part == warning));
    warnings.iter().map(String::as_str).filter(|w| !said(w)).collect()
}
