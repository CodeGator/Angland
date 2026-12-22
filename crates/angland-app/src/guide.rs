//! Help > User guide: a window with the contents at the left and the guide beside it. It is built
//! into the program, ends with the list of keys, and is to be kept in step with the program.

use std::collections::HashMap;

use egui::text::{LayoutJob, TextFormat};
use egui::{Align, FontId, Layout, RichText, ScrollArea, TextureHandle, Ui, Vec2, Visuals, vec2};

/// The size of the guide's text (points).
const SIZE: f32 = 14.5;
/// What a paragraph starts with if it is an item of a list...
const ITEM: &str = "• ";
/// ...or a subheading within a section.
const SUBHEADING: &str = "## ";
/// The window's title, which also identifies it.
const TITLE: &str = "Angland user guide";
/// The width of the list of contents (points).
const CONTENTS: f32 = 220.0;
/// The title of the last section, the keys.
const KEYS: &str = "Keyboard and mouse";

/// The keys, and what they do. The last section of the guide lists them.
pub(crate) const SHORTCUTS: &[(&str, &str)] = &[
    ("F1", "Open this guide"),
    ("Ctrl+N", "New design"),
    ("Ctrl+O", "Open a design"),
    ("Ctrl+S", "Save (in a browser: download)"),
    ("Ctrl+Shift+S", "Save as"),
    ("Ctrl+Z", "Undo"),
    ("Ctrl+Shift+Z or Ctrl+Y", "Redo"),
    ("Ctrl+C", "Copy the selected widgets"),
    ("Ctrl+X", "Cut the selected widgets"),
    ("Ctrl+V", "Paste"),
    ("Ctrl+D", "Duplicate the selected widgets"),
    ("Delete", "Delete the selected widgets"),
    (
        "Click",
        "Select a widget on the canvas or in the Widgets list",
    ),
    (
        "Ctrl+click or Shift+click",
        "Add a widget to the selection, or take it out (Shift+click in the Widgets list selects a range)",
    ),
    ("Drag", "Move a widget, or drop one from the palette"),
];

/// A picture under a section, from the README's own.
struct Picture {
    name: &'static str,
    png: &'static [u8],
}

macro_rules! picture {
    ($name:literal) => {
        Picture {
            name: $name,
            png: include_bytes!(concat!("../../../docs/images/", $name, ".png")),
        }
    };
}

struct Section {
    title: &'static str,
    /// Paragraphs; one may start with [`ITEM`] or [`SUBHEADING`].
    text: &'static [&'static str],
    pictures: &'static [Picture],
}

