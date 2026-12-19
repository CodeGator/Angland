//! Writing generated code to disk, and checking that what is on disk is what would be generated.
//!
//! The designer's export and the command-line tool both go through here, so they cannot differ.

use std::path::Path;

use crate::{Generated, MARK};

/// Writes the code to `code_path` and the fonts it needs beside it (as `fonts/...`), and says how
/// many files that was.
///
/// A file at `code_path` that Angland did not make is left alone, and nothing else is written: it
/// may be someone's own.
///
/// # Errors
/// A sentence saying what could not be done.
pub fn write(code_path: &Path, generated: &Generated) -> Result<usize, String> {
    if let Ok(existing) = std::fs::read_to_string(code_path)
        && !existing.starts_with(MARK)
    {
        return Err(format!(
            "{} already exists and was not made by Angland, so it was not replaced.",
            code_path.display()
        ));
    }
    let fail = |path: &Path, e: std::io::Error| format!("could not write {}: {e}", path.display());
    let dir = code_path.parent().unwrap_or_else(|| Path::new(""));
    if !dir.as_os_str().is_empty() {
        std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
    }
    std::fs::write(code_path, &generated.code).map_err(|e| fail(code_path, e))?;
    for font in generated.fonts.iter().chain(&generated.images) {
        let path = dir.join(&font.path);
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| fail(parent, e))?;
        }
        std::fs::write(&path, &font.data).map_err(|e| fail(&path, e))?;
    }
    Ok(1 + generated.fonts.len() + generated.images.len())
}

/// Writes `text` (the test, or anything else that starts with the Angland mark) to `path`, making
/// its folder. A file there that Angland did not make is left alone.
///
/// # Errors
/// A sentence saying what could not be done.
pub fn write_text(path: &Path, text: &str) -> Result<(), String> {
    if let Ok(existing) = std::fs::read_to_string(path)
        && !existing.starts_with(MARK)
    {
        return Err(format!(
            "{} already exists and was not made by Angland, so it was not replaced.",
            path.display()
        ));
    }
    let fail = |path: &Path, e: std::io::Error| format!("could not write {}: {e}", path.display());
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| fail(dir, e))?;
    }
    std::fs::write(path, text).map_err(|e| fail(path, e))
}

/// Says whether the file at `path` is `text`, ignoring line endings: empty when it is, else one
/// sentence.
#[must_use]
pub fn stale_text(path: &Path, text: &str) -> Vec<String> {
    let same = |a: &str, b: &str| a.replace("\r\n", "\n") == b.replace("\r\n", "\n");
    match std::fs::read_to_string(path) {
        Ok(on_disk) if same(&on_disk, text) => Vec::new(),
        Ok(_) => vec![format!("{} is out of date", path.display())],
        Err(_) => vec![format!("{} is missing", path.display())],
    }
}

/// What is different between what is on disk and what [`write`] would write: one sentence for each
/// file that is missing or out of date. Empty means it is up to date.
///
/// Line endings are not compared, because a checkout may have changed them.
#[must_use]
pub fn stale(code_path: &Path, generated: &Generated) -> Vec<String> {
    let mut problems = Vec::new();
    let same = |a: &str, b: &str| a.replace("\r\n", "\n") == b.replace("\r\n", "\n");
    match std::fs::read_to_string(code_path) {
        Ok(text) if same(&text, &generated.code) => {}
        Ok(_) => problems.push(format!("{} is out of date", code_path.display())),
        Err(_) => problems.push(format!("{} is missing", code_path.display())),
    }
    let dir = code_path.parent().unwrap_or_else(|| Path::new(""));
    for font in generated.fonts.iter().chain(&generated.images) {
        let path = dir.join(&font.path);
        match std::fs::read(&path) {
            Ok(data) if data == font.data => {}
            Ok(_) => problems.push(format!("{} is out of date", path.display())),
            Err(_) => problems.push(format!("{} is missing", path.display())),
        }
    }
    problems
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::FontFile;

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("angland-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn generated() -> Generated {
        Generated {
            code: format!("{MARK}\n// code\n"),
            fonts: vec![FontFile {
                path: "fonts/a.ttf".into(),
                data: vec![0, 1, 0, 0],
            }],
            images: Vec::new(),
            warnings: Vec::new(),
        }
    }

    #[test]
    fn it_writes_the_code_and_its_fonts_and_can_be_repeated() {
        let dir = temp("export");
        let path = dir.join("ui.rs");
        assert_eq!(write(&path, &generated()), Ok(2));
        assert!(std::fs::read_to_string(&path).unwrap().contains("// code"));
        assert_eq!(
            std::fs::read(dir.join("fonts/a.ttf")).unwrap(),
            [0, 1, 0, 0]
        );
        assert_eq!(write(&path, &generated()), Ok(2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_makes_the_folder_and_takes_any_file_name() {
        let dir = temp("deep");
        let path = dir.join("src/gen/screen.rs");
        assert_eq!(write(&path, &generated()), Ok(2));
        assert!(dir.join("src/gen/fonts/a.ttf").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_not_ours_is_left_alone() {
        let dir = temp("theirs");
        let path = dir.join("ui.rs");
        std::fs::write(&path, "// my own code\n").unwrap();
        let err = write(&path, &generated()).unwrap_err();
        assert!(err.contains("not made by Angland"), "{err}");
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "// my own code\n");
        assert!(!dir.join("fonts").exists(), "nothing else was written");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stale_says_what_is_missing_or_changed_and_ignores_line_endings() {
        let dir = temp("stale");
        let path = dir.join("ui.rs");
        assert_eq!(stale(&path, &generated()).len(), 2, "both are missing");
        write(&path, &generated()).unwrap();
        assert!(stale(&path, &generated()).is_empty());
        // A checkout that turned the line endings into Windows ones.
        let crlf = std::fs::read_to_string(&path)
            .unwrap()
            .replace('\n', "\r\n");
        std::fs::write(&path, crlf).unwrap();
        assert!(stale(&path, &generated()).is_empty());
        std::fs::write(&path, "changed").unwrap();
        std::fs::write(dir.join("fonts/a.ttf"), [9]).unwrap();
        let problems = stale(&path, &generated());
        assert_eq!(problems.len(), 2, "{problems:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
