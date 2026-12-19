//! Builds the browser version: the app compiled to WebAssembly, with its page.

use std::path::Path;
use std::process::Command;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

const TARGET: &str = "wasm32-unknown-unknown";

/// Compiles `angland-app` for the web and writes a folder `dist/web` that any static server can
/// serve. Needs the `wasm32-unknown-unknown` target and `wasm-bindgen-cli`, of the same version
/// as the `wasm-bindgen` in `Cargo.lock`.
pub(crate) fn build(root: &Path) -> Result<()> {
    run(Command::new("cargo")
        .args([
            "build",
            "--release",
            "--package",
            "angland-app",
            "--bin",
            "angland",
        ])
        .args(["--target", TARGET])
        .current_dir(root))?;

    let wasm = root.join(format!("target/{TARGET}/release/angland.wasm"));
    let out = root.join("dist/web");
    std::fs::create_dir_all(&out)?;
    let bindgen = Command::new("wasm-bindgen")
        .args([
            "--target",
            "web",
            "--no-typescript",
            "--out-name",
            "angland",
            "--out-dir",
        ])
        .arg(&out)
        .arg(&wasm)
        .current_dir(root)
        .status();
    match bindgen {
        Ok(s) if s.success() => {}
        Ok(_) => return Err("wasm-bindgen failed (is its version the one in Cargo.lock?)".into()),
        Err(e) => {
            return Err(format!(
                "could not run wasm-bindgen ({e}); install it with \
                 `cargo install wasm-bindgen-cli --version <the wasm-bindgen version in Cargo.lock>`"
            )
            .into());
        }
    }
    std::fs::copy(
        root.join("crates/angland-app/web/index.html"),
        out.join("index.html"),
    )?;
    println!(
        "Built {}. Serve that folder over HTTP to try it.",
        out.display()
    );
    Ok(())
}

fn run(command: &mut Command) -> Result<()> {
    if command.status()?.success() {
        Ok(())
    } else {
        Err("the build failed".into())
    }
}
