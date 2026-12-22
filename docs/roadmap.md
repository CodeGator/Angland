# Roadmap

What Angland could do next to be more useful in a Rust project, in the order to do it. It is a list
of ideas, not a promise: `HANDOFF.md` has what is under way now. Each item says what is missing
today and why it matters. Finished work is taken out; the numbers stay as they were, so that
references to them (in the handoff and in commits) still point at the right item. Items 1, 2, 4, 5, 7, 9,
11, 15, 16 and 17 are done and gone. Items 9 to 17 were added in December 2026; items 3 and 12 have
only their later steps left.

## 3. Reusable components and several files

*Done:* components inside a file (`Component`, `Widget::Use`, Edit > Make component, written out in
place in generated code), and importing components from other `.frx` files by path (`Import`,
`Document::resolve_imports`, Edit > Imported files…; read-only here, read again on every open, by
the designer, `angland-cli`, `angland-build` and the live reloader). *Missing:* imports are one level
deep (an imported file's own imports are not followed, so its components that use them draw notes),
the browser can't read imports, the live reloader only notices a change to the design's own file, and
generated code writes a use out in place rather than as one function per component.

*Option, not yet planned: named custom controls.* A control is declared once (name, icon, the Rust
function, and a few typed properties, perhaps in a registry file in the project). It
then appears in the palette like a built-in widget, the inspector edits its properties, and
generated code passes them to the function. The designer still draws a labelled placeholder, since
it cannot run the program's code; drawing the real control would need a plug-in or a project-specific
designer, which is far larger.

## 6. Live loading in generated code

*Missing:* the live reload goes through the runtime (`examples/live`), so a program that uses
generated code can't have it.

*Option, not yet planned.* A debug-build mode of the generated `ui::show` could read the `.frx`
file itself and draw it through the runtime, keeping one call in the program. Custom widgets and
bindings to the program's own types would still be lost in that mode (Custom widgets show as
boxes). Also missing: a screen test per file of a multi-file design (item 3).

## 10. Live reload that is easy to adopt

*Missing:* `Reloader` and `examples/live` exist, but using them takes reading the example. A short,
documented workflow (a dependency line and a few lines of code, the designer and the program side by
side) would make the edit loop the first thing a new user finds. Related to item 6.

## 12. Accessibility

*Done:* an accessible name on every widget, typed or taken from a Label (Labelled by), translated,
written into generated code and drawn by the runtime, and a design warning for a widget that shows no
text of its own and has none. egui already gives each widget its role. A Custom widget's own function
is in charge of what it says (named in the guide). *Missing:* the designer's own windows (the canvas,
drag and drop and the palette are probably unreadable, but only a try with a screen reader will say
what), and a try with a real screen reader at all (tests read egui's accessibility tree only).

## 13. Closing the browser tab with unsaved work

*Missing:* closing a tab is unguarded (the desktop program asks first). It needs a `beforeunload`
handler. Noted in the handoff too.

## 14. A history panel

*Missing:* undo is by snapshot, one step at a time. A list of the steps, to jump to any of them, is
a small addition to the same history.

## 8. Reaching other projects

- Other versions of egui: the generated code builds only with the one in `EGUI_VERSION`, which it
  says plainly; supporting more would mean testing every widget against each release.