const GUIDE: &[Section] = &[
    Section {
        title: "Getting started",
        text: &[
            "Angland is a visual designer for egui user interfaces. You drag widgets onto a \
             canvas, set how they look and what they are called, try the result, and then either \
             load the design in your program or turn it into Rust code. Press F1 at any time to \
             open this guide.",
            "A design is a file ending in .frx. Angland's source has a samples folder, and \
             samples/sign-in.frx is a small design to open with File > Open…. Or press Ctrl+N \
             for an empty design, and click widgets in the palette to add them.",
            "In a browser Angland works the same way, except that there are no file paths: Open \
             asks for a file, and Save downloads one.",
        ],
        pictures: &[],
    },
    Section {
        title: "The window",
        text: &[
            "The window is made of panels, which you can drag by their tab to new places, split \
             side by side, or close:",
            "• Palette: The kinds of widget you can add.",
            "• Widgets: The design as a tree. Every widget is in it, and so are the layouts they \
             sit in.",
            "• Design: The canvas, where you select, drop and arrange widgets.",
            "• Preview: The design as it will run.",
            "• Code: The design as Rust code.",
            "• Properties: Everything about the selected widget.",
            "• Theme: The look of the whole design.",
            "At first the palette is over the Widgets list on the left, Design, Preview and Code \
             are tabs in the middle, and Properties and Theme are tabs on the right. View lists \
             every panel with a tick for each that is open; click one to close or open it. View > \
             Reset layout puts the panels back as they began. Angland remembers where you put \
             them.",
            "The line at the bottom says what has just happened. If something goes wrong, the \
             message stays there in red until you click × beside it, or about ten seconds have \
             passed. The name of the file and a * for changes not yet saved are in the window's \
             title and at the right of that line.",
        ],
        pictures: &[picture!("designer")],
    },
    Section {
        title: "Adding and moving widgets",
        text: &[
            "The Palette groups the kinds of widget as Layouts, Basic, Input and Display. Each is \
             a picture; point at it to see its name. Select a widget on the canvas or in the \
             list and the button of its kind lights up, scrolling into view if it was hidden.",
            "• Click: Adds the widget inside the selected layout, or after the selected widget. \
             With nothing selected, it goes at the end of the top layout.",
            "• Drag: Drop the widget on the canvas or in the Widgets list. The layout that would \
             receive it is outlined, in both views at once, and a line shows where in it the \
             widget would go.",
            "• Move: Drag a widget that is already there, on the canvas or in the Widgets list, \
             to move it. A widget can't be dropped inside itself. The Move up and Move down \
             buttons at the bottom of Properties change a widget's place among the others in \
             its layout.",
            "The widget at the top of the Widgets list, called Root, is the design's own layout. \
             It can't be moved, copied or deleted.",
            "Layouts decide where what is dropped into them goes: along a row, down a column, or \
             into the next cell of a grid. If a drop keeps landing in the wrong layout, look for \
             the outline before you let go.",
        ],
        pictures: &[],
    },
    Section {
        title: "Selecting widgets",
        text: &[
            "Click a widget on the canvas or in the Widgets list to select it. Its properties \
             appear in the Properties panel. On the canvas the smallest widget under the pointer \
             is chosen, so to select a layout, click an empty part of it or its name in the \
             list.",
            "To select several, Ctrl+click (or Shift+click) more widgets on the canvas. In the \
             Widgets list Ctrl+click adds or removes one and Shift+click selects a range. A \
             widget and something inside it are never both selected, and the top layout is only \
             ever selected alone.",
            "Delete, Duplicate, Copy, Cut and dragging all act on every selected widget. With \
             several selected, Properties shows only what they share (size, margins, text and \
             fill) and sets what you change on each.",
        ],
        pictures: &[],
    },
    Section {
        title: "Widgets",
        text: &[
            "• Label: A line of text. Its Style can be strong, italic, underlined or struck \
             through.",
            "• Rich label: Text in runs, one after another, that wrap like a line of text. Each \
             run has its own text, marks (B bold, I italic, U underline, S strikethrough, M \
             monospace), and, if you tick them, its own colour and size. Use the arrows to \
             reorder runs, and Add a run for more. A run with a web address in Link opens \
             it when clicked. Every run's text is translated like a label's. \
             samples/rich-text.frx shows one.",
            "• Button: Raises an Action when clicked, and can have a Shortcut such as Ctrl+S.",
            "• Text edit: A box for typing, one line or, with Multiline, several. It has a Hint \
             shown while it is empty.",
            "• Check box: A caption with a box to tick.",
            "• Hyperlink: Text that opens an Address. Only http:// and https:// addresses are \
             opened.",
            "• Slider and Drag value: A number between a Minimum and a Maximum, with the Value it \
             starts at. A slider can be Vertical. Type sets which kind of number the generated \
             code keeps it in.",
            "• Colour picker: A button that opens a colour chooser.",
            "• Combo box and Radio group: A choice from Items, one per line, with the one \
             Selected to begin with. A radio group can be Horizontal.",
            "• Progress bar: A bar for a Value from 0 to 1, with the percentage shown if you \
             wish.",
            "• Spinner: A busy indicator.",
            "• Separator: A line between widgets, which can be Vertical.",
            "• Spacer: An empty gap of a given Size.",
            "• Image: A picture kept in the design. See Pictures.",
            "• Custom: A place where your own code draws. See Your own widgets.",
            "Every widget except a layout also has a Tooltip, shown when the pointer rests on it \
             in Preview and in your program, and an Accessible name, which a screen reader says for it. \
             Give one to a widget that shows no text of its own (a picture, a slider, a drop-down, \
             a progress bar, a text box with no hint): the Problems pane and the widget's mark \
             say when one is missing. Instead of typing one you can choose a Label in Labelled \
             by: the widget is then named with that label's words, which stay right when you \
             change or translate them. A name you type is used before the label. Both are \
             translated like any other text.",
        ],
        pictures: &[],
    },
    Section {
        title: "Layouts",
        text: &[
            "Layouts hold other widgets. Everything starts inside the top layout, Root, which is \
             a vertical layout.",
            "• Vertical layout and Horizontal layout: Place what is inside in a column, or in a \
             row. Spacing is the gap between items; leave it off to use the theme's.",
            "• Grid: Places what is inside in rows and columns, as many Columns as you set, in \
             reading order. Tick Striped rows to shade every other row, and Header row to \
             draw the first row in the strong colour: that makes it a table.",
            "• Group: A column drawn inside a border.",
            "• Collapsing header: A column with a Title that opens and closes. Open sets \
             whether it starts open. In Design it is always open, so you can reach what is \
             inside.",
            "• Scroll area: Scrolls what is inside when it is too tall. Give it a Fixed height.",
            "• Tabs: Every widget inside is a page, and the tabs are named for them. First page \
             says which one shows to begin with. A Binding keeps the chosen page in your \
             program.",
            "• Repeated rows: Draws what is inside once for each item of a list in your \
             program. See Repeated rows.",
            "• Window and Modal dialog: Shown over the rest of the design while the value under \
             their Binding is true, or Open to begin with. A modal dims what is behind it. In \
             Design they are drawn as boxes in their place, so you can edit them.",
            "• Panel: Fixed to the Side of the whole design (top, bottom, left or right), with a \
             Size, and optionally Can be dragged bigger. The rest of the design fills what is \
             left. A panel can only go directly in the top layout.",
            "• Menu bar: A row of menus. Put it in a top Panel to make the bar across the \
             top of a window. See Menus.",
            "• Menu: A title that opens a list of what is inside it: buttons, tick boxes, \
             separators and other menus. See Menus.",
            "A layout can hold other layouts, down to 64 levels deep.",
        ],
        pictures: &[],
    },
    Section {
        title: "Properties",
        text: &[
            "The Properties panel starts with the widget's Kind and its Name. The name is what \
             the Widgets list shows, and what the generated code is written around. After the \
             settings of the kind itself come these groups.",
            "• Behaviour: Shown and Enabled. A widget that is not shown takes no room; one that \
             is not enabled is greyed. Each can be Always, Never, or When… a value of another \
             widget is something (see Values and actions). Design shows hidden and disabled \
             widgets dimmed, so you can still reach them.",
            "• Layout: Width and Height, then Margin and, for layouts, Padding. See Size and \
             placement.",
            "• Content: For a row, a column or a group, where what is inside sits.",
            "• Style: Text color, Text size and Corners, which pass down to everything inside; \
             and Fill and Border, which belong to the widget itself. Whatever is left unset \
             comes from the theme. Buttons, text edits, sliders, combo boxes and progress bars \
             take the fill as their body colour. Labels and the like have no body, and the \
             panel says so.",
        ],
        pictures: &[],
    },
    Section {
        title: "Size and placement",
        text: &[
            "• Natural: As big as what is inside it.",
            "• Fixed: A number of points, not counting margins and padding.",
            "• Fill: Takes the room that is left across a column or along a row. In a grid it \
             means Natural. A height of Fill only means something inside a layout whose height \
             is known. If two widgets in one row both Fill, the first takes all.",
            "• Align: Where a widget sits across its row or column when the row is taller, or the \
             column wider, than it needs. For a column it also needs the widget to have a \
             Fixed or Fill width.",
            "• Content, Along and Across: Where the items of a row, column or group sit as a \
             group, and where each sits across it. Along needs the layout to be bigger than its \
             items: give it a Fixed or Fill size.",
            "• Margin and Padding: The space outside and inside, on each side separately.",
            "Design draws the real sizes, so what you see is what will run. A layout is shown \
             with an outline and a little room, so that it is something to aim at.",
        ],
        pictures: &[],
    },
    Section {
        title: "Values and actions",
        text: &[
            "A widget that holds a value has a Binding: a name that your program uses for the \
             value. Two widgets with the same binding share one value. A widget with no binding \
             keeps its own, and cannot be reached from your program. Names such as user_name or \
             account.name are fine; Angland warns in the Code panel about names it cannot use.",
            "A button has an Action, a name your program is told when the button is clicked. In \
             Preview the status line says Action raised, with the name, so you can try it.",
            "A button's Shortcut, such as Ctrl+S or F5, does the same as a click, as long as the \
             button is shown and enabled. Ctrl means the command key on a Mac. A letter or digit \
             needs Ctrl or Alt. A shortcut that can't be used is said so as you type. Shortcuts \
             do not work on the canvas, and in Preview one can clash with Angland's own, such as \
             Ctrl+S.",
            "The When… choice under Shown and Enabled compares the value under a binding with \
             something you type: whether a check box is ticked, whether a text box is empty, a \
             number is above something, which item is chosen. It lists only values that some \
             widget in the design keeps. A condition that makes no sense counts as true, so a \
             mistake never hides anything, and the Code panel warns about it.",
            "Window, Modal dialog and Tabs also have a Binding: the value that says whether they \
             are open, or which page is showing.",
        ],
        pictures: &[],
    },
    Section {
        title: "Menus",
        text: &[
            "A menu bar is a Menu bar widget with a Menu for each title: File, Edit, Help. \
             Add a Panel on the top edge, drop a Menu bar in it, and drop Menus on the bar.",
            "What is in a menu is made of the widgets you already have. A Button is a menu \
             item: its Action is what your program hears when it is chosen, and its \
             Shortcut (such as Ctrl+S) works anywhere in the window. A Checkbox is a ticked \
             item, kept in its Binding. A Separator is a line between groups of items. A \
             Menu inside a Menu is a submenu.",
            "A Menu can only go in a Menu bar or in another Menu, and a Menu bar can't go \
             inside either; the list of widgets and the canvas won't take a drop that \
             breaks this. A Menu bar holds menus and plain widgets such as a label or a \
             button, not other layouts. Clicking Menu in the palette adds it to the menu \
             bar or menu you have selected, or to the first menu bar if nothing is \
             selected.",
            "The canvas draws every menu open, so that you can reach what is inside. \
             Preview and your program draw them closed, and open them when they are \
             clicked.",
            "Choosing a menu item closes the menu. A menu item that raises no action does \
             nothing, so give each Button an Action.",
        ],
        pictures: &[],
    },
    Section {
        title: "Repeated rows",
        text: &[
            "Repeated rows draws what is inside it once for each item of a list in your program, \
             such as a to-do list. List is the name of that list in your own type, such as todos \
             or account.todos. It needs the type set under Bindings are fields of in the Code \
             panel, because the list has to be a field of something.",
            "What is inside the rows binds to fields of one item: write done, not todos.done. A \
             condition inside the rows tests the row's own field first, and then a value outside. \
             A button's action in a row carries the number of the row it was clicked in.",
            "Angland has no list, so Sample rows says how many rows to draw while you design, up \
             to 20. Only the first row can be selected; the others are dimmed copies, to show how \
             it repeats. Rows can't hold other rows, windows, modal dialogs or panels.",
        ],
        pictures: &[],
    },
    Section {
        title: "Components",
        text: &[
            "A component is a piece of design that you make once and use in many places: a \
             labelled field, a page header, a row with a name and a button. Change the \
             component and every place that uses it changes too.",
            "## Making one",
            "• Build the widgets first, in one layout: a label and a text edit, say. An \
             empty layout can't be made into a component.",
            "• Select them (Ctrl+click or Shift+click to select several). They must all be \
             in the same layout.",
            "• Choose Edit > Make component, type a name, and press Make.",
            "• The widgets are replaced by one use of the component, named after it, and \
             drawn just as before. Anything they kept in your program (a text edit's \
             Binding, say) stays working: it becomes a data slot, filled in for this use.",
            "## Using it again",
            "The components of the design are at the top of the palette, under Components. \
             Click one to add a use of it beside the selected widget, or drag it onto the \
             canvas or the Widgets list. Right-click one for Edit component. A component \
             can be used inside another, but not inside itself.",
            "## Changing it",
            "Double-click a use on the canvas, or select it and choose Edit component (in \
             the Inspector, or in the Edit menu). The canvas then shows the component's own \
             widgets, and a banner above it says so. Change them like any others; every use \
             changes with them. Done, or Edit > Back to the design, returns to the design. \
             A use that shows empty has a component with nothing in it.",
            "## Inputs",
            "By default a use differs from another only in the fields it is bound to. To \
             differ in more, add inputs in the banner's Inputs list while editing the \
             component:",
            "• Text: Put its name in braces, such as {title}, in any widget's text, hint, \
             tooltip or options inside the component. Each use gives its own text, so one \
             label can read Name in one use and Phone in another. Default is what a new use \
             starts with.",
            "• Data slot: A name the widgets inside bind to. Each use says which field of \
             your program's data it stands for, such as account or account.address, so the \
             same component can edit different data.",
            "Names must be single Rust names: letters, digits and underscores, with no \
             spaces or dots. Choose Apply to put the name and inputs in the component. \
             Select a use to fill in its inputs in the Inspector.",
            "## Components from other files",
            "Components can live in a design file of their own and be used by many designs. \
             Save your design first, then choose Edit > Imported files… > Add a file… and \
             pick the .frx. Its components join the palette, marked with the file's name. \
             They can be used but not changed here: open their own file to change one. The \
             design keeps only the file's name, and reads the file again whenever it is \
             opened, so a change reaches every design that uses it. Keep the files in the \
             same relative places; angland-cli and angland-build read them too. \
             samples/imports.frx uses components.frx. The browser can't read other files, \
             so there the components are drawn as notes.",
            "## Good to know",
            "• A component can't hold windows, modal dialogs, panels or repeated rows, and \
             a use can't be copied into another document. Copy the \
             component's widgets instead.",
            "• Delete is allowed only for a component nothing uses: remove its uses first.",
            "• Generated code writes each use out in place, with its inputs filled in. \
             Components exist in the designer and the file, not as separate functions in \
             your program.",
        ],
        pictures: &[],
    },
    Section {
        title: "Checks",
        text: &[
            "The designer checks your design as you work, with the same checks that code \
             generation makes, so what it says here is what the generated code would say.",
            "• A warning triangle at the top right of a widget on the canvas means there is \
             something to say about it. Hover the triangle to read it.",
            "• The same mark is at the end of the widget's row in the Widgets list.",
            "• Select the widget and the Inspector starts with the words, in colour. Select \
             nothing and it shows what is wrong with the design as a whole, such as a root \
             type that is not a path to a type.",
            "• The status bar counts them all; hover the count to read them, or click it to \
             open the Problems pane. Fix a problem and its mark goes at once.",
            "• Something wrong inside a component is shown on each use of it, starting In \
             this component. Edit the component (see Components) and the mark is on the \
             widget itself.",
            "A check is advice: the design still draws and still generates code. It says \
             what the code will leave out or change, such as a binding that is not a path \
             of fields, a shortcut that is also another button's, or a condition that tests \
             nothing.",
            "## The Problems pane",
            "The Problems pane lists everything in one place. It starts closed, and opens \
             along the bottom, in front, when something goes wrong; View > Problems opens \
             or closes it, and like any panel it can be moved, split or tabbed.",
            "• Errors: what failed, newest first, such as a paste that was refused or a \
             file that could not be read. The status bar shows only the latest and clears \
             it after a while; the pane keeps the last 50. Clear empties the list, and Copy \
             puts it on the clipboard.",
            "• Checks: the list for the design as it is now, in the order of the widgets.",
            "Double-click a row that is about a widget to select it on the canvas and in \
             the lists. If the widget is inside a component, the component is opened for \
             you; right-click a check about a use for Edit component. When a check is about one \
             property, such as the binding or the shortcut, the inspector marks it and \
             scrolls to it.",
        ],
        pictures: &[],
    },
    Section {
        title: "Tour and preferences",
        text: &[
            "The welcome tour dims the window and walks through it one part at a time: the \
             palette, the canvas, the widget list, the properties, the menus, Preview and \
             Code, and the Problems pane. It uses a small example form, and your own \
             design, selection and undo history are put back exactly as they were when it \
             ends.",
            "It starts by itself the first time Angland is used. Take it again from Help > \
             Welcome tour. Next, Back and Skip tour are on each card; the arrow keys and \
             Enter move on and Esc leaves.",
            "## Preferences",
            "File > Preferences opens the window of choices. They are remembered with the \
             panel layout.",
            "• Show the tour when Angland starts: tick it to have the tour at the next \
             start, or untick it to stop it. Start the tour now opens it at once.",
        ],
        pictures: &[],
    },
    Section {
        title: "Theme and fonts",
        text: &[
            "The Theme panel sets the look of the whole design. It applies to the design only, \
             never to Angland's own windows.",
            "• Colors: The Base (dark or light) and the Accent, which is used for selection, \
             focus, links, sliders and progress. Background, Surface, Inputs and Text can each \
             be left to the base, or switched on and set.",
            "• Text: The Text font and Code font, and the sizes of Body, Heading, Button, Small \
             and Code text.",
            "• Spacing and shape: The Gap between widgets, the Button padding and the Corners.",
            "• Fonts: Inter and JetBrains Mono come with Angland. Import font… keeps a .ttf or \
             .otf file inside the design, up to 12 MB, and up to 16 fonts. A font that can't be \
             used is listed with the reason, and Remove takes it out. Check that the font's \
             licence lets you keep a copy inside a file you share.",
            "Reset theme puts everything back as it was when the design was new. A widget's own \
             Style, under Properties, goes over the theme for that widget and what is inside it.",
        ],
        pictures: &[],
    },
    Section {
        title: "Pictures",
        text: &[
            "An Image widget shows a picture kept inside the design file, so the file can be \
             shared on its own. Select the widget and choose Keep a picture in the document…. \
             PNG and JPEG pictures are accepted, up to 4 MB and 8192 pixels each way. The picture \
             is given a name, which the Image property shows; to use a picture already kept, type \
             its name there.",
            "Without a picture, the widget shows a note instead. Pictures are written to an \
             images folder when you export Rust.",
        ],
        pictures: &[],
    },
    Section {
        title: "Preview",
        text: &[
            "The Preview tab draws the design as it will run: buttons can be clicked and boxes \
             take text. What you type there is only for trying; it never changes the design. \
             While Preview is in front, the palette, the properties and the theme are greyed out, because \
             there is nothing in it to select or add to.",
            "• Look: Theme's own, Light or Dark. The colours the theme sets itself stay as they \
             are.",
            "• Size: Fit to tab, or a Phone, Tablet, Laptop or Desktop window, or Custom with a \
             width and height of your own. Windows and dialogs the design opens still appear over \
             the whole of Angland.",
            "Preview is the quickest way to find a layout that does not behave. Try a narrow \
             window, and a dark look.",
        ],
        pictures: &[picture!("preview")],
    },
    Section {
        title: "Files and saving",
        text: &[
            "A design is saved as a text file ending in .frx. File > New, Open… and Save work as \
             you would expect, and so does Save as…. Angland asks before it throws away changes \
             you have not saved. In a browser, Save is called Download.",
            "Angland opens files up to 64 MB. A file with fonts or pictures larger than the \
             limits above, or with layouts nested more than 64 deep, is refused with a message \
             saying why. A file from a newer Angland is refused as well, rather than half read.",
            "On Windows the installer makes .frx files open in Angland when you double-click \
             them. A file can also be given to the program on the command line.",
            "Help > Check for updates… (not in a browser) asks GitHub for the latest release and \
             shows what is new in it. Nothing is checked until you choose it, and nothing is \
             downloaded or installed until you click. In an installed copy, Update now downloads \
             the installer, checks it against the release's checksum, asks about unsaved changes, \
             closes Angland, installs, and starts it again with your file open. A portable copy \
             is offered the release's download page instead.",
        ],
        pictures: &[],
    },
    Section {
        title: "Copy, paste and undo",
        text: &[
            "Edit > Undo and Redo step back and forward through your changes. Dragging a slider \
             or typing a name counts as one step, not one for every move or letter.",
            "Copy and Cut put the selected widgets, with their pictures, on the clipboard as \
             text. Paste puts them after the selected widget, or inside the selected layout, as \
             new widgets. It works between two designs, and between two copies of Angland. What \
             is pasted goes in whole or not at all: if any of it would land where it can't go (a \
             panel anywhere but the top layout, say), nothing is pasted and the message says \
             why.",
            "Duplicate makes a copy of each selected widget, and selects the copies.",
        ],
        pictures: &[],
    },
    Section {
        title: "Turning a design into Rust",
        text: &[
            "The Code tab shows the Rust code your design comes to. Copy puts it on the \
             clipboard. Export… (File > Export Rust…) writes it to a folder you choose, with the \
             fonts and pictures it uses beside it. In a browser it downloads a zip. Angland \
             never replaces a ui.rs that it did not write itself.",
            "The code needs egui 0.36 and nothing else. It gives you:",
            "• State: A struct with a field for each binding, or your own type (see below).",
            "• Action: An enum with a variant for each button action.",
            "• apply_theme(ctx): Call it every frame before drawing. It does nothing once the \
             theme is in place. Fonts take a frame or two to arrive.",
            "• show(ui, &mut state): Draws the design and returns the actions that happened.",
            "Under the code, warnings list everything Angland had to guess or leave out. Read \
             them: they say, for instance, that a binding is used for two kinds of value, that an \
             action has no name, or that a condition is ignored.",
            "• Bindings are fields of: Your own type, such as crate::Settings. A binding \
             account.name then means a field of it, and the code uses your type instead of a \
             State of its own. A combo box or radio group can name an Enum of yours and a variant \
             for each item.",
            "• Translate text with: A function of yours, such as crate::translate, of type \
             fn(&str) -> String. The code calls it on each text the user reads, so the text \
             written in the design is the key. File > Export texts… saves every such text as a \
             JSON file that maps each one to itself, for a translator to fill in; \
             angland-cli texts design.frx -o texts.json does the same from a terminal (add --pot for a gettext template). In Preview, Load .po… shows the design in the language of a .po file.",
            "To make the code from outside Angland, use angland-cli generate design.frx -o \
             ui.rs, which can also check that the file is up to date. To check designs in a continuous-integration job, use angland-cli verify design.frx --code ui.rs, which fails if a design does not open, has warnings (unless --allow-warnings) or has code that is not up to date. Or call the angland-build \
             crate from a build.rs, so that the code is made again whenever the design changes. \
             The examples/custom-form folder shows the second.",
        ],
        pictures: &[picture!("code")],
    },
    Section {
        title: "Your own widgets",
        text: &[
            "A Custom widget is a place where your program draws something Angland has no widget \
             for, such as a chart. Its Function is the path of a function of yours, such as \
             crate::widgets::chart, which the generated code calls with the ui and your state \
             inside the space the widget has.",
            "In Design a custom widget is a labelled box, 160 by 80 points unless you give it a \
             size, because Angland can't run your code. With no function, or one that is not a \
             path, the widget draws a note and the Code panel warns.",
            "Your function is also in charge of what a screen reader says about what it draws. \
             A widget's Accessible name goes to the first widget your function makes that can be \
             clicked, dragged or focused (a button, a slider), and to nothing if it only paints.",
        ],
        pictures: &[],
    },
    Section {
        title: "Loading a design while the program runs",
        text: &[
            "Instead of generating code, a program can read the .frx file itself with the \
             angland-runtime crate, and draw it with show. Its Reloader follows the file, so \
             that saving in Angland changes the running program at once, and keeps the last good \
             design if you save one that is broken.",
            "Angland's own Preview is drawn by the same code, so what you see there is what such \
             a program shows.",
        ],
        pictures: &[],
    },
];

