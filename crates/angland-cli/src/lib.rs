//! Generates Rust from an Angland design without the designer, for a terminal or a build script.
//!
//! ```text
//! angland-cli generate ui.frx -o src/ui.rs          write the code, and its fonts beside it
//! angland-cli generate ui.frx -o src/ui.rs --check  say whether what is there is up to date
//! angland-cli generate ui.frx -o src/ui.rs --tests src/ui_tests.rs   also write a screen test
//! angland-cli texts ui.frx -o texts.json            list the texts a translator needs
//! angland-cli verify ui.frx --code src/ui.rs        for CI: opens, no warnings, code up to date
//! ```
//!
//! The code is the same the designer's Export makes, because both use `angland-codegen`.

use std::io::Write;
use std::path::Path;

use angland_model::Document;

/// Everything went as asked.
pub const OK: u8 = 0;
/// `--check` found a file that is missing or out of date.
pub const STALE: u8 = 1;
/// The command could not be understood, or a file could not be read or written.
pub const FAILED: u8 = 2;

const USAGE: &str = "\
Generates Rust (for egui) from an Angland design.

Usage:
  angland-cli generate <design.frx> -o <output.rs> [--tests <tests.rs>] [--check]
  angland-cli texts <design.frx> [-o <texts.json>] [--pot] [--force]
  angland-cli verify <design.frx> [--code <ui.rs> [--tests <tests.rs>]] ... [--allow-warnings]
  angland-cli --help | --version

generate   Writes the Rust code to <output.rs>, and the fonts it uses to a fonts folder beside
           it. A file there that Angland did not make is never replaced.
--tests    Also writes an egui_kittest test of the screen to <tests.rs>, for the module <output.rs>
           makes (they sit side by side). It needs egui_kittest 0.36 with its snapshot and wgpu
           features as a dev-dependency.
texts      Lists the texts the generated code passes to the translate function, once each, as a
           JSON object that maps each text to itself, for a translator to fill in. It goes to the
           standard output, or to <texts.json>, which is never replaced unless --force is given
           (it may hold translations). With --pot it is a gettext template instead, one entry to
           each text with an empty translation, for Poedit and other tools.
--check    Writes nothing. Says what is missing or out of date, and exits with 1 if anything is.
           Line endings are not compared.

verify     For a continuous-integration job. For each design, checks that it opens (with the files it
           imports), that it has no warnings, and, when --code (and --tests) follow it, that the
           checked-in code is what the designer would write now. Writes nothing and compiles
           nothing: the project's own build does that. Any number of designs may be given; --code
           and --tests belong to the design before them. --allow-warnings lets warnings pass.

Exit status: 0 done (or up to date), 1 out of date (--check only), 2 could not do it.
Warnings about the design are written to the error output.
The generated code needs one version of egui only, which is named below and in the file itself.
";

/// What was asked for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    Texts {
        input: String,
        output: Option<String>,
        force: bool,
        pot: bool,
    },
    Generate {
        input: String,
        output: String,
        tests: Option<String>,
        check: bool,
    },
    Verify {
        designs: Vec<Design>,
        allow_warnings: bool,
    },
}

/// One design to verify, and the checked-in files that should have come from it.
#[derive(Debug, PartialEq, Eq)]
struct Design {
    input: String,
    code: Option<String>,
    tests: Option<String>,
}

fn parse(args: &[String]) -> Result<Command, String> {
    let mut it = args.iter();
    match it.next().map(String::as_str) {
        None | Some("--help" | "-h" | "help") => return Ok(Command::Help),
        Some("--version" | "-V") => return Ok(Command::Version),
        Some("generate") => {}
        Some("texts") => return parse_texts(it),
        Some("verify") => return parse_verify(it),
        Some(other) => return Err(format!("unknown command \"{other}\"")),
    }
    let (mut input, mut output, mut tests, mut check) = (None, None, None, false);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--check" => check = true,
            "-o" | "--output" => {
                output = Some(it.next().ok_or("-o needs a file name")?.clone());
            }
            "--tests" => {
                tests = Some(it.next().ok_or("--tests needs a file name")?.clone());
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option \"{flag}\"")),
            file if input.is_none() => input = Some(file.to_owned()),
            extra => return Err(format!("unexpected \"{extra}\": one design at a time")),
        }
    }
    Ok(Command::Generate {
        input: input.ok_or("which design? give the .frx file")?,
        output: output.ok_or("where should the code go? give -o <output.rs>")?,
        tests,
        check,
    })
}

