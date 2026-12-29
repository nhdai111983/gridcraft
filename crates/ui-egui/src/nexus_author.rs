//! NexusOffice: who new workbooks, notes and changes are signed by, until the person has a name
//! in the preferences: the name of the account the app runs in, as in the suite's other editors.
//! The engine's own default is an English placeholder (it doesn't know the machine).

use crate::SheetApp;
use crate::i18n::Language;
use std::sync::{Arc, LazyLock};

/// The engine's default name (`gridcraft_engine::Prefs`).
const PLACEHOLDER: &str = "Nexus Sheet User";

/// The account's name; none on the web, which has no such thing.
static ACCOUNT: LazyLock<Option<String>> = LazyLock::new(|| account_name(|key| std::env::var(key).ok()));

/// Puts a real name in place of the placeholder: in the preferences, and as the author of the
/// blank workbook the app started with. A name someone chose, and the author a file came with,
/// stay. Cheap when there is nothing to do.
pub(crate) fn settle(app: &mut SheetApp) {
    let language = app.ui.language;
    if !is_placeholder(&app.session.prefs.user_name) {
        return;
    }
    let name = ACCOUNT.as_deref().unwrap_or_else(|| language.tr(PLACEHOLDER));
    if app.session.prefs.user_name == name {
        return;
    }
    app.session.prefs.user_name = name.to_string();
    if let Some(d) = app.session.active_mut()
        && d.path.is_none()
        && is_placeholder(&d.wb.props.author)
    {
        // Not an edit: the workbook stays unchanged, with nothing to undo.
        let unchanged = !d.is_dirty();
        Arc::make_mut(&mut d.wb).props.author = name.to_string();
        if unchanged {
            d.saved = d.wb.clone();
        }
    }
}

fn is_placeholder(name: &str) -> bool {
    name == PLACEHOLDER || name == Language::Vi.tr(PLACEHOLDER)
}

/// The account's name from the environment: Windows, then macOS and Linux.
fn account_name(var: impl Fn(&str) -> Option<String>) -> Option<String> {
    ["USERNAME", "USER", "LOGNAME"].iter().find_map(|key| {
        let name: String = var(key)?.chars().filter(|c| !c.is_control()).take(64).collect();
        let name = name.trim();
        (!name.is_empty() && name != "root").then(|| name.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_usable_account_name_is_taken() {
        let of = |vars: &'static [(&'static str, &'static str)]| {
            account_name(move |key| vars.iter().find(|(k, _)| *k == key).map(|(_, v)| (*v).to_string()))
        };
        assert_eq!(of(&[("USERNAME", " Lan Anh ")]).as_deref(), Some("Lan Anh"));
        assert_eq!(of(&[("USERNAME", "  "), ("USER", "minh")]).as_deref(), Some("minh"));
        assert_eq!(of(&[("USER", "root")]), None);
        assert_eq!(of(&[]), None);
    }
}
