# Roadmap

What Angland could do next to be more useful in a Rust project, in the order to do it. It is a list
of ideas, not a promise: `HANDOFF.md` has what is under way now. Each item says what is missing
today and why it matters.

## 1. Generate without the designer (done: `angland-cli` and `angland-build`)

*Missing:* the only way to get Rust is the designer's Export button.

A Rust project wants to run `angland generate ui.frx -o src/ui.rs` from a terminal or a build
script. That needs a command-line tool, a `--check` mode that fails when the generated file is out
of date (for CI), and a way to generate during `cargo build` so the `.frx` file is the source and
no generated code is checked in.

## 2. Bind to your own types (done, enums included)

*Missing:* generated code makes its own `State` struct.

Most programs already have a struct for what the screen edits. A binding like `settings.volume`,
with a type the designer knows (`bool`, `String`, a number type, an enum), would let the generated
`show` work on that struct and leave `State` out.

## 3. A slot for your own widgets (the Custom node is done; components and several files are not)

*Missing:* anything the designer does not know cannot be on the screen.

A "Custom" node that calls a function the programmer writes covers a plot, a canvas or anything
else. Reusable components and designs split over several files follow from it.

*Option, not yet planned: named custom controls.* A control is declared once (name, icon, the Rust
function, and a few typed properties, perhaps in a `.frx` registry file in the project). It then
appears in the palette like a built-in widget, the inspector edits its properties, and generated
code passes them to the function. The designer still draws a labelled placeholder, since it cannot
run the program's code; drawing the real control would need a plug-in or a project-specific
designer, which is far larger.

## 4. More egui widgets (done but tables)

Done: tooltips, bold/italic/underline/strikethrough labels, colour picker, tabs, windows, modal
dialogs, panels (only in the top layout, drawn first) and images (PNG/JPEG kept in the file).
*Missing:* tables (need rows from a `Vec`, item 5), and rich text beyond labels.

## 5. Behaviour that depends on state (visible and enabled conditions are done)

*Missing:* a screen is static.

Visible and enabled conditions ("enable Save when the name is not empty"), rows repeated from a
`Vec`, tab order and keyboard shortcuts. Without these, generated code must be edited by hand,
which Angland's "never edit the generated file" rule rules out.

## 6. A faster edit loop (done)

`angland_runtime::Reloader` follows a `.frx` file in a running program (`examples/live`), and
`angland-cli generate --tests` / `angland_build::generate_with_test` write an `egui_kittest`
snapshot test for the screen. Not done: reloading generated code (it is compiled, so that needs a
rebuild), and a test per screen of a multi-file design (item 3).

## 7. Designer comfort

*Missing:* multi-select, copy and paste between documents, a preview at several window sizes, a
light and dark preview switch.

## 8. Reaching other projects

- The generated code needs egui 0.36 exactly. Offer other versions, or say plainly which one is
  needed, before a release.
- Labels as translation keys, for programs that translate their text.