fn parse_verify<'a>(mut it: impl Iterator<Item = &'a String>) -> Result<Command, String> {
    let mut designs: Vec<Design> = Vec::new();
    let mut allow_warnings = false;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--allow-warnings" => allow_warnings = true,
            "--code" | "--tests" => {
                let file = it.next().ok_or(format!("{arg} needs a file name"))?.clone();
                let design = designs
                    .last_mut()
                    .ok_or(format!("{arg} comes after the design it belongs to"))?;
                let slot = if arg == "--code" {
                    &mut design.code
                } else {
                    &mut design.tests
                };
                if slot.replace(file).is_some() {
                    return Err(format!("{arg} given twice for {}", design.input));
                }
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option \"{flag}\"")),
            file => designs.push(Design {
                input: file.to_owned(),
                code: None,
                tests: None,
            }),
        }
    }
    if designs.is_empty() {
        return Err("which design? give at least one .frx file".into());
    }
    if let Some(d) = designs
        .iter()
        .find(|d| d.tests.is_some() && d.code.is_none())
    {
        return Err(format!(
            "--tests for {} needs --code too (the test is for the module it makes)",
            d.input
        ));
    }
    Ok(Command::Verify {
        designs,
        allow_warnings,
    })
}

fn parse_texts<'a>(mut it: impl Iterator<Item = &'a String>) -> Result<Command, String> {
    let (mut input, mut output, mut force, mut pot) = (None, None, false, false);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--force" => force = true,
            "--pot" => pot = true,
            "-o" | "--output" => {
                output = Some(it.next().ok_or("-o needs a file name")?.clone());
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option \"{flag}\"")),
            file if input.is_none() => input = Some(file.to_owned()),
            extra => return Err(format!("unexpected \"{extra}\": one design at a time")),
        }
    }
    Ok(Command::Texts {
        input: input.ok_or("which design? give the .frx file")?,
        output,
        force,
        pot,
    })
}

/// Runs the command in `args` (without the program's name), writing what it says to `out` and
/// the problems to `err`, and returns the exit status.
pub fn run(args: &[String], out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    let command = match parse(args) {
        Ok(c) => c,
        Err(message) => {
            let _ = writeln!(err, "error: {message}\n\n{USAGE}");
            return FAILED;
        }
    };
    match command {
        Command::Help => {
            let _ = write!(out, "{USAGE}");
            let _ = writeln!(out, "Needs egui {}.", angland_codegen::EGUI_VERSION);
            OK
        }
        Command::Version => {
            let _ = writeln!(out, "angland-cli {}", env!("CARGO_PKG_VERSION"));
            OK
        }
        Command::Texts {
            input,
            output,
            force,
            pot,
        } => texts(&input, output.as_deref(), force, pot, out, err),
        Command::Generate {
            input,
            output,
            tests,
            check,
        } => generate(&input, &output, tests.as_deref(), check, out, err),
        Command::Verify {
            designs,
            allow_warnings,
        } => verify(&designs, allow_warnings, out, err),
    }
}

