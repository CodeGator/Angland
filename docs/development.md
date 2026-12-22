# Developing Angland

## The shape of it

```
angland-model      Document { root: Node { id, name, widget, children } }, History<T>, RON
      ^
angland-runtime    show(ui, &Document, &mut State, Options) -> draws it; State remembers values,
      ^            fired actions and where each widget was drawn; design::drop_spot works out
      |            where a dropped widget would go
angland-codegen    generate(&Document, bundled fonts) -> Generated { code, fonts, warnings }: the
      |            same drawing written out as Rust that needs only egui (plan.rs names things,
      |            widgets.rs writes each widget, support.rs.txt is the helper code every file
      |            carries, theme.rs writes apply_theme)
angland-cli        texts (the list of texts to translate, from codegen's `texts`), generate / generate --check / verify (for CI: opens, no warnings, code up to date) on a .frx file, using codegen's `files::write` and
      |            `files::stale` (the same ones the designer's Export uses)
angland-build      generate(design, output) for a build.rs: rerun-if-changed, warnings to Cargo,
      |            writes only when the output differs; generate_with_test also writes the screen test
angland-runtime Repeat: `row_copy` clones the children per sample row with bindings rewritten to
      |            `list[i].field`. angland-codegen: `plan.rows` marks nodes in rows (their functions
      |            take `row`), `plan.dead` the rows it cannot draw.
angland-runtime `Reloader` (not wasm): follows a .frx file by modified time, keeps the last good
      |            design when a save is broken; examples/live draws with it
angland-codegen `generate_test(doc, module)` (screen_test.rs): an egui_kittest snapshot test of the
      |            generated module; `files::write_text` / `stale_text` write and check it
angland-codegen-check   (tests only) build.rs generates Rust for samples/ and a document of
      |            every widget into OUT_DIR, so building it compiles the output; parity.rs
      |            checks it uses the same room as `angland_runtime::show`
angland-app        the editor: App holds the document, selection, views and panels; `session.rs`
      |            groups the undo history (`Edits`), the file (`FileState`) and a drag (`DragState`)
```

The model has no egui in it, so a code generator can read the same tree without drawing anything.
The runtime is the only place that knows how a widget becomes egui calls: the canvas, the preview
and a program loading a saved file all go through `show`.

## Layout

`Node::layout` (`angland-model/src/layout.rs`) holds how a node is sized and placed: `width` and
`height` (`Size`), `align`, `content` (`along`/`across` for rows, columns and groups), `margin` and
`padding`. It is separate from the widget, so every kind
has it. The runtime applies it in wrappers around each node (`render::node`): margin, then
alignment, then size, then the widget or the layout itself. A file saves only the fields that differ
from the starting layout. See "Layout rules" in HANDOFF.md for what egui can and can't do.

## How the designer works

- **Canvas** (`canvas.rs`): `show` draws the document with `Options { design: true }`, which
  outlines layouts and gives empty ones room. `State` records each widget's rectangle; a
  transparent layer over it turns clicks into selection (`State::node_at`, the smallest rectangle
  under the pointer) and a palette drag into a drop (`design::drop_spot`: the innermost layout under
  the pointer, and the position among its children along its direction).
- **Preview**: the same `show` without `design`, with a `State` of its own, so values typed in
  preview don't touch the design. A clicked button's `action` lands in `State::fired`.
- **Properties** (`Widget::props_mut`): each widget lists its editable properties as `Prop`s, and
  the inspector draws them; a new widget needs no inspector code, only its `props_mut` arm.
- **Undo** (`app.rs`, `session.rs`): a frame compares the document with the last frame's
  (`Edits::baseline`), but only if something borrowed it mutably since (`Tracked`; the compare
  still decides, as a borrow may change nothing). A change starts an
  edit (its "before" is kept); the edit joins the history when the pointer is up and no text box
  has focus. Undo and redo swap whole snapshots.
- **Files** (`files.rs`): `rfd` async dialogs, run on a thread natively and as a task in the
  browser; answers come back through a channel polled once a frame. Reading and saving a known path run on a
  thread too. Failures go through `App::problem` (red in the status bar until dismissed).

## The user guide

Help > User guide (F1) is `crates/angland-app/src/guide.rs`: the text is a list of sections in the
file, shown in a window with a contents list, and its last section, the keys, is `SHORTCUTS`
there. Its pictures are the README's (`docs/images/`). Change it when you change what it describes;
its tests check that it names every kind of widget, palette group and panel, so a new one fails
until it is written up. `cargo test -p angland-app guide_pictures -- --ignored` draws some of it into
`shots/` to look at.

## Adding a widget

1. `Kind` and `Widget` in `crates/angland-model/src/widget.rs`: the variant, `Kind::ALL`, `name`,
   `category` (layouts are the containers), `Widget::new`, `kind`, `props_mut`, `binding` if it
   keeps a value, and `flow` if it is a layout (row, column or grid: it decides how drops work).
2. How it is drawn: `crates/angland-runtime/src/render/` (`leaf.rs` for a widget with no children, `container.rs` for a
   layout; `mod.rs` dispatches, `wrap.rs` has margin, alignment and size). Drops into a
   new kind of flow need a rule in `design.rs` (`drop_spot` and `spot_for`).
3. The same drawing as generated code: `crates/angland-codegen/src/widgets.rs` (`body` or
   `lay_out`), and a value it keeps in `plan.rs` (`value_of`). Anything the renderer does around a
   widget (margin, alignment, size, style) lives twice: in `render/wrap.rs` and in
   `angland-codegen/src/support.rs.txt`; change both. `cargo test -p angland-codegen-check`
   compiles the output and compares it with the designer, so a mismatch fails there.
4. A test (the model's file round trip is the pattern), and a line in the sample if it's worth it.
5. A line in the user guide (`guide.rs`, under Widgets or Layouts, and wherever it has a property
   worth saying); a test fails until the kind is named there.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --target wasm32-unknown-unknown -p angland-app
```

## Browser build

`cargo xtask web` builds `angland-app` for `wasm32-unknown-unknown`, runs `wasm-bindgen` and copies
`crates/angland-app/web/index.html` next to the output in `dist/web`. The `wasm-bindgen` command
must be the same version as the library in `Cargo.lock`.

## The Windows installer

`tools/build-installer.ps1` builds the release programs and `target\installer\Angland-<version>-x64.msi`
from `installer/angland.wxs`. It needs the WiX Toolset
(`dotnet tool install --global wix --version 5.0.2`, then
`wix extension add -g WixToolset.UI.wixext/5.0.2`). The installer puts the designer and
`angland-cli` in Program Files, adds a Start-menu shortcut and makes `.frx` files open in the
designer (it is started with the file's path, which `App::open_file` opens). Never change the
`UpgradeCode` in the `.wxs`: Windows uses it to see a newer Angland as an upgrade. The icon is drawn
by `cargo xtask icon` (`xtask/src/icon.rs`) into `assets/`.

## README pictures

`docs/images/` holds the pictures in the README. They are drawn without a window by
`crates/angland-app/src/pictures.rs`; after a change to how the designer looks, make them again with
`cargo test -p angland-app readme_pictures -- --ignored` (it needs a GPU, as the snapshot tests do).
