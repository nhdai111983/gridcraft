//! NexusOffice: the fonts bound for a picture drawn apart from the window (Copy as Picture, the
//! tiles of File › Home) stay the picture's own. `fonts::set_bound` is one list for the whole
//! app: a picture made on another thread put its workbook's fonts in it, and the open sheet's
//! cells lost theirs.

use std::cell::RefCell;
use std::collections::HashSet;

thread_local! {
    /// The fonts bound for the picture this thread is drawing, if it is drawing one.
    static APART: RefCell<Option<HashSet<String>>> = const { RefCell::new(None) };
}

/// Runs `draw` with a list of bound fonts of its own; the app's is neither read nor written.
pub(crate) fn apart<R>(draw: impl FnOnce() -> R) -> R {
    /// Puts the list from before back, also when `draw` panics.
    struct Back(Option<HashSet<String>>);
    impl Drop for Back {
        fn drop(&mut self) {
            APART.set(self.0.take());
        }
    }
    let _back = Back(APART.replace(Some(HashSet::new())));
    draw()
}

/// Records the families a new set of font definitions bound: for the picture being drawn, or
/// else for the app.
pub(crate) fn set_bound(families: Vec<String>) {
    let apart = APART.with_borrow_mut(|own| match own {
        Some(own) => {
            *own = families.iter().cloned().collect();
            true
        }
        None => false,
    });
    if !apart {
        crate::fonts::set_bound(families);
    }
}

/// Whether `role` is bound where this thread draws.
pub(crate) fn is_bound(role: &str) -> bool {
    APART.with_borrow(|own| own.as_ref().map(|own| own.contains(role))).unwrap_or_else(|| crate::fonts::is_bound(role))
}
