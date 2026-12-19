//! Generates Rust from an Angland design while a program builds, so the `.ron` file is the source
//! and the program is never out of step with it.
//!
//! In the program's `build.rs`:
//!
//! ```no_run
//! fn main() {
//!     angland_build::generate("ui/main.ron", "src/ui.rs").unwrap();
//! }
//! ```
//!
//! and in the program, `mod ui;`. The output is a source file (put it in `.gitignore` if it is not
//! to be checked in), because the generated code has file-level attributes, which `include!` of a
//! file in `OUT_DIR` does not allow. The fonts it uses are written to a `fonts` folder beside it.
//!
//! It tells Cargo to run the build script again when the design changes, writes the files only when
//! they differ (so nothing is rebuilt for no reason), and passes the design's warnings to Cargo.
//! Like the designer's Export, it never replaces a file Angland did not make.

// The example is a whole build.rs, so it has a `main`.
#![allow(clippy::needless_doctest_main)]

use std::fmt;
use std::path::Path;

use angland_model::Document;

/// Why the code could not be generated.
pub struct Error(String);

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

// What `unwrap` in a build script shows: the sentence, not a structure.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for Error {}

/// Reads the design at `design` and writes the Rust for it to `output`, with its fonts beside it,
/// unless that is already what is there.
///
/// # Errors
/// The design could not be read, or the code could not be written, or `output` is a file that
/// Angland did not make.
pub fn generate(design: impl AsRef<Path>, output: impl AsRef<Path>) -> Result<(), Error> {
    let (design, output) = (design.as_ref(), output.as_ref());
    println!("cargo:rerun-if-changed={}", design.display());
    let text = std::fs::read_to_string(design)
        .map_err(|e| Error(format!("could not read {}: {e}", design.display())))?;
    let doc = Document::from_ron(&text).map_err(|e| Error(format!("{}: {e}", design.display())))?;
    let generated = angland_codegen::generate(&doc, angland_model::bundled_font_files());
    for w in &generated.warnings {
        println!("cargo:warning={}: {w}", design.display());
    }
    if angland_codegen::files::stale(output, &generated).is_empty() {
        return Ok(());
    }
    angland_codegen::files::write(output, &generated)
        .map(|_| ())
        .map_err(Error)
}

/// Like [`generate`], and also writes an `egui_kittest` test of the screen to `tests`, for the
/// module `output` makes (so `tests` is a module beside it: see the comment at the top of the file).
///
/// # Errors
/// As [`generate`], and `tests` may not be a file Angland did not make.
pub fn generate_with_test(
    design: impl AsRef<Path>,
    output: impl AsRef<Path>,
    tests: impl AsRef<Path>,
) -> Result<(), Error> {
    generate(&design, &output)?;
    let text = std::fs::read_to_string(design.as_ref())
        .map_err(|e| Error(format!("could not read {}: {e}", design.as_ref().display())))?;
    let doc = Document::from_ron(&text)
        .map_err(|e| Error(format!("{}: {e}", design.as_ref().display())))?;
    let stem = output.as_ref().file_stem().and_then(|s| s.to_str());
    let test = angland_codegen::generate_test(&doc, stem.unwrap_or("ui"));
    if angland_codegen::files::stale_text(tests.as_ref(), &test).is_empty() {
        return Ok(());
    }
    angland_codegen::files::write_text(tests.as_ref(), &test).map_err(Error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(name: &str) -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples")
            .join(name)
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("angland-build-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn it_writes_the_code_and_leaves_it_alone_when_nothing_changed() {
        let dir = temp("write");
        let out = dir.join("src/ui.rs");
        generate(sample("form.ron"), &out).unwrap();
        let first = std::fs::metadata(&out).unwrap().modified().unwrap();
        assert!(
            std::fs::read_to_string(&out)
                .unwrap()
                .contains("pub fn show")
        );

        // Nothing changed: the file is not written again.
        std::thread::sleep(std::time::Duration::from_millis(50));
        generate(sample("form.ron"), &out).unwrap();
        assert_eq!(std::fs::metadata(&out).unwrap().modified().unwrap(), first);

        // A different design is written.
        generate(sample("controls.ron"), &out).unwrap();
        assert_ne!(std::fs::metadata(&out).unwrap().modified().unwrap(), first);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_writes_the_screen_test_too_and_only_when_it_changed() {
        let dir = temp("screen-test");
        let (out, test) = (dir.join("src/ui.rs"), dir.join("src/ui_tests.rs"));
        generate_with_test(sample("form.ron"), &out, &test).unwrap();
        let text = std::fs::read_to_string(&test).unwrap();
        assert!(text.contains("use super::ui;"), "{text}");
        let first = std::fs::metadata(&test).unwrap().modified().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        generate_with_test(sample("form.ron"), &out, &test).unwrap();
        assert_eq!(std::fs::metadata(&test).unwrap().modified().unwrap(), first);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_goes_wrong_is_said_in_a_sentence() {
        let dir = temp("errors");
        let err = generate(dir.join("none.ron"), dir.join("ui.rs")).unwrap_err();
        assert!(format!("{err:?}").contains("could not read"), "{err}");

        std::fs::write(dir.join("bad.ron"), "nope").unwrap();
        assert!(generate(dir.join("bad.ron"), dir.join("ui.rs")).is_err());

        std::fs::write(dir.join("mine.rs"), "// mine\n").unwrap();
        let err = generate(sample("form.ron"), dir.join("mine.rs")).unwrap_err();
        assert!(err.to_string().contains("not made by Angland"), "{err}");
        assert_eq!(
            std::fs::read_to_string(dir.join("mine.rs")).unwrap(),
            "// mine\n"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