/// Checks each design without writing anything, and says everything that is wrong before it
/// stops. The result is the worst thing found.
fn verify(
    designs: &[Design],
    allow_warnings: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let mut status = OK;
    for d in designs {
        let doc = match Document::load_file_strict(Path::new(&d.input)) {
            Ok(doc) => doc,
            Err(e) => {
                let _ = writeln!(err, "error: {e}");
                status = FAILED;
                continue;
            }
        };
        let generated = angland_codegen::generate(&doc, angland_model::bundled_font_files());
        let mut problems: Vec<String> = Vec::new();
        if !allow_warnings {
            problems.extend(generated.warnings.iter().map(|w| format!("warning: {w}")));
        }
        if let Some(code) = &d.code {
            problems.extend(angland_codegen::files::stale(Path::new(code), &generated));
            if let Some(tests) = &d.tests {
                let stem = Path::new(code)
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("ui");
                let text =
                    angland_codegen::generate_test(&doc, &angland_codegen::module_name(stem));
                problems.extend(angland_codegen::files::stale_text(Path::new(tests), &text));
            }
        }
        if problems.is_empty() {
            let _ = writeln!(out, "{}: ok", d.input);
            continue;
        }
        for p in &problems {
            let _ = writeln!(err, "{}: {p}", d.input);
        }
        if let Some(code) = &d.code {
            let again = d
                .tests
                .as_ref()
                .map_or(String::new(), |t| format!(" --tests {t}"));
            let _ = writeln!(
                err,
                "{}: to bring the code up to date: angland-cli generate {} -o {code}{again}",
                d.input, d.input
            );
        }
        if status == OK {
            status = STALE;
        }
    }
    status
}

fn texts(
    input: &str,
    output: Option<&str>,
    force: bool,
    pot: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let doc = match Document::load_file_strict(Path::new(input)) {
        Ok(d) => d,
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            return FAILED;
        }
    };
    let json = if pot {
        angland_codegen::texts_pot(&doc)
    } else {
        angland_codegen::texts_json(&doc)
    };
    let Some(output) = output else {
        let _ = write!(out, "{json}");
        return OK;
    };
    if !force && Path::new(output).exists() {
        let _ = writeln!(
            err,
            "error: {output} already exists, and may hold translations, so it was not replaced. Use --force to replace it."
        );
        return FAILED;
    }
    match std::fs::write(output, json) {
        Ok(()) => {
            let _ = writeln!(out, "wrote {output}");
            OK
        }
        Err(e) => {
            let _ = writeln!(err, "error: could not write {output}: {e}");
            FAILED
        }
    }
}

