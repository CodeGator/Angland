# Roadmap

What Angland could do next to be more useful in a Rust project, in the order to do it. It is a list
of ideas, not a promise: `HANDOFF.md` has what is under way now. Each item says what is missing
today and why it matters. Finished work is taken out; the numbers stay as they were, so that
references to them (in the handoff and in commits) still point at the right item. Items 1, 2, 5, 7 and
9 are done and gone. Items 9 to 17 were added in December 2026; item 3 is the one under way.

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

## 4. Tables, menus and rich text

*Missing:* tables (repeated rows from a `Vec` exist now, so a table is rows laid out in a grid with
a header), menus (a menu bar with items that raise actions, as most desktop egui programs have),
and rich text beyond labels.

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

## 16. A Problems pane

*Missing:* an error is shown in the status bar until the next one replaces it (`App::problem` keeps
only the last, and clears it after a few seconds), so when two things go wrong the first is lost.
The design checks (item 9) have a mark, a count and a tooltip, but no list to work through.

*Planned (owner's choices, December 2026):* a **Problems** pane, one of the dock panes (so it can be
moved, split, closed and is remembered, and is in the View menu), at the bottom by default. Two tabs:
**Errors** (the history of what failed, newest first, about 50; Clear and Copy) and **Checks** (the
current list for the design). It is closed when the program first starts, and opens by itself (and
comes forward) when an error happens. Double-clicking a row selects the widget it is about, so the
canvas, the widget list and the inspector follow; for a check inside a component it selects the use,
with Edit component to go in. `App::problem` gains an optional widget id, filled in where there is
one (a failed move, add or paste). The status bar keeps the newest error, and its count brings the
pane forward, replacing the separate count of checks. A saved layout without the pane must still load.
Not included: taking you to the *property* a check is about; that needs each warning to name a
property and the inspector to scroll to it and mark it, a later step.

## 17. A welcome tour

*Missing:* nothing explains the screen to someone who starts Angland for the first time; the user
guide has to be found and read. Dunbrec has a welcome tour (`tour.rs` and `app/welcome.rs` there)
that works well, and Angland should have the same.

*Planned, patterned on Dunbrec's:* the window is dimmed, and a card beside one highlighted part at
a time says what it is for, with Back, Next and Finish. The parts are marked by the panels as they
draw (Dunbrec's `tour::mark(ctx, Spot, rect)`), so the highlight follows the layout the user has.
Likely cards: the palette, the canvas, the widget list, the inspector, components, the Preview and
Code tabs, the Problems pane (item 16) and the user guide. It runs on a small example design that
is put in place of the document for the tour and taken away at the end (the user's own work is put
back, after the usual ask about unsaved changes). It starts by itself once, for someone new (a
`tour_seen` flag in the saved settings; a layout saved before the tour is not new), and again from
Help > Welcome tour. Works in the browser too, where it should show on the first visit. Sensible
to do after items 16 and 3 settle, so the cards describe what the program will keep.

## 8. Reaching other projects

- Other versions of egui: the generated code builds only with the one in `EGUI_VERSION`, which it
  says plainly; supporting more would mean testing every widget against each release.
