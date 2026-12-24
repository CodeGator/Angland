# Angland — handoff

Where the project stands, what was decided and what is open. How the code works is in
[docs/development.md](docs/development.md).

**Keep this file short:** replace lines rather than adding sections. No history, test steps or
quotes; git has those.

## Status (2026-12-24)

- **0.7.0** is the working branch. 0.6.0 is released (https://github.com/CodeGator/Angland/releases/tag/v0.6.0:
  installer, portable zip, web zip); the repository is `CodeGator/Angland`, `main` is the last release.
- Built and checked by tests, clippy and `cargo check` for `wasm32-unknown-unknown`: the model, the
  runtime, and the designer (palette, widget list, canvas with drag-and-drop, inspector, undo and
  redo, open and save as RON). Dragging works from the palette to the canvas or the widget list,
  and an existing widget can be dragged on the canvas or in the list to move it. The owner's first
  try found drops landing "hit or miss" (layouts shrank to their children, so the target was
  tiny); layouts are now padded and full width in design mode, and the target layout is outlined
  while dragging, in the canvas and in the widget list at once (`DropHint`: whichever view the
  pointer is over works it out; the list is drawn first, so it sees the canvas's answer a frame
  late). Drags are covered by tests that script the pointer through egui
  (`app.rs` `tests`), but **the owner has not yet confirmed the fix by hand**.
- **Not run at all:** `cargo xtask web` (needs `wasm-bindgen-cli` installed, of the version in
  `Cargo.lock`, and was not), the browser build in a browser, `release.yml`, and `cargo deny`.
- **Styling, steps 1 and 2 of 3 are in.** Step 1: each node has a `Layout` (width/height Natural,
  Fixed or Fill; Align; Margin; Padding), in the inspector. Step 2: a per-document `Theme`
  (`angland-model/src/theme.rs`: dark/light base, accent, optional background/surface/input/text
  colors, text sizes, fonts, gap, button padding, rounding), edited in the right panel's Theme tab
  and applied by `angland-runtime/src/theme.rs` only inside `show()`'s scope, so the designer keeps
  its own look. Layout `spacing` is `Option` (None = theme's); labels have a text role. Fonts: Inter
  and JetBrains Mono are bundled (OFL, `angland-model/fonts/`); imported .ttf/.otf are embedded in
  the file as base64 (checked with skrifa; 12 MB cap). Traps: egui panics on an unbound named font
  family, so `family_for` falls back until egui has it (a frame after `set_fonts`); fonts are
  global to egui, the style is not. Step 3 is in: each node has a `Style` (`angland-model/src/style.rs`,
  all optional): text color, text size, rounding pass down to children (it is just egui's style in
  a scope, `runtime/src/look.rs`); fill and border are the node's own (a layout paints a frame,
  buttons/inputs/sliders/combo/progress take them as body colors; Label etc. have none, inspector
  says so). Text size scales every text kind in proportion. No bold or italic (egui has no bold
  without a bold font file). Not yet seen in the app by the owner; `samples/form.frx` uses theme and style.