fn generate(
    input: &str,
    output: &str,
    tests: Option<&str>,
    check: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let doc = match Document::load_file_strict(Path::new(input)) {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(err, "error: {e}");
            return FAILED;
        }
    };
    let generated = angland_codegen::generate(&doc, angland_model::bundled_font_files());
    for w in &generated.warnings {
        let _ = writeln!(err, "warning: {w}");
    }
    let path = Path::new(output);
    let test = tests.map(|t| {
        let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("ui");
        (
            Path::new(t),
            angland_codegen::generate_test(&doc, &angland_codegen::module_name(stem)),
        )
    });
    if check {
        let mut problems = angland_codegen::files::stale(path, &generated);
        if let Some((test_path, text)) = &test {
            problems.extend(angland_codegen::files::stale_text(test_path, text));
        }
        if problems.is_empty() {
            let _ = writeln!(out, "{output} is up to date");
            return OK;
        }
        for p in problems {
            let _ = writeln!(err, "{p}");
        }
        let again = tests.map_or(String::new(), |t| format!(" --tests {t}"));
        let _ = writeln!(err, "run: angland-cli generate {input} -o {output}{again}");
        return STALE;
    }
    if let Some((test_path, text)) = &test
        && let Err(message) = angland_codegen::files::write_text(test_path, text)
    {
        let _ = writeln!(err, "error: {message}");
        return FAILED;
    }
    match angland_codegen::files::write(path, &generated) {
        Ok(files) => {
            if let Some(t) = tests {
                let _ = writeln!(out, "wrote {t}");
            }
            let _ = writeln!(
                out,
                "wrote {output}{}",
                match files {
                    1 => String::new(),
                    n => format!(" and {} font file{}", n - 1, if n == 2 { "" } else { "s" }),
                }
            );
            let _ = writeln!(
                out,
                "(the code needs egui {}, and no other version)",
                angland_codegen::EGUI_VERSION
            );
            OK
        }
        Err(message) => {
            let _ = writeln!(err, "error: {message}");
            FAILED
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run_with(args: &[&str]) -> (u8, String, String) {
        let args: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let code = run(&args, &mut out, &mut err);
        (
            code,
            String::from_utf8(out).unwrap(),
            String::from_utf8(err).unwrap(),
        )
    }

    fn sample(name: &str) -> String {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../samples")
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    /// A scratch folder that is deleted when it goes out of scope, even if the test fails.
    struct Scratch(std::path::PathBuf);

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
        let dir = std::env::temp_dir().join(format!("angland-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Scratch(dir)
    }

    #[test]
    fn help_and_version_work_and_nothing_is_an_error_to_ask_for() {
        assert_eq!(run_with(&[]).0, OK);
        let (code, out, _) = run_with(&["--help"]);
        assert!((code, out.contains("--check")) == (OK, true));
        assert!(run_with(&["--version"]).1.starts_with("angland-cli "));
    }

    #[test]
    fn it_lists_the_texts_and_never_replaces_a_file_without_being_told() {
        let (code, out, _) = run_with(&["texts", &sample("translated.frx")]);
        assert_eq!(code, OK);
        assert!(
            out.starts_with("{\n  \"") && out.ends_with("\n}\n"),
            "{out}"
        );

        let dir = temp("texts");
        let file = dir.join("texts.json").to_string_lossy().into_owned();
        let args = ["texts", &sample("translated.frx"), "-o", &file];
        assert_eq!(run_with(&args).0, OK);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), out);
        std::fs::write(&file, "translated").unwrap();
        let (code, _, err) = run_with(&args);
        assert!(code == FAILED && err.contains("--force"), "{err}");
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "translated");
        let forced = ["texts", &sample("translated.frx"), "-o", &file, "--force"];
        assert_eq!(run_with(&forced).0, OK);
        assert_eq!(std::fs::read_to_string(&file).unwrap(), out);
        assert_eq!(run_with(&["texts"]).0, FAILED);
        let (code, pot, _) = run_with(&["texts", &sample("translated.frx"), "--pot"]);
        assert!(
            code == OK
                && pot.starts_with(
                    "msgid \"\"
msgstr \"\""
                )
                && pot.contains(
                    "
msgid \""
                ),
            "{pot}"
        );
    }

    #[test]
    fn a_design_that_imports_components_is_generated_with_them_and_refused_without() {
        let dir = temp("imports");
        let out = dir.join("ui.rs").to_string_lossy().into_owned();
        let (code, _, err) = run_with(&["generate", &sample("imports.frx"), "-o", &out]);
        assert_eq!(code, OK, "{err}");
        assert!(std::fs::read_to_string(&out).unwrap().contains("Name"));
        // Beside nothing it imports from, it can't be made into code that is not what was designed.
        let alone = dir.join("imports.frx");
        std::fs::copy(sample("imports.frx"), &alone).unwrap();
        let (code, _, err) = run_with(&[
            "generate",
            &alone.to_string_lossy(),
            "-o",
            &dir.join("again.rs").to_string_lossy(),
        ]);
        assert!(code == FAILED && err.contains("components.frx"), "{err}");
    }

    #[test]
    fn a_bad_command_line_is_refused_with_the_usage() {
        for args in [
            &["nonsense"][..],
            &["generate"],
            &["generate", "a.frx"],
            &["generate", "a.frx", "-o"],
            &["generate", "a.frx", "b.frx", "-o", "x.rs"],
            &["generate", "a.frx", "-o", "x.rs", "--wat"],
        ] {
            let (code, _, err) = run_with(args);
            assert_eq!(code, FAILED, "{args:?}");
            assert!(err.contains("error:") && err.contains("Usage:"), "{err}");
        }
    }

    #[test]
    fn it_generates_what_the_designer_does_and_checks_it() {
        let dir = temp("generate");
        let output = dir.join("src/ui.rs");
        let (input, output) = (sample("form.frx"), output.to_string_lossy().into_owned());

        // Not there yet: stale, and nothing is written by checking.
        let (code, _, err) = run_with(&["generate", &input, "-o", &output, "--check"]);
        assert_eq!(code, STALE, "{err}");
        assert!(err.contains("is missing") && err.contains("run: angland-cli generate"));
        assert!(!Path::new(&output).exists());

        let (code, out, err) = run_with(&["generate", &input, "-o", &output]);
        assert_eq!((code, err.as_str()), (OK, ""), "{out}");
        let doc = Document::from_ron(&std::fs::read_to_string(&input).unwrap()).unwrap();
        let want = angland_codegen::generate(&doc, angland_model::bundled_font_files()).code;
        assert_eq!(std::fs::read_to_string(&output).unwrap(), want);

        let (code, out, _) = run_with(&["generate", &input, "-o", &output, "--check"]);
        assert_eq!((code, out.contains("up to date")), (OK, true));

        // A different design makes it stale.
        let other = sample("controls.frx");
        let (code, ..) = run_with(&["generate", &other, "-o", &output, "--check"]);
        assert_eq!(code, STALE);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn it_writes_and_checks_a_screen_test_when_asked() {
        let dir = temp("tests");
        let (input, output, tests) = (
            sample("form.frx"),
            dir.join("src/main_form.rs").to_string_lossy().into_owned(),
            dir.join("src/form_tests.rs").to_string_lossy().into_owned(),
        );
        let args = ["generate", &input, "-o", &output, "--tests", &tests];
        let (code, ..) = run_with(&args);
        assert_eq!(code, OK);
        let text = std::fs::read_to_string(&tests).unwrap();
        assert!(text.contains("use super::main_form;"), "{text}");
        assert!(text.contains("harness.snapshot(\"main_form\")"), "{text}");

        let check = [&args[..], &["--check"]].concat();
        assert_eq!(run_with(&check).0, OK);
        std::fs::write(&tests, "// Generated by Angland.\n// old\n").unwrap();
        let (code, _, err) = run_with(&check);
        assert_eq!(code, STALE);
        assert!(err.contains("form_tests.rs is out of date"), "{err}");
        assert!(err.contains("--tests"), "{err}");

        // Someone's own test file is not replaced.
        std::fs::write(&tests, "// mine\n").unwrap();
        let (code, _, err) = run_with(&args);
        assert_eq!(code, FAILED);
        assert!(err.contains("not made by Angland"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fonts_a_design_uses_are_written_beside_the_code() {
        let dir = temp("fonts");
        let (input, output) = (
            sample("form.frx"),
            dir.join("ui.rs").to_string_lossy().into_owned(),
        );
        let doc = Document::from_ron(&std::fs::read_to_string(&input).unwrap()).unwrap();
        let g = angland_codegen::generate(&doc, angland_model::bundled_font_files());
        let (code, out, _) = run_with(&["generate", &input, "-o", &output]);
        assert_eq!(code, OK);
        for f in &g.fonts {
            assert!(dir.join(&f.path).exists(), "{}", f.path);
        }
        assert_eq!(out.contains("font file"), !g.fonts.is_empty(), "{out}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_file_that_is_not_ours_is_never_replaced_and_bad_input_is_an_error() {
        let dir = temp("theirs");
        let theirs = dir.join("ui.rs");
        std::fs::write(&theirs, "// mine\n").unwrap();
        let (code, _, err) = run_with(&[
            "generate",
            &sample("form.frx"),
            "-o",
            &theirs.to_string_lossy(),
        ]);
        assert_eq!(code, FAILED);
        assert!(err.contains("not made by Angland"), "{err}");
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "// mine\n");

        let bad = dir.join("bad.frx");
        std::fs::write(&bad, "not a design").unwrap();
        let (code, _, err) = run_with(&["generate", &bad.to_string_lossy(), "-o", "x.rs"]);
        assert_eq!(code, FAILED);
        assert!(err.contains("bad.frx"), "{err}");
        let (code, _, err) = run_with(&["generate", "/no/such.frx", "-o", "x.rs"]);
        assert_eq!(code, FAILED);
        assert!(err.contains("could not read"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn warnings_about_the_design_go_to_the_error_output() {
        let (code, out, err) = run_with(&[
            "generate",
            &sample("own-types.frx"),
            "-o",
            &temp("warn").join("ui.rs").to_string_lossy(),
        ]);
        assert_eq!(code, OK, "{err}");
        assert!(
            err.contains("warning:") && err.contains("no binding"),
            "{err}"
        );
        assert!(!out.contains("warning"));
    }

    #[test]
    fn verify_checks_designs_and_their_code_and_writes_nothing() {
        let dir = temp("verify");
        let (form, code) = (
            sample("form.frx"),
            dir.join("ui.rs").to_string_lossy().into_owned(),
        );
        // No code yet: stale, and nothing written.
        let (status, _, err) = run_with(&["verify", &form, "--code", &code]);
        assert!(status == STALE && err.contains("is missing"), "{err}");
        assert!(err.contains("angland-cli generate"), "{err}");
        assert!(!Path::new(&code).exists());

        assert_eq!(run_with(&["generate", &form, "-o", &code]).0, OK);
        let (status, out, err) = run_with(&["verify", &form, "--code", &code]);
        assert_eq!((status, err.as_str()), (OK, ""), "{out}");
        assert!(out.contains("form.frx: ok"), "{out}");
        // Without --code only the design itself is checked.
        assert_eq!(run_with(&["verify", &form, &sample("sign-in.frx")]).0, OK);
        // Another design's code is out of date for this one.
        let (status, ..) = run_with(&["verify", &sample("controls.frx"), "--code", &code]);
        assert_eq!(status, STALE);

        // A design with warnings fails, unless that is allowed.
        let own = sample("own-types.frx");
        let (status, _, err) = run_with(&["verify", &own]);
        assert!(status == STALE && err.contains("no binding"), "{err}");
        assert_eq!(run_with(&["verify", &own, "--allow-warnings"]).0, OK);

        // Every design is looked at; an unreadable one is the worst result.
        let (status, out, err) = run_with(&["verify", &own, "/no/such.frx", &form]);
        assert_eq!(status, FAILED, "{err}");
        assert!(
            out.contains("form.frx: ok") && err.contains("could not read"),
            "{out}{err}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verify_checks_the_screen_test_and_refuses_a_confused_command_line() {
        let dir = temp("verify-tests");
        let form = sample("form.frx");
        let code = dir.join("ui.rs").to_string_lossy().into_owned();
        let tests = dir.join("ui_tests.rs").to_string_lossy().into_owned();
        assert_eq!(
            run_with(&["generate", &form, "-o", &code, "--tests", &tests]).0,
            OK
        );
        let args = ["verify", &form, "--code", &code, "--tests", &tests];
        assert_eq!(run_with(&args).0, OK);
        std::fs::write(&tests, "// Generated by Angland.\n// old\n").unwrap();
        let (status, _, err) = run_with(&args);
        assert!(
            status == STALE && err.contains("ui_tests.rs is out of date"),
            "{err}"
        );

        for bad in [
            &["verify"][..],
            &["verify", "--code", "x.rs"],
            &["verify", "a.frx", "--tests", "t.rs"],
            &["verify", "a.frx", "--code", "x.rs", "--code", "y.rs"],
            &["verify", "a.frx", "--wat"],
            &["verify", "a.frx", "--code"],
        ] {
            let (status, _, err) = run_with(bad);
            assert_eq!(status, FAILED, "{bad:?}");
            assert!(err.contains("error:"), "{err}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