/// The guide's window and where the reader is in it.
#[derive(Default)]
pub(crate) struct Guide {
    pub(crate) open: bool,
    /// A section chosen in the contents, until it has been scrolled to.
    wanted: Option<usize>,
    /// The section being read.
    reading: usize,
    pictures: HashMap<&'static str, TextureHandle>,
}

/// Every section's title, the keys last.
fn titles() -> impl Iterator<Item = &'static str> {
    GUIDE.iter().map(|s| s.title).chain([KEYS])
}

impl Guide {
    /// Opens the window, in front of any other.
    pub(crate) fn bring_up(&mut self, ctx: &egui::Context) {
        self.open = true;
        let layer = egui::LayerId::new(egui::Order::Middle, egui::Id::new(TITLE));
        ctx.move_to_top(layer);
    }

    /// For tests: scrolls to a section, as a click in the contents does.
    #[cfg(test)]
    pub(crate) fn go_to(&mut self, section: usize) {
        self.wanted = Some(section);
    }

    /// For tests: how many sections there are in the contents, the keys included.
    #[cfg(test)]
    pub(crate) fn sections() -> usize {
        titles().count()
    }

    /// Draws the window, if it is open.
    pub(crate) fn show(&mut self, ctx: &egui::Context) {
        if !self.open {
            return;
        }
        let screen = ctx.content_rect();
        // Large, for reading, with room around it where there is any.
        let size = vec2(
            (screen.width() - 80.0).clamp(360.0, 920.0),
            (screen.height() - 120.0).max(260.0),
        );
        let mut open = true;
        egui::Window::new(TITLE)
            .id(egui::Id::new(TITLE))
            .open(&mut open)
            .collapsible(false)
            .default_size(size)
            .pivot(egui::Align2::CENTER_CENTER)
            .default_pos(screen.center())
            .show(ctx, |ui| {
                let row = ui.available_size().max(vec2(360.0, 200.0));
                ui.allocate_ui_with_layout(row, Layout::left_to_right(Align::Min), |ui| {
                    ui.set_height(row.y);
                    ui.vertical(|ui| {
                        ui.set_width(CONTENTS);
                        self.contents(ui, row.y);
                    });
                    ui.separator();
                    ui.vertical(|ui| self.text(ui, row.y));
                });
            });
        self.open = open;
    }

