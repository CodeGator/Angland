//! Generates Rust from an Angland design without the designer, for a terminal or a build script.
//!
//! ```text
//! angland-cli generate ui.ron -o src/ui.rs          write the code, and its fonts beside it
//! angland-cli generate ui.ron -o src/ui.rs --check  say whether what is there is up to date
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
  angland-cli generate <design.ron> -o <output.rs> [--check]
  angland-cli --help | --version

generate   Writes the Rust code to <output.rs>, and the fonts it uses to a fonts folder beside
           it. A file there that Angland did not make is never replaced.
--check    Writes nothing. Says what is missing or out of date, and exits with 1 if anything is.
           Line endings are not compared.

Exit status: 0 done (or up to date), 1 out of date (--check only), 2 could not do it.
Warnings about the design are written to the error output.
";

/// What was asked for.
#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    Generate {
        input: String,
        output: String,
        check: bool,
    },
}

fn parse(args: &[String]) -> Result<Command, String> {
    let mut it = args.iter();
    match it.next().map(String::as_str) {
        None | Some("--help" | "-h" | "help") => return Ok(Command::Help),
        Some("--version" | "-V") => return Ok(Command::Version),
        Some("generate") => {}
        Some(other) => return Err(format!("unknown command \"{other}\"")),
    }
    let (mut input, mut output, mut check) = (None, None, false);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--check" => check = true,
            "-o" | "--output" => {
                output = Some(it.next().ok_or("-o needs a file name")?.clone());
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option \"{flag}\"")),
            file if input.is_none() => input = Some(file.to_owned()),
            extra => return Err(format!("unexpected \"{extra}\": one design at a time")),
        }
    }
    Ok(Command::Generate {
        input: input.ok_or("which design? give the .ron file")?,
        output: output.ok_or("where should the code go? give -o <output.rs>")?,
        check,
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
            OK
        }
        Command::Version => {
            let _ = writeln!(out, "angland-cli {}", env!("CARGO_PKG_VERSION"));
            OK
        }
        Command::Generate {
            input,
            output,
            check,
        } => generate(&input, &output, check, out, err),
    }
}

fn generate(
    input: &str,
    output: &str,
    check: bool,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let text = match std::fs::read_to_string(input) {
        Ok(t) => t,
        Err(e) => {
            let _ = writeln!(err, "error: could not read {input}: {e}");
            return FAILED;
        }
    };
    let doc = match Document::from_ron(&text) {
        Ok(d) => d,
        Err(e) => {
            let _ = writeln!(err, "error: {input}: {e}");
            return FAILED;
        }
    };
    let generated = angland_codegen::generate(&doc, angland_model::bundled_font_files());
    for w in &generated.warnings {
        let _ = writeln!(err, "warning: {w}");
    }
    let path = Path::new(output);
    if check {
        let problems = angland_codegen::files::stale(path, &generated);
        if problems.is_empty() {
            let _ = writeln!(out, "{output} is up to date");
            return OK;
        }
        for p in problems {
            let _ = writeln!(err, "{p}");
        }
        let _ = writeln!(err, "run: angland-cli generate {input} -o {output}");
        return STALE;
    }
    match angland_codegen::files::write(path, &generated) {
        Ok(files) => {
            let _ = writeln!(
                out,
                "wrote {output}{}",
                match files {
                    1 => String::new(),
                    n => format!(" and {} font file{}", n - 1, if n == 2 { "" } else { "s" }),
                }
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

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("angland-cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn help_and_version_work_and_nothing_is_an_error_to_ask_for() {
        assert_eq!(run_with(&[]).0, OK);
        let (code, out, _) = run_with(&["--help"]);
        assert!((code, out.contains("--check")) == (OK, true));
        assert!(run_with(&["--version"]).1.starts_with("angland-cli "));
    }

    #[test]
    fn a_bad_command_line_is_refused_with_the_usage() {
        for args in [
            &["nonsense"][..],
            &["generate"],
            &["generate", "a.ron"],
            &["generate", "a.ron", "-o"],
            &["generate", "a.ron", "b.ron", "-o", "x.rs"],
            &["generate", "a.ron", "-o", "x.rs", "--wat"],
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
        let (input, output) = (sample("form.ron"), output.to_string_lossy().into_owned());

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
        let other = sample("controls.ron");
        let (code, ..) = run_with(&["generate", &other, "-o", &output, "--check"]);
        assert_eq!(code, STALE);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fonts_a_design_uses_are_written_beside_the_code() {
        let dir = temp("fonts");
        let (input, output) = (
            sample("form.ron"),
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
            &sample("form.ron"),
            "-o",
            &theirs.to_string_lossy(),
        ]);
        assert_eq!(code, FAILED);
        assert!(err.contains("not made by Angland"), "{err}");
        assert_eq!(std::fs::read_to_string(&theirs).unwrap(), "// mine\n");

        let bad = dir.join("bad.ron");
        std::fs::write(&bad, "not a design").unwrap();
        let (code, _, err) = run_with(&["generate", &bad.to_string_lossy(), "-o", "x.rs"]);
        assert_eq!(code, FAILED);
        assert!(err.contains("bad.ron"), "{err}");
        let (code, _, err) = run_with(&["generate", "/no/such.ron", "-o", "x.rs"]);
        assert_eq!(code, FAILED);
        assert!(err.contains("could not read"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn warnings_about_the_design_go_to_the_error_output() {
        let (code, out, err) = run_with(&[
            "generate",
            &sample("own-types.ron"),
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
}
