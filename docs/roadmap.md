# Roadmap

What Angland could do next to be more useful in a Rust project, in the order to do it. It is a list
of ideas, not a promise: `HANDOFF.md` has what is under way now. Each item says what is missing
today and why it matters. Finished work is taken out; the numbers stay as they were, so that
references to them (in the handoff and in commits) still point at the right item. Items 1, 2, 5, 7, 9
and 17 are done and gone. Items 9 to 17 were added in December 2026; item 3 is the one under way.

## 3. Reusable components and several files

*Missing:* a design is one file, and anything the designer does not know must be a Custom node.

Reusable components, and designs split over several files, follow from the Custom node.

*Under way: components inside the file (owner's choices, December 2026).* A document has a list of
components; each is a small tree with a name and its inputs. The inputs are **values** (text that
is put where a widget's text says `{name}`) and **data slots** (a name the component's widgets bind
to; each use says which of the program's own fields it stands for). A component is placed with a
new `Use` node, like Repeated rows' children it is drawn by the designer by copying the component's
tree with the slots and values filled in. In generated code each component is one function that
takes the values and a `&mut` for each slot. Several files (importing a component from another
`.frx`) come later. The steps, each leaving the tests green:

1. Model (**done**): `Component`, `Param`, `Widget::Use`, saved in the file, checks on load. Copy and
   paste of a use between documents is not done (step 4).
2. Runtime (**done**): drawing a `Use` by expanding the component with its inputs filled in.
3. Codegen (**done**, by the owner's choice written out in place, not one function per component:
   a slot can be a whole struct of the program's own, whose type Angland can't name): each use
   is generated as the widgets it stands for, with the inputs filled in; compiled and compared
   with the designer in `angland-codegen-check` (`samples/components.frx`). One function per
   component could follow for slots that hold a single value.
4. Designer (**done**): Edit > Make component, the palette lists components, the inspector edits a
   use's inputs, and "Edit component" (or a double-click) opens the component's own tree on the canvas.
5. Guide, sample (`samples/components.frx`), and the handoff (**done**).

*Option, not yet planned: named custom controls.* A control is declared once (name, icon, the Rust
function, and a few typed properties, perhaps in a registry file in the project). It
then appears in the palette like a built-in widget, the inspector edits its properties, and
generated code passes them to the function. The designer still draws a labelled placeholder, since
it cannot run the program's code; drawing the real control would need a plug-in or a project-specific
designer, which is far larger.

## 4. Tables and rich text

*Menus are done* (the Menu bar and Menu kinds; items are the existing Button, Checkbox and
Separator). *Missing:* tables (repeated rows from a `Vec` exist now, so a table is rows laid out in a
grid with a header; a striped grid with a header row is the first step, `egui_extras`'s resizable
table later) and rich text beyond labels (a label of runs, each with its own bold, italic, colour
and size).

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

## 11. Verifying a design in the user's own CI

*Missing:* `angland-codegen-check` compiles every sample and compares the generated code with the
designer, but only for this repository's samples. A command (`angland-cli verify`) that does the
same for a user's own designs would let them put it in their CI.

## 12. Accessibility

*Missing:* widgets have no accessible name or role of their own. egui supports AccessKit; a label
and role per widget, written into the generated code, would make the programs it makes usable with a
screen reader.

## 13. Closing the browser tab with unsaved work

*Missing:* closing a tab is unguarded (the desktop program asks first). It needs a `beforeunload`
handler. Noted in the handoff too.

## 14. A history panel

*Missing:* undo is by snapshot, one step at a time. A list of the steps, to jump to any of them, is
a small addition to the same history.

## 15. Translation files

*Missing:* generated code calls the user's translate function on every text, but there is no way to
get the list of texts out. Exporting the keys (a `.po` or JSON file) would complete the loop.

## 16. Problems pane: later steps

Done: the pane (errors and checks, double-click to go to the widget). Not done: going to the
*property* a check is about, which needs each warning to name a property and the inspector to scroll
to it and mark it. Only a few errors know their widget (a failed add or move); the others, such as a
refused paste, still have no target.

## 8. Reaching other projects

- Other versions of egui: the generated code builds only with the one in `EGUI_VERSION`, which it
  says plainly; supporting more would mean testing every widget against each release.