    fn contents(&mut self, ui: &mut Ui, height: f32) {
        ui.label(RichText::new("Contents").strong().size(16.0));
        ui.add_space(4.0);
        ScrollArea::vertical()
            .id_salt("guide-contents")
            .max_height(height - 28.0)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, title) in titles().enumerate() {
                    let text = RichText::new(title).size(14.5);
                    if ui.selectable_label(self.reading == i, text).clicked() {
                        self.wanted = Some(i);
                    }
                }
            });
    }

    fn text(&mut self, ui: &mut Ui, height: f32) {
        ScrollArea::vertical()
            .id_salt("guide-text")
            .max_height(height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                // A margin before the window's edge and the scroll bar.
                ui.set_max_width(ui.available_width() - 14.0);
                // The section being read is the last whose title has reached the top.
                let top = ui.clip_rect().top() + 40.0;
                let mut reading = 0;
                for (i, title) in titles().enumerate() {
                    let heading = ui.label(RichText::new(title).strong().size(19.0));
                    if heading.rect.top() <= top {
                        reading = i;
                    }
                    if self.wanted == Some(i) {
                        heading.scroll_to_me(Some(Align::TOP));
                        self.wanted = None;
                    }
                    ui.add_space(4.0);
                    match GUIDE.get(i) {
                        Some(section) => self.section(ui, section),
                        None => key_list(ui),
                    }
                    ui.add_space(18.0);
                }
                // So that the last sections can be brought to the top too.
                ui.add_space(height * 0.7);
                self.reading = reading;
            });
    }

    fn section(&mut self, ui: &mut Ui, section: &Section) {
        for text in section.text {
            paragraph(ui, text);
            ui.add_space(5.0);
        }
        for picture in section.pictures {
            self.picture(ui, picture);
            ui.add_space(6.0);
        }
    }

    /// A picture no wider than the text, read when first shown.
    fn picture(&mut self, ui: &mut Ui, picture: &Picture) {
        let texture = self.pictures.entry(picture.name).or_insert_with(|| {
            // Smoothed, as it is shown smaller than it is.
            let smooth =
                egui::TextureOptions::LINEAR.with_mipmap_mode(Some(egui::TextureFilter::Linear));
            ui.ctx()
                .load_texture(picture.name, decode(picture.png), smooth)
        });
        let full: Vec2 = texture.size_vec2();
        let width = full.x.min(ui.available_width());
        let size = full * (width / full.x.max(1.0));
        ui.add(egui::Image::new((texture.id(), size)));
    }
}

