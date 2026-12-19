# Roadmap

What Angland could do next to be more useful in a Rust project, in the order to do it. It is a list
of ideas, not a promise: `HANDOFF.md` has what is under way now. Each item says what is missing
today and why it matters. Finished work is taken out; the numbers stay as they were, so that
references to them (in the handoff and in commits) still point at the right item. Items 1 and 2
are done and gone.

## 3. Reusable components and several files

*Missing:* a design is one file, and anything the designer does not know must be a Custom node.

Reusable components, and designs split over several files, follow from the Custom node.

*Option, not yet planned: named custom controls.* A control is declared once (name, icon, the Rust
function, and a few typed properties, perhaps in a registry file in the project). It
then appears in the palette like a built-in widget, the inspector edits its properties, and
generated code passes them to the function. The designer still draws a labelled placeholder, since
it cannot run the program's code; drawing the real control would need a plug-in or a project-specific
designer, which is far larger.

## 4. Tables and rich text

*Missing:* tables (repeated rows from a `Vec` exist now, so a table is rows laid out in a grid with
a header), and rich text beyond labels.

## 5. Behaviour that depends on state

*Missing:* tab order and keyboard shortcuts.

Without these, generated code must be edited by hand, which Angland's "never edit the generated
file" rule rules out. (Visible and enabled conditions and repeated rows are done.)

## 6. Live loading in generated code

*Missing:* the live reload goes through the runtime (`examples/live`), so a program that uses
generated code can't have it.

*Option, not yet planned.* A debug-build mode of the generated `ui::show` could read the `.frx`
file itself and draw it through the runtime, keeping one call in the program. Custom widgets and
bindings to the program's own types would still be lost in that mode (Custom widgets show as
boxes). Also missing: a screen test per file of a multi-file design (item 3).

## 7. Designer comfort

*Missing:* multi-select, copy and paste between documents, a preview at several window sizes, a
light and dark preview switch.

## 8. Reaching other projects

- The generated code needs egui 0.36 exactly. Offer other versions, or say plainly which one is
  needed, before a release.
- Labels as translation keys, for programs that translate their text.