- **Rust code generation is in** (owner's choices): one `ui.rs` needing only egui 0.36, with `State`
  (a field per binding, or per widget name), `Action` (a variant per button action), `apply_theme(ctx)`
  (call every frame; fonts take a frame to arrive) and `show(ui, &mut State) -> Vec<Action>`,
  plus the used fonts as files in `fonts/`. App: Code view, File → Export Rust (a folder; in the
  browser a zip), Copy as Rust. Export refuses to overwrite a `ui.rs` without the Angland header.
  The renderer's wrappers are written twice (`render/wrap.rs` and codegen `support.rs.txt`): keep them in
  step; `angland-codegen-check` compiles every sample and compares used room with the designer.
  Not checked: clicks, the browser zip download by hand. Not yet seen by owner.
- **Own types (roadmap 2):** `Document::root_type` (e.g. `crate::Settings`, set in the Code view)
  makes bindings paths of fields (`account.name`); generated code then has `pub use <root> as
  State;` and no struct of its own. A widget with no valid binding keeps its value in a local and
  warns. Slider/DragValue have a `number` type (f32 default; shown as whole numbers in the preview
  for integer types). Same path with two types only warns (the user's compiler will object).
  A ComboBox/RadioGroup can name an `enum_type` and a variant per item (Copy + PartialEq enum);
  invalid names warn and fall back to a `usize`. `samples/own-types.frx` is compiled in parity.
- **Docking:** the seven panels (Palette, Widgets, Properties, Theme, Design, Preview, Code) are
  `egui_dock` 0.21 tabs (`angland-app/src/dock.rs`), all closable; View lists them with ticks to
  show or hide each, and Reset layout restores the default. The arrangement is saved in eframe's
  storage (`LAYOUT_KEY`, now v2; a saved one with a pane twice is ignored). There is no "mode"
  any more: Code and Preview can sit beside Design.
- **More widgets (item 4):** tooltips, label text marks, colour picker (`[u8; 3]`), tabs, window,
  modal and panel containers, and Image. Window, modal and panel are drawn outside their layout
  when running (`Widget::is_floating`; boxes in the designer); a panel can only be a child of the
  root and is drawn first (`Node::drawn_in_order`). A window and modal set the context's style for
  the time they draw (the title bar comes from it). Images are PNG/JPEG kept in the document
  (`Document::images`), written to `images/` beside the generated code; the program installs
  `egui_extras::install_image_loaders`. Parity compares everything but pictures (decoded on a thread).
- **Conditions (item 5, first part):** every non-floating node has `visible` and `enabled`, a `Gate`
  (always, never, or `When(Condition{binding, test, value})`). A condition that makes no sense
  (unknown binding, wrong test for the value, enum) counts as true and warns in generated code.
  Hidden: nothing drawn, no room (a grid cell is not kept); disabled: `add_enabled_ui(false)`;
  Design draws both dimmed. Done in item 5 as well: shortcuts (below).
- **Repeated rows (item 5, second part):** `Widget::Repeat { list, rows, spacing }` is a column that
  draws its children once per element of the program's own `Vec` (`list`, a path in the root type;
  needs a root type, else it warns and is left out with what is in it). Children bind to fields of the
  element (`done`, not `todos.done`); a condition inside rows means the row's own field first, then
  one outside (`Document::binding_node_from`). Generated: `for row in 0..state.list.len()`, every
  function inside rows takes `row: usize`, a button's action carries it (`Action::Delete(usize)`;
  the same action outside rows is dropped with a warning), and a Custom widget in a row is given the
  element (`&mut state.list[row]`), not the state. Rows can't hold rows, windows, modals or panels.
  The designer/runtime draw `rows` sample rows by cloning the children with bindings rewritten to
  `list[i].field`; only the first row can be selected, the rest are dimmed. Alignment memory (`aligned`,
  `along`) is keyed by node id, so rows share it. `samples/rows.frx` is compiled in parity.