/// A subheading, an item of a list or a plain paragraph.
fn paragraph(ui: &mut Ui, text: &str) {
    if let Some(title) = text.strip_prefix(SUBHEADING) {
        ui.add_space(6.0);
        ui.label(RichText::new(title).strong().size(16.0));
    } else if let Some(item) = text.strip_prefix(ITEM) {
        // Beside its bullet, so that further lines are indented too.
        ui.horizontal_top(|ui| {
            ui.add_space(4.0);
            ui.label(RichText::new("•").size(SIZE));
            let item = item_text(ui.visuals(), item);
            ui.add(egui::Label::new(item).wrap());
        });
    } else {
        ui.label(RichText::new(text).size(SIZE));
    }
}

/// An item of a list, what comes before its first ": " standing out.
fn item_text(visuals: &Visuals, item: &str) -> LayoutJob {
    let end = item.find(": ").map_or(0, |colon| colon + 1);
    let (term, rest) = item.split_at(end);
    let mut job = LayoutJob::default();
    for (part, color) in [
        (term, visuals.strong_text_color()),
        (rest, visuals.text_color()),
    ] {
        let format = TextFormat::simple(FontId::proportional(SIZE), color);
        job.append(part, 0.0, format);
    }
    job
}

fn decode(png: &[u8]) -> egui::ColorImage {
    let image = image::load_from_memory(png)
        .map(|i| i.to_rgba8())
        .unwrap_or_default();
    let size = [image.width() as usize, image.height() as usize];
    egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw())
}

