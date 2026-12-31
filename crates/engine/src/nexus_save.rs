//! NexusOffice: the temporary file a workbook is saved in, and putting it in the place of the old
//! file when something else has that open for a moment.

use std::fs::{File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

/// Names tried beside the workbook when the first one is taken.
const NAMES: usize = 16;

/// A new file beside `path`, opened with `options` (which make it exclusively), and where it is.
///
/// It is `<path>.sctmp`. When that can't be made, because a save that was cut short left one, or
/// because the name would be too long, it gets a short name of its own. A link at `<path>.sctmp` is
/// something else: nobody but another program puts one there, so the save stops, as it always did.
pub(crate) fn temporary(path: &str, options: &OpenOptions) -> io::Result<(PathBuf, File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let usual = PathBuf::from(format!("{path}.sctmp"));
    let refused = match options.open(&usual) {
        Ok(file) => return Ok((usual, file)),
        Err(e) => e,
    };
    if std::fs::symlink_metadata(&usual).is_ok_and(|meta| meta.is_symlink()) {
        let _ = std::fs::remove_file(&usual);
        return Err(refused);
    }
    if Path::new(path).file_name().is_none() {
        return Err(refused);
    }
    let mut last = refused;
    for _ in 0..NAMES {
        let name = format!(".gridcraft.{}.{}.saving", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let own = Path::new(path).with_file_name(name);
        match options.open(&own) {
            Ok(file) => return Ok((own, file)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// What to add to the refusal `e` of a new file beside the old one: on Windows "access denied" (5)
/// is also what a file open in another program gives, and here it is the folder.
pub(crate) fn refused_by_folder(e: &io::Error) -> &'static str {
    folder_refusal(e, cfg!(windows))
}

fn folder_refusal(e: &io::Error, windows: bool) -> &'static str {
    if windows && e.raw_os_error() == Some(5) { ". This folder doesn't let the app create files in it" } else { "" }
}

/// How often, and after how long, a file that is busy is tried again.
const BUSY_RETRIES: u32 = 4;
const BUSY_WAIT: Duration = Duration::from_millis(120);

/// Puts the file `from` in the place of `to`. A refusal because `to` is in use for the moment (a
/// virus scanner or a cloud folder reading it) is tried again for about half a second.
pub(crate) fn replace(from: &Path, to: &Path) -> io::Result<()> {
    replace_with(|| std::fs::rename(from, to), |e| is_busy(e, cfg!(windows)), || std::thread::sleep(BUSY_WAIT))
}

fn replace_with(mut rename: impl FnMut() -> io::Result<()>, busy: impl Fn(&io::Error) -> bool, mut wait: impl FnMut()) -> io::Result<()> {
    let mut tries = 0;
    loop {
        match rename() {
            Err(e) if busy(&e) && tries < BUSY_RETRIES => {
                tries += 1;
                wait();
            }
            done => return done,
        }
    }
}

/// Whether `e` may pass by itself: a network share that says the file is busy, or on Windows a
/// sharing or lock violation (32, 33), or the "access denied" (5) a reader that lets others delete
/// the file causes. Elsewhere those numbers mean other things.
fn is_busy(e: &io::Error, windows: bool) -> bool {
    e.kind() == io::ErrorKind::ResourceBusy || (windows && matches!(e.raw_os_error(), Some(5 | 32 | 33)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::io::write_file;
    use std::cell::Cell;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("gridcraft-nexus-save-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn names(dir: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }

    /// Only Windows' "access denied" needs telling apart from a file open elsewhere.
    #[test]
    fn a_folder_that_refuses_is_named() {
        let denied = io::Error::from_raw_os_error(5);
        assert!(folder_refusal(&denied, true).contains("folder") && folder_refusal(&denied, false).is_empty());
        assert!(folder_refusal(&io::Error::from_raw_os_error(112), true).is_empty());
    }

    /// The app was closed in the middle of a save: the next one works at once, and leaves that
    /// file, which may be another window's, alone.
    #[test]
    fn a_file_left_by_a_save_cut_short_does_not_stop_the_next() {
        let dir = folder("left");
        let book = dir.join("Sổ quỹ.xlsx");
        std::fs::write(&book, b"old").unwrap();
        std::fs::write(dir.join("Sổ quỹ.xlsx.sctmp"), b"half").unwrap();
        write_file(book.to_str().unwrap(), b"new").unwrap();
        assert_eq!(std::fs::read(&book).unwrap(), b"new");
        assert_eq!(std::fs::read(dir.join("Sổ quỹ.xlsx.sctmp")).unwrap(), b"half");
        assert_eq!(names(&dir), ["Sổ quỹ.xlsx", "Sổ quỹ.xlsx.sctmp"], "nothing else is left");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_name_as_long_as_a_folder_takes_can_be_saved() {
        let dir = folder("long");
        let name = format!("{}.xlsx", "a".repeat(250));
        let book = dir.join(&name);
        for bytes in [b"one", b"two"] {
            write_file(book.to_str().unwrap(), bytes).unwrap();
            assert_eq!(std::fs::read(&book).unwrap(), bytes);
        }
        assert_eq!(names(&dir), [name]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file busy for a moment takes the save; one that stays busy, and any other failure, is
    /// told, the last without waiting.
    #[test]
    fn a_busy_file_is_tried_again_for_a_moment() {
        let save = |refusals: u32, code: i32| {
            let (left, waits) = (Cell::new(refusals), Cell::new(0));
            let rename = || match left.get() {
                0 => Ok(()),
                n => {
                    left.set(n - 1);
                    Err(io::Error::from_raw_os_error(code))
                }
            };
            let done = replace_with(rename, |e| is_busy(e, true), || waits.set(waits.get() + 1));
            (done.map_err(|e| e.raw_os_error()), waits.get())
        };
        for code in [5, 32, 33] {
            assert_eq!(save(2, code), (Ok(()), 2), "{code}");
            assert_eq!(save(u32::MAX, code), (Err(Some(code)), BUSY_RETRIES), "{code}");
        }
        assert_eq!(save(1, 112), (Err(Some(112)), 0), "a full disk stays full");
        assert!(!is_busy(&io::Error::from_raw_os_error(5), false), "5 is another error elsewhere");
    }
}