- **Shortcuts (item 5, last part):** a Button has `shortcut` (`Ctrl+S`, `F5`; `angland_model::parse_shortcut`,
  Ctrl means egui's command key, so Cmd on a Mac). It raises the action like a click, only while the button
  is drawn and enabled, and never on the designer's canvas (`Options::design`); in the Preview tab it can
  clash with the designer's own Ctrl+S. A letter or digit needs Ctrl or Alt. Unusable shortcuts (unknown
  key, no action, same as another) are ignored with a warning; the inspector says so as you type.
  **Tab order is left as egui has it**: the order widgets are drawn, which is the design's order
  (owner's choice; egui has no setting for it).
- **Designer comfort (roadmap 7, all done):** Preview tab (`preview.rs`) has a Look (theme's own /
  light / dark, `Options::base`, theme colours that are set stay) and a Size (fit, phone, tablet, laptop,
  desktop, custom; a clipped child ui; windows and dialogs still open over the whole designer).
  Multi-select (`selection.rs`): `selected` is the primary and `more` the rest; Ctrl/Cmd or Shift+click
  toggles on the canvas, in the list Ctrl toggles and Shift selects a range; a selection never holds a
  widget and something inside it, and the top layout only alone. Delete, duplicate, copy, cut and
  dragging (`moved_with`, `Document::move_nodes`) act on all; the inspector then shows only the common
  settings (size, margin, text, fill) and sets what changed on each; Move up/down is for one. Copy
  and paste (`clip.rs`): text starting `// angland-clip 1` holding the widgets and their pictures (not the
  theme); egui's Copy/Cut/Paste events, and Edit > Paste asks with `RequestPaste`; pasted after the
  selected widget or inside the selected layout, with new ids, all or nothing. **Not tried by hand:** the
  clipboard in a browser, and Edit > Paste.
- **Accessible names (roadmap 12, done but for a real screen reader):** `Node::accessible_name` (inspector after Tooltip;
  translated; in `texts`) and `Node::labelled_by` (a Label's id; `resolve_label_links` copies its text into the name of an
  expanded tree, so runtime (`expanded_root`), codegen (`expanded`) and the inspector's picker agree; `remap_links` keeps links
  right when widgets are copied, pasted, imported or put in a use). Runtime `leaf.rs` and generated `support.rs.txt`
  (`accessible`, `accessible_group`) write the same trick twice: the widget is the first usable one drawn inside the wrapper,
  else the first auto id (`Ui::next_auto_id`), and gets `set_label` through `accesskit_node_builder`; a radio group names its own
  response as `RadioGroup`. A Custom widget is named only if its function makes a widget (said in the guide). `Widget::needs_accessible_name`
  drives the warning (property "Accessible name"; a broken link warns on "Labelled by"), so `angland-cli verify` fails on a slider
  with no name. Not done: the designer's own windows. **Not tried with a real screen reader.**
- **Translation (roadmap 8, done):** `Document::translate_with` (a path such as `crate::translate`,
  `fn(&str) -> String`, set in the Code tab) makes generated code call it on every text the user reads
  (labels, buttons, checkbox, hint, link, tab pages, titles, tooltips, combo and radio items); the text
  written in the designer is the key, and the designer and Preview show it as written. Not translated:
  the "Not a web address" note and Custom widgets' own text. `samples/translated.frx` is compiled by
  `angland-codegen-check`.
  **Texts export:** `angland_codegen::texts` lists them (a test keeps it in step with the code);
  File > Export texts… (JSON, or `.pot`) and `angland-cli texts [-o file] [--pot] [--force]` write
  it, never over a file without `--force`. **Preview language:** Load .po… (`parse_po`) shows a
  translated copy of the document (`translated`); the document and the code are untouched.
- **Limits and failures (audit, done):** `Document::from_ron` refuses a file over 64 MB, over 16 fonts, a
  font over 12 MB, or a picture over 4 MB / 8192 px a side (header read by `image_size`), and brings
  `Repeat.rows` to 1..=`Widget::MAX_ROWS` (20). A save snapshots the document (`App::saving`), so one that
  lands after more edits leaves it dirty (`App` groups its state: `edits`, `source`, `drag` in `session.rs`; `doc` stays on it). Failures go through `App::problem` (red in the status bar until
  dismissed or 10 s). The renderer's pictures and bindings are cached per document (`render/derived.rs`),
  picture URIs carry a hash and gone ones are forgotten. The Code view shares `Arc<Generated>` and caches
  its highlighted galley. `App::doc` is a `Tracked<Document>` (`session.rs`): any `&mut` borrow bumps a revision, and the
  per-frame compare with `edits.baseline` (and the Code view's) runs only if it moved. Any `&mut` counts,
  even one that changes nothing (the inspector's), so the saving is only when nothing is selected.
  Assign with `*self.doc = x`. Hostile input is tested: nesting is capped at `MAX_DEPTH` (64, enforced by the designer and on load;
  RON's own limit is set to 512, as higher overflowed a 1 MB stack), `check_font` now refuses a zero `unitsPerEm`
  and a font whose glyphs panic the reader (**native only**: a browser can't catch the panic, so a damaged
  font can still end a browser session), and `everything::hostile()` (every text nasty) is compiled and
  compared in parity. No secrets in the tree or history.
- **User guide:** Help > User guide / F1, `angland-app/src/guide.rs`, patterned on Dunbrec's: sections as
  static text in a window with a contents list, the keys last (`SHORTCUTS`), the README's three pictures.
  Keep it in step with the app (CONTRIBUTING and the PR template say so); tests fail if a widget kind,
  palette group or panel is not named in it. Written from the code and not yet read by the owner.
- **Updates (Help > Check for updates…, native only), ported from Dunbrec:** `angland-app/src/updates.rs`
  (the window), `updates/download.rs` (HTTPS from this repository's releases only, SHA-256 against
  `SHA256SUMS.txt`, which must carry the owner's minisign signature `SHA256SUMS.txt.minisig`, checked with
  `minisign-verify` against `updates/update-key.pub` before anything in it is believed; see **Signed updates**),
  `updates/install.rs` (a copy of the program in the temp folder waits for the app to close,
  runs `msiexec /passive`, starts the app with `--after-update <report>`), `app/updating.rs` (`Leave::Update`
  asks about unsaved work first; the saved file is reopened). Installed vs portable is the installer's
  `HKLM\Software\CodeGator\Angland\InstallFolder`. Nothing is checked at startup. **Not tried against a real
  release:** the download, the install and the restart (tests use stand-ins); try it from an installed 0.2.0
  (Help > Check for updates should offer 0.3.0). `cargo deny` passes (checked for the 0.3.0 release).
- **Signed updates (0.6.0, patterned on Rostod's):** the owner's secret key `~/.minisign/angland.key` (SLH-DSA, the minisign
  2.0.1 default; the passphrase is theirs alone, never ask for it) signs `SHA256SUMS.txt` by hand with `tools/sign-release.ps1`
  (`-Init` once makes the key and writes `update-key.pub`, which is a placeholder until then; `release.yml` refuses a `release` build
  while it is). The release steps in CLAUDE.md stop for that signing. Re-running the workflow on a draft deletes its signature.
  Copies before 0.6.0 have no check, so only updates *from* a signed release are verified. The key is made (`-Init` done) and backed
  up in `F:\Angland Key`. The script has signed 0.6.0 (the first signed release; its signature
  checks against the key in the repo). **Not done:** updating from 0.6.0 to the next release in a real install.
- **Imports (roadmap 3, done):** `angland-model/src/imports.rs`. The file saves `imports` (path and
  the names and ids of the components used); the components are not saved (`Component::from` is set,
  `#[serde(skip)]`) but read again by `resolve_imports` / `Document::load_file[_strict]`, which the
  CLI, `angland-build`, the reloader and the sample build use. Read-only here. App: Edit > Imported
  files… (`components_ui.rs`); not in the browser. `samples/imports.frx` uses `components.frx`.
- **Components (roadmap 3, steps 1 to 5 done):** designer UI in `angland-app/src/components_ui.rs` (`App::editing` swaps the canvas, tree and selection to a component's tree through `top()`/`top_id()`; Edit > Make component, palette "Components", inspector for a use, banner with name/inputs drafts applied by "Apply"; double-click a use edits it). `angland-model/src/component.rs` and
  `Document::components` (see the roadmap for the plan). A `Widget::Use` is a leaf; `Kind::Use` is not in
  `Kind::ALL`. `Document::get/get_mut/parent_of/walk_all` cover the components' trees as well as the
  design's; `walk` is the design only. The runtime draws a use by expanding it once per document change (`render/derived.rs`: `Derived::root`, the use stays as a
  layout round what it stands for; ids inside carry the top bit, so each use has its own values and nothing
  inside it is a place on the canvas). Expansion is `Document::expanded_root`/`expanded` (model), shared by the runtime and codegen: generated code is
  made from the expanded document, so each use is written out in place (owner's choice; no function per component),
  with the use's wrapper layout named `Component: Use name`. A use of a missing component warns and is a "?" note.
  `samples/components.frx` is compiled in parity.
  Limits (checked on load): 256 components, 32 inputs, 20,000 widgets once all is put in, no cycles.
- **Design checks on the canvas (roadmap 9, done):** `angland_codegen::Warning { node, text }` (derefs to `str`); the designer
  (`angland-app/src/findings.rs`) reruns `generate` when the document changes (while a component is edited, on a copy with its
  tree as the root) and shows each warning as a badge on the canvas, a mark in the widget list, text in the inspector and a
  count in the status bar. A warning about a widget inside a use is shown on the use (`Document::use_owners`).
- **Problems pane (roadmap 16, done):** `Pane::Problems` (`problems_ui.rs`, `dock.rs`). `App::problem` also logs (50, newest first,
  repeats counted) and sets `reveal_problems`, which `show` turns into `dock::show_problems` (splits along the bottom if the pane
  is closed). It starts closed. `problem_with(text, node)` adds a target; `go_to(id)` selects a widget, entering its component. A check names its property (`Warning::property`, set with `warn_on`): the inspector marks it
  and scrolls to it after a double-click (`App::focus_property`). Errors about files and fonts have
  no target.
- **Welcome tour and Preferences (roadmap 17, done):** `tour.rs` (cards, `mark`/`Spot`, patterned on Dunbrec's), `app/welcome.rs` (the
  example form, `begin_tour` puts the user's document, history, selection and file state in a `Stash` and `end_tour` puts them back;
  asking to open a file, quit or leave ends it first). `settings.rs`: `Settings { tour_seen }` kept beside the layout in eframe
  storage; with no saved settings, a saved layout means "used before", so the tour is not shown. File > Preferences has only the tour
  so far. Not tried by hand: the tour has been run in tests, not clicked through.
- **Menus (roadmap 4, first part, done):** `Kind::MenuBar` and `Kind::Menu` (title) are layouts in the palette; the items are the
  existing Button (Action, Shortcut), Checkbox and Separator, and a Menu in a Menu is a submenu. The designer draws a Menu open (like a
  collapsing header) and a bar as a plain row, so everything can be pointed at; Preview and generated code use `egui::MenuBar` and
  `ui.menu_button`. Placement rules (`menu_problem` in `document.rs`, applied on insert and move, not on load): a Menu only in a bar or another Menu, a bar not in either and holding menus and plain widgets only; the palette checks `kind_fits_in`, and clicking Menu adds it to the selected or first bar. `samples/menus.frx` is compiled in parity.
  Tables are still open (roadmap 4).
- **Rich text (roadmap 4, second part, done):** `Kind::RichLabel` (Basic) holds `runs: Vec<Run>`; a `Run` is text, `TextLook` marks, `monospace`, optional `color` and `size`. A plain Label is unchanged. Runs are limited (`Run::MAX`, sizes `Run::SIZES`) when a file is read; each run text goes through `for_each_text_mut` (so translation and component parameters work). The runtime and generated code both draw `horizontal_wrapped` with zero item spacing and one `RichText` label per run; the inspector edits runs with `runs_ui` (`Prop::Runs`). `samples/rich-text.frx` is compiled in parity. Not done: links in runs, a bound run, a per-run role.
- **Sample program:** `examples/custom-form` is a small eframe program with a form from
  `ui/form.frx` (generated into `src/ui.rs` by `build.rs` through `angland-build`) and two controls
  of its own in `src/controls.rs`, placed as Custom widgets. Run `cargo run -p custom-form`.
- **Icons:** the palette (icon-only buttons, name in the hover tip) and the widget list use the
  Phosphor font (`egui-phosphor` 0.14, matches egui 0.36; `angland-app/src/icons.rs` maps Kind to
  icon). The runtime replaces egui's fonts as a whole, so the app registers the font with
  `angland_runtime::add_font_hook`; never call `set_fonts` yourself. Only the palette and the tree
  have icons; the rest of the interface is still English words.
- **Custom widget (roadmap 3):** a leaf that names a function (`crate::widgets::chart`); generated
  code calls `function(ui, state)` inside the node's size (`State` is the program's own type when
  there is a root type). The designer only draws a labelled box (160x80 unless sized), so its
  Natural size is a guess. No function / a bad path: a note and a warning. Parity skips
  `samples/custom.frx` (the look is the program's); `everything` uses a function that draws the
  same box. Reusable components and multi-file designs are not done.
- **`angland-cli`** (roadmap 1): `generate <frx> -o <rs> [--check]`, exit 0/1 (stale)/2; `verify <frx> [--code <rs> [--tests <rs>]]... [--allow-warnings]` (roadmap 11, done: for CI, writes and compiles nothing; warnings fail by default). Binary
  is `angland-cli`, not `angland`, which is the designer. It needs no egui (the bundled fonts live
  in `angland-model`). Export in the designer and the CLI both call `angland_codegen::files`.
  `angland-build` (`generate(design, output)` for build.rs) writes a file under `src/`, not into OUT_DIR, because the generated file's `#![allow]` can't be
  `include!`d. The release workflow now puts `angland-cli.exe` in the portable zip (untested until
  a release). Generated files should be checked in or generated in CI; `--check` is for CI.
- **Edit loop (roadmap 6):** `angland_runtime::Reloader` (not wasm) re-reads a .frx when its time
  or size changes (`poll` every frame; a broken save keeps the last design and sets `error`);
  `examples/live` uses it and draws through the runtime, so Custom widgets show as boxes there.
  `generate_test` writes `ui_tests.rs` (CLI `--tests`, build `generate_with_test`): default
  state, 640x480, `run_steps(6)`, `snapshot("<module>")`; needs egui_kittest 0.36 with `snapshot` and
  `wgpu`. `examples/custom-form` has it and a saved `tests/snapshots/ui.png` (made with
  `UPDATE_SNAPSHOTS=1` on the owner's GPU). **Not known:** whether the Windows CI runner (no GPU)
  renders it the same; if not, loosen the threshold or skip the test in CI. The generated modules in
  the example carry `#[rustfmt::skip]`, since build.rs rewrites them unformatted.
- **Tables (roadmap 4, done):** a Grid with `striped` and `header` (header cells use the strong
  text colour); a rich-label run may have a `link`. No resizable `egui_extras` table.
- Widgets (27): layouts Vertical, Horizontal, Grid, Group, Collapsing header, Repeated rows,
  Scroll area, Tabs, Window, Modal, Panel; Label, Button, Text edit, Check box, Hyperlink; Slider,
  Drag value, Colour picker, Combo box, Radio group; Progress bar, Spinner, Separator, Spacer,
  Image, Custom. `samples/controls.frx` uses most of them. Not yet seen in the app by the owner.

## Open work

- The unsaved-changes question covers New, Open and the window's close button (`Leave` in
  `app.rs`; Save waits for the save, then goes on). Not in the browser: closing the tab is unguarded
  (would need a `beforeunload` handler). Not yet seen by the owner.
- `docs/roadmap.md` lists what to build next, in order (1, 2, 4 and 6 are done except as noted above;
  3 and 5 are partly done, 7 and 8 not started).
- More widgets: tables.
- **Installer (not yet run in CI):** `installer/angland.wxs` + `tools/build-installer.ps1` make
  `Angland-<v>-x64.msi` (WiX 5; per-machine, Start-menu shortcut, `.frx` opens in Angland through
  `angland.exe "%1"`, `angland-cli.exe` beside it); the release workflow adds it to the draft and the
  checksums. The upgrade GUID in the `.wxs` must never change. Icon: `cargo xtask icon` draws
  `assets/angland.{png,ico}`. The MSI was built and its tables read here, never installed.

## Decisions to keep

- **Layout:** virtual workspace under `crates/` (as Dunbrec) plus `xtask`. Crates:
  `angland-model` (tree, RON, undo; no egui), `angland-runtime` (draws a document, finds drop
  places), `angland-codegen` (document to Rust), `angland-cli` (generate from a terminal),
  `angland-codegen-check` (tests only),
  `angland-app` (the designer; native and browser).
- **Licence:** GPL-3.0-or-later for everything, by the owner's choice. (Offered and not chosen:
  a permissive licence for the model and runtime crates.)
- **egui/eframe 0.36**, edition 2024, Rust 1.100.1 pinned in CI. Generated code needs exactly that
  egui and says so (`angland_codegen::EGUI_VERSION`, in the file's header, the CLI's help and output
  and the README); a test fails if it and the workspace's `egui` differ, so change both together.
- **File format:** RON, versioned (`FORMAT_VERSION`); a newer file is refused, not half-read.
  The content is RON text, but files use the extension `.frx` (the owner's choice; not `.ron`, and
  old `.ron` files are no longer offered in the dialogs: rename them).
- **Output:** a runtime-loaded file while designing; generated Rust code later, for the final
  result.
- **Browser:** the whole designer runs in the browser. There, "Save" is a download and "Open" an
  upload (`rfd`'s async dialogs); there are no file paths.
- **About window** (Help > About Angland, `angland-app/src/about.rs`) is Dunbrec's, adapted. Its
  Open Source tab is made by `angland-app/build.rs` from `Cargo.lock` and the packages in the
  local Cargo registry; Contributors reads `CONTRIBUTORS.md`; the repo link
  (github.com/CodeGator/Angland) is a guess until there is a remote.
- **Layouts only, no free positioning:** egui lays widgets out in flow; the designer follows that.
- American spelling in the interface is not yet decided.

## Traps

- **Layout rules (`angland-runtime/src/render/wrap.rs`, `container.rs`):** Fixed is the content size, margins and
  padding not counted. Fill takes the room left across a column or a row, and means Natural in a
  grid; height Fill only means something in a parent of known height. Align (centre, right) goes by
  the widget's width on the frame before (egui can't measure first), so a widget moves on its second
  frame, and it only shows when the parent is wider than the widget: the top layout fills the window
  for that reason. Rows, columns and groups also have `content`: *along* (where the children sit as
  a group; needs the layout Fixed or Fill along its length) and *across* (the default Align of each
  child; a child's own Align beats it). In a row, Auto across is egui's own (top, not middle: middle
  must be set); any child with an Align makes the row lay out from the top and move children by the
  remembered row height. Grid, Collapsing and ScrollArea ignore both; older Angland ignores
  `content`. The rule lives twice (`render/`, codegen `support.rs.txt`); parity compares every
  painted position. Two Fill widgets in one row: the first takes all.
- The canvas draws real sizes. A layout is a drop target across its parent's whole width (or height,
  in a row), worked out in `design::drop_area`, not drawn bigger: don't pad layouts to make them
  easier to hit.

- Choices made for the new widgets without asking the owner (change if wrong): a Grid fills its
  cells in reading order from a "Columns" count, and a drop goes beside the nearest cell; a
  collapsing header is forced open on the canvas; a scroll area has only "Max height", so what is
  scrolled out of view can't be dropped on; the Spinner is a static circle on the canvas (the real
  one repaints for ever); a slider, drag value or progress bar shares one number per binding and
  starts at its own "Value"; combo and radio keep the chosen item's number; a Hyperlink opens only
  `http(s)://` addresses.

- egui 0.36 differs from older versions: `App::ui` (not `update`), `Panel::top/left/...` with
  `.show(ui, ..)`, `MenuBar::new().ui(..)`. The reference projects Adua (0.36) and Dunbrec (0.33)
  differ; copy from Adua.
- `gen` is a reserved word in edition 2024.
- A drag's widget is the one under the *press* (`pointer.press_origin()`), not under the pointer
  when egui reports the drag started: it has moved by then.
- The canvas puts one transparent layer over the drawn UI, so that clicks select instead of
  pressing the widgets. Anything that must stay clickable on the canvas has to be drawn after it.
- Undo is by snapshot: an edit joins the history only when the pointer is up and no text box has
  focus (`App::track_changes`).