fn key_list(ui: &mut Ui) {
    egui::Grid::new("guide-keys")
        .num_columns(2)
        .striped(true)
        .show(ui, |ui| {
            for (key, what) in SHORTCUTS {
                ui.label(RichText::new(*key).monospace().size(13.5));
                ui.label(RichText::new(*what).size(SIZE));
                ui.end_row();
            }
        });
}

#[cfg(test)]
mod tests {
    use angland_model::Kind;

    use super::*;
    use crate::dock::Pane;

    fn all_text() -> String {
        GUIDE
            .iter()
            .flat_map(|s| s.text)
            .copied()
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn every_section_has_text_and_a_title_of_its_own() {
        let mut all: Vec<&str> = titles().collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
        for section in GUIDE {
            assert!(!section.text.is_empty(), "{}", section.title);
        }
    }

    #[test]
    fn no_paragraph_has_stray_spaces() {
        for text in GUIDE.iter().flat_map(|s| s.text) {
            assert!(!text.contains("  ") && text.trim() == *text, "{text:?}");
        }
    }

    #[test]
    fn the_term_of_a_list_item_stands_out() {
        let visuals = Visuals::light();
        let job = item_text(&visuals, "Wire: Click a pin: any pin.");
        assert_eq!(job.text, "Wire: Click a pin: any pin.");
        let term = &job.sections[0];
        let range = term.byte_range.start.0..term.byte_range.end.0;
        assert_eq!(&job.text[range], "Wire:");
        assert_eq!(term.format.color, visuals.strong_text_color());
        assert_eq!(job.sections[1].format.color, visuals.text_color());
    }

    #[test]
    fn the_pictures_can_be_read() {
        let pictures: Vec<&Picture> = GUIDE.iter().flat_map(|s| s.pictures).collect();
        assert_eq!(pictures.len(), 3);
        for picture in pictures {
            let [width, height] = decode(picture.png).size;
            assert!(width > 800 && height > 500, "{}", picture.name);
        }
    }

    #[test]
    fn the_guide_names_every_kind_of_widget_and_every_panel() {
        let text = all_text();
        for kind in Kind::ALL {
            // "Colour picker", "Drag value" and the like are named in pairs, so look for the
            // bullet's own words.
            assert!(
                text.contains(kind.name()),
                "{} is not in the guide",
                kind.name()
            );
        }
        for pane in Pane::ALL {
            assert!(
                text.contains(pane.title()),
                "{} is not in the guide",
                pane.title()
            );
        }
    }

    #[test]
    fn the_guide_names_every_palette_group() {
        let text = all_text();
        for category in angland_model::Category::ALL {
            assert!(text.contains(category.name()), "{}", category.name());
        }
    }

    #[test]
    fn the_keys_include_the_ones_the_program_answers_to() {
        let keys: Vec<&str> = SHORTCUTS.iter().map(|(k, _)| *k).collect();
        for key in [
            "F1",
            "Ctrl+N",
            "Ctrl+O",
            "Ctrl+S",
            "Ctrl+Shift+S",
            "Ctrl+Z",
            "Ctrl+D",
            "Delete",
        ] {
            assert!(keys.contains(&key), "{key}");
        }
    }
}
