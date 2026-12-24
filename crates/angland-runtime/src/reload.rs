//! Following a design file while the program runs, so that saving it in the designer changes the
//! running program at once.
//!
//! Not for the browser, which has no files to watch.

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use angland_model::Document;

/// How often the file is looked at, at most.
const EVERY: Duration = Duration::from_millis(250);

/// A design file, read again whenever it changes on disk.
///
/// Call [`poll`](Self::poll) every frame and draw [`document`](Self::document) with [`show`]
/// (crate::show). A [`State`](crate::State) kept by the program survives a reload, since values
/// are kept by binding name. A file that cannot be read, or is half written, keeps the last good
/// design on screen and is reported by [`error`](Self::error) until it is fixed.
pub struct Reloader {
    path: PathBuf,
    document: Document,
    /// What the file looked like when last read.
    seen: Option<(SystemTime, u64)>,
    /// When it was last looked at.
    looked: Option<std::time::Instant>,
    error: Option<String>,
    /// How many times a new design has been read, the first included.
    loads: u64,
}

impl fmt::Debug for Reloader {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Reloader")
            .field("path", &self.path)
            .field("loads", &self.loads)
            .field("error", &self.error)
            .finish_non_exhaustive()
    }
}

impl Reloader {
    /// Reads the design at `path`.
    ///
    /// # Errors
    /// A sentence saying why the first read failed; there is no earlier design to keep.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, String> {
        let path = path.into();
        let (document, seen) = read(&path)?;
        Ok(Self {
            path,
            document,
            seen: Some(seen),
            looked: Some(std::time::Instant::now()),
            error: None,
            loads: 1,
        })
    }

    /// The design as last read successfully.
    #[must_use]
    pub fn document(&self) -> &Document {
        &self.document
    }

    /// Where the design is read from.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Why the file could not be read the last time it changed, if that is so. The design on
    /// screen is then the one before.
    #[must_use]
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    /// How many designs have been read: 1 after [`open`](Self::open), one more for each reload.
    #[must_use]
    pub fn loads(&self) -> u64 {
        self.loads
    }

    /// Looks at the file (at most every quarter of a second) and reads it again if it changed.
    /// Returns true when there is a new design to draw.
    pub fn poll(&mut self) -> bool {
        if self.looked.is_some_and(|t| t.elapsed() < EVERY) {
            return false;
        }
        self.check()
    }

    /// Like [`poll`](Self::poll) but looks every time.
    pub fn check(&mut self) -> bool {
        self.looked = Some(std::time::Instant::now());
        let Ok(meta) = std::fs::metadata(&self.path) else {
            // Gone for a moment, as when a program saves by replacing the file.
            return false;
        };
        let now = (
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            meta.len(),
        );
        if self.seen == Some(now) {
            return false;
        }
        match read(&self.path) {
            Ok((document, seen)) => {
                self.document = document;
                self.seen = Some(seen);
                self.error = None;
                self.loads += 1;
                true
            }
            Err(message) => {
                // Remember what was seen, so the same broken file is not read every quarter
                // second; the next save changes it.
                self.seen = Some(now);
                self.error = Some(message);
                false
            }
        }
    }
}

fn read(path: &Path) -> Result<(Document, (SystemTime, u64)), String> {
    // Imported files are read with it, but only a change to the design's own file is noticed.
    let document = Document::load_file_strict(path)?;
    // Taken after the read, so a save in between is noticed next time.
    let meta = std::fs::metadata(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok((
        document,
        (
            meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            meta.len(),
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scratch folder that is deleted when it goes out of scope, even if the test fails.
    struct Scratch(PathBuf);

    impl std::ops::Deref for Scratch {
        type Target = std::path::Path;
        fn deref(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl AsRef<std::path::Path> for Scratch {
        fn as_ref(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn temp(name: &str) -> Scratch {
        let dir =
            std::env::temp_dir().join(format!("angland-reload-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    fn ron(label: &str) -> String {
        let mut doc = Document::new();
        let mut node = doc.create(angland_model::Kind::Label);
        node.widget = angland_model::Widget::Label {
            text: label.into(),
            role: angland_model::TextRole::Body,
            look: angland_model::TextLook::default(),
        };
        let root = doc.root.id;
        doc.insert(root, 0, node).unwrap();
        doc.to_ron().unwrap()
    }

    #[test]
    fn a_changed_file_is_read_again_and_a_broken_one_keeps_the_last_design() {
        let dir = temp("change");
        let path = dir.join("ui.frx");
        std::fs::write(&path, ron("one")).unwrap();
        let mut r = Reloader::open(&path).unwrap();
        assert_eq!((r.loads(), r.check()), (1, false), "nothing changed");

        std::fs::write(&path, ron("a longer second design")).unwrap();
        assert!(r.check());
        assert_eq!((r.loads(), r.error()), (2, None));

        std::fs::write(&path, "not a design at all").unwrap();
        assert!(!r.check());
        assert!(r.error().unwrap().contains("ui.frx"));
        assert_eq!(r.loads(), 2, "the last good design is still the one");
        assert!(!r.check(), "the same broken file is not read again");

        std::fs::write(&path, ron("three")).unwrap();
        assert!(r.check());
        assert_eq!((r.loads(), r.error()), (3, None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_missing_at_the_start_is_an_error_and_later_is_waited_for() {
        let dir = temp("missing");
        let path = dir.join("ui.frx");
        assert!(
            Reloader::open(&path)
                .unwrap_err()
                .contains("could not read")
        );
        std::fs::write(&path, ron("x")).unwrap();
        let mut r = Reloader::open(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(!r.check(), "a file gone for a moment is not an error");
        assert_eq!(r.error(), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
