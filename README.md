# Angland

A visual designer for [egui](https://github.com/emilk/egui) user interfaces, written in Rust and
in egui. It runs as a desktop program and in a web browser.

Drag widgets from the palette onto the canvas, arrange them in vertical and horizontal layouts,
set their properties, try the result in Preview, and save it as a `.frx` file. A program can load
that file at run time with the `angland-runtime` crate, or turn the design into Rust code (Code
view, File → Export Rust, or `angland-cli generate` from a terminal) that needs only egui, version
0.36 exactly (the generated file says so at the top). The
generated code can keep its values in a type of your own program (see `docs/roadmap.md`).

**Status:** version 0.1.0, under construction and unreleased. See [HANDOFF.md](HANDOFF.md).

## Building

You need Rust (the version pinned in `.github/workflows/check.yml`).

```sh
cargo run -p angland-app            # the designer, in a window
cargo test --workspace
```

For the browser:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version <the wasm-bindgen version in Cargo.lock>
cargo xtask web                     # writes dist/web; serve that folder over HTTP
```

`samples/sign-in.frx` is a small design to open.

## Layout of the repository

| Crate | What it is |
|---|---|
| `angland-model` | The document: widget tree, editing operations, undo history, RON files. No egui. |
| `angland-runtime` | Draws a document with egui; also finds where a dropped widget would go. |
| `angland-codegen` | Turns a document into Rust that draws it with egui, with its state, actions and theme. |
| `angland-codegen-check` | Tests only: builds the samples as generated Rust and compares them with the designer. |
| `angland-cli` | `angland-cli generate design.frx -o src/ui.rs [--tests src/ui_tests.rs] [--check]`: the same Rust, without the designer, and optionally an `egui_kittest` snapshot test of the screen. |
| `angland-build` | The same for a program's `build.rs`: `angland_build::generate("ui.frx", "src/ui.rs")`. |
| `angland-app` | The designer itself (`angland` program, and the web entry point). |
| `xtask` | `cargo xtask version`, `cargo xtask web`. |

## Licence

GPL-3.0-or-later. See [LICENSE](LICENSE).

## Fonts

Inter and JetBrains Mono (both SIL Open Font License 1.1) are built in; see
`crates/angland-model/fonts/`. Fonts you import are stored inside your design file, so check
that their licences allow that.
