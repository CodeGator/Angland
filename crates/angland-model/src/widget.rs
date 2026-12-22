//! The kinds of widget, and the properties each one has.

use serde::{Deserialize, Serialize};

/// A group of kinds, as the palette sorts them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    /// Widgets that hold other widgets.
    Layouts,
    /// Text, buttons and links.
    Basic,
    /// Widgets that take a value from the user.
    Input,
    /// Widgets that only show something.
    Display,
}

impl Category {
    /// The categories, in the order the palette shows them.
    pub const ALL: [Category; 4] = [
        Category::Layouts,
        Category::Basic,
        Category::Input,
        Category::Display,
    ];

    /// The name shown to the user.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Category::Layouts => "Layouts",
            Category::Basic => "Basic",
            Category::Input => "Input",
            Category::Display => "Display",
        }
    }
}

/// Which kind of widget a node is, without its properties. This is what the palette offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A line of text.
    Label,
    /// Text in runs, each with its own marks, colour and size.
    RichLabel,
    /// A push button.
    Button,
    /// A one-line or multi-line text box.
    TextEdit,
    /// A check box with a caption.
    Checkbox,
    /// A link to a web address.
    Hyperlink,
    /// A slider for a number.
    Slider,
    /// A number you change by dragging or typing.
    DragValue,
    /// A button that opens a colour picker.
    ColorPicker,
    /// A drop-down list.
    ComboBox,
    /// A set of radio buttons, one chosen.
    RadioGroup,
    /// A bar showing how far something has got.
    ProgressBar,
    /// A busy indicator.
    Spinner,
    /// A line between widgets.
    Separator,
    /// An empty gap.
    Spacer,
    /// A picture kept in the document.
    Image,
    /// A place where the program's own code draws.
    Custom,
    /// A use of a component: a piece of design made once, placed here with its inputs given. It
    /// is not in [`Kind::ALL`]: the palette lists the components themselves.
    Use,
    /// A container that lays its children out top to bottom.
    Vertical,
    /// A container that lays its children out left to right.
    Horizontal,
    /// A container that lays its children out in rows and columns.
    Grid,
    /// A container drawn inside a border.
    Group,
    /// A container with a title that opens and closes.
    Collapsing,
    /// A container drawn once for each element of a list (a `Vec`) of the program's.
    Repeat,
    /// A container that scrolls when its contents are too tall.
    ScrollArea,
    /// A container whose children are pages, one shown at a time, chosen by tabs named for them.
    Tabs,
    /// A container shown as a window over the rest while its flag is true. (In the designer it
    /// is a box in the layout, so that it can be edited.)
    Window,
    /// A container shown over the rest with the rest dimmed, while its flag is true.
    Modal,
    /// A container against an edge of the screen, with the rest of the design in what is left.
    /// It can only go directly in the top layout.
    Panel,
    /// A row of menus, usually at the top of the window (put in a top panel).
    MenuBar,
    /// A menu: a title that opens a list of what is inside (buttons, tick boxes, separators and
    /// other menus). Put it in a menu bar, or in another menu for a submenu.
    Menu,
}

impl Kind {
    /// Every kind, in the order the palette shows them.
    pub const ALL: [Kind; 30] = [
        Kind::Vertical,
        Kind::Horizontal,
        Kind::Grid,
        Kind::Group,
        Kind::Collapsing,
        Kind::Repeat,
        Kind::ScrollArea,
        Kind::Tabs,
        Kind::Window,
        Kind::Modal,
        Kind::Panel,
        Kind::MenuBar,
        Kind::Menu,
        Kind::Label,
        Kind::RichLabel,
        Kind::Button,
        Kind::TextEdit,
        Kind::Checkbox,
        Kind::Hyperlink,
        Kind::Slider,
        Kind::DragValue,
        Kind::ColorPicker,
        Kind::ComboBox,
        Kind::RadioGroup,
        Kind::ProgressBar,
        Kind::Spinner,
        Kind::Separator,
        Kind::Spacer,
        Kind::Image,
        Kind::Custom,
    ];

    /// The name shown to the user.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Kind::Label => "Label",
            Kind::RichLabel => "Rich label",
            Kind::Button => "Button",
            Kind::TextEdit => "Text edit",
            Kind::Checkbox => "Check box",
            Kind::Hyperlink => "Hyperlink",
            Kind::Slider => "Slider",
            Kind::DragValue => "Drag value",
            Kind::ColorPicker => "Colour picker",
            Kind::ComboBox => "Combo box",
            Kind::RadioGroup => "Radio group",
            Kind::ProgressBar => "Progress bar",
            Kind::Spinner => "Spinner",
            Kind::Separator => "Separator",
            Kind::Spacer => "Spacer",
            Kind::Image => "Image",
            Kind::Custom => "Custom",
            Kind::Use => "Component",
            Kind::Vertical => "Vertical layout",
            Kind::Horizontal => "Horizontal layout",
            Kind::Grid => "Grid",
            Kind::Group => "Group",
            Kind::Collapsing => "Collapsing header",
            Kind::Repeat => "Repeated rows",
            Kind::ScrollArea => "Scroll area",
            Kind::Tabs => "Tabs",
            Kind::Window => "Window",
            Kind::Modal => "Modal dialog",
            Kind::Panel => "Panel",
            Kind::MenuBar => "Menu bar",
            Kind::Menu => "Menu",
        }
    }

    /// Where the palette lists it.
    #[must_use]
    pub fn category(self) -> Category {
        match self {
            Kind::Vertical
            | Kind::Horizontal
            | Kind::Grid
            | Kind::Group
            | Kind::Collapsing
            | Kind::Repeat
            | Kind::ScrollArea
            | Kind::Tabs
            | Kind::Window
            | Kind::Modal
            | Kind::Panel
            | Kind::MenuBar
            | Kind::Menu => Category::Layouts,
            Kind::Label
            | Kind::RichLabel
            | Kind::Button
            | Kind::TextEdit
            | Kind::Checkbox
            | Kind::Hyperlink => Category::Basic,
            Kind::Slider
            | Kind::DragValue
            | Kind::ColorPicker
            | Kind::ComboBox
            | Kind::RadioGroup => Category::Input,
            Kind::ProgressBar
            | Kind::Spinner
            | Kind::Separator
            | Kind::Spacer
            | Kind::Image
            | Kind::Use
            | Kind::Custom => Category::Display,
        }
    }

    /// Whether widgets of this kind hold other widgets.
    #[must_use]
    pub fn is_container(self) -> bool {
        self.category() == Category::Layouts
    }
}

/// How a container places its children, which decides where a dropped widget goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flow {
    /// Left to right.
    Row,
    /// Top to bottom.
    Column,
    /// In rows and columns, in reading order.
    Grid,
}

/// The Rust type of a number a slider or drag value keeps, in generated code. The designer's own
/// preview always works in `f32`; this only changes what the generated code binds to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NumberType {
    /// `f32`.
    #[default]
    F32,
    /// `f64`.
    F64,
    /// `i32`.
    I32,
    /// `i64`.
    I64,
    /// `u8`.
    U8,
    /// `u16`.
    U16,
    /// `u32`.
    U32,
    /// `usize`.
    Usize,
}

impl NumberType {
    /// Every type, in the order the inspector lists them.
    pub const ALL: [NumberType; 8] = [
        NumberType::F32,
        NumberType::F64,
        NumberType::I32,
        NumberType::I64,
        NumberType::U8,
        NumberType::U16,
        NumberType::U32,
        NumberType::Usize,
    ];

    /// Whether this is the starting type, which a file leaves out.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == NumberType::F32
    }

    /// The type as written in Rust.
    #[must_use]
    pub fn rust(self) -> &'static str {
        match self {
            NumberType::F32 => "f32",
            NumberType::F64 => "f64",
            NumberType::I32 => "i32",
            NumberType::I64 => "i64",
            NumberType::U8 => "u8",
            NumberType::U16 => "u16",
            NumberType::U32 => "u32",
            NumberType::Usize => "usize",
        }
    }

    /// Whether it holds fractions.
    #[must_use]
    pub fn is_float(self) -> bool {
        matches!(self, NumberType::F32 | NumberType::F64)
    }

    /// The smallest and largest whole number a whole-number type holds. (`i64` and `usize` are
    /// held to what `i64` and `u32` hold, which is more than an `f32` slider can tell apart.)
    #[must_use]
    pub fn whole_range(self) -> (i64, i64) {
        match self {
            NumberType::F32 | NumberType::F64 | NumberType::I64 => (i64::MIN, i64::MAX),
            NumberType::I32 => (i64::from(i32::MIN), i64::from(i32::MAX)),
            NumberType::U8 => (0, i64::from(u8::MAX)),
            NumberType::U16 => (0, i64::from(u16::MAX)),
            NumberType::U32 | NumberType::Usize => (0, i64::from(u32::MAX)),
        }
    }
}

/// How a label's text is marked, over its role. egui has no bold typeface, so `strong` is the
/// theme's stronger text colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextLook {
    /// The stronger colour of the theme.
    #[serde(default)]
    pub strong: bool,
    /// Slanted.
    #[serde(default)]
    pub italic: bool,
    /// A line under it.
    #[serde(default)]
    pub underline: bool,
    /// A line through it.
    #[serde(default)]
    pub strikethrough: bool,
}

impl TextLook {
    /// Whether nothing is set, which a file leaves out.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == TextLook::default()
    }
}

/// One run of a rich label: some text, and how it is marked.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Run {
    /// The text. It is translated, as a label's is.
    pub text: String,
    /// Bold (the theme's stronger colour), italic, underline and strikethrough.
    #[serde(default, skip_serializing_if = "TextLook::is_default")]
    pub look: TextLook,
    /// Set in the monospace font.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub monospace: bool,
    /// Its colour. `None`: the text colour it would have anyway.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color: Option<crate::theme::Rgb>,
    /// Its size in points. `None`: the size it would have anyway.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<f32>,
    /// A web address the run opens when clicked. Empty: not a link. Only `http://` and `https://`
    /// addresses are opened, as for a hyperlink.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link: String,
}

impl Run {
    /// The smallest and largest size a run may have.
    pub const SIZES: (f32, f32) = (6.0, 96.0);

    /// The most runs a rich label keeps; a file with more is cut to this.
    pub const MAX: usize = 64;

    /// Brings the size into its limits, and drops one that is not a number.
    pub(crate) fn clamp(&mut self) {
        self.size = self
            .size
            .filter(|s| s.is_finite())
            .map(|s| s.clamp(Self::SIZES.0, Self::SIZES.1));
    }

    /// A run of plain `text`.
    #[must_use]
    pub fn plain(text: &str) -> Self {
        Run {
            text: text.into(),
            ..Run::default()
        }
    }
}

/// Which of the theme's kinds of text a label is set in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextRole {
    /// Ordinary text.
    #[default]
    Body,
    /// A heading.
    Heading,
    /// Small print.
    Small,
    /// Code.
    Monospace,
}

impl TextRole {
    /// Every role, in the order the inspector lists them.
    pub const ALL: [TextRole; 4] = [
        TextRole::Body,
        TextRole::Heading,
        TextRole::Small,
        TextRole::Monospace,
    ];

    /// The name shown to the user.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            TextRole::Body => "Body",
            TextRole::Heading => "Heading",
            TextRole::Small => "Small",
            TextRole::Monospace => "Monospace",
        }
    }
}

/// Which edge of the screen a panel sits against.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum PanelSide {
    /// Along the top.
    #[default]
    Top,
    /// Along the bottom.
    Bottom,
    /// Down the left.
    Left,
    /// Down the right.
    Right,
}

impl PanelSide {
    /// Every side, in the order the inspector lists them.
    pub const ALL: [PanelSide; 4] = [
        PanelSide::Top,
        PanelSide::Bottom,
        PanelSide::Left,
        PanelSide::Right,
    ];

    /// The name shown to the user.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PanelSide::Top => "Top",
            PanelSide::Bottom => "Bottom",
            PanelSide::Left => "Left",
            PanelSide::Right => "Right",
        }
    }

    /// What egui calls it in code.
    #[must_use]
    pub fn constructor(self) -> &'static str {
        match self {
            PanelSide::Top => "top",
            PanelSide::Bottom => "bottom",
            PanelSide::Left => "left",
            PanelSide::Right => "right",
        }
    }
}

/// A widget and its properties.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Widget {
    /// A line of text.
    Label {
        /// The text shown.
        text: String,
        /// Which of the theme's kinds of text it is set in.
        #[serde(default)]
        role: TextRole,
        /// How the text is marked.
        #[serde(default, skip_serializing_if = "TextLook::is_default")]
        look: TextLook,
    },
    /// Text in runs.
    RichLabel {
        /// The runs, in order, each drawn after the one before.
        runs: Vec<Run>,
    },
    /// A push button.
    Button {
        /// The caption.
        text: String,
        /// The name of the action raised when the button is clicked.
        action: String,
        /// A keyboard shortcut (`Ctrl+S`) that raises the action as a click does. Empty: none.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        shortcut: String,
    },
    /// A text box.
    TextEdit {
        /// The name of the value the text is kept in. Empty: the widget keeps its own.
        binding: String,
        /// Grey text shown while the box is empty.
        hint: String,
        /// Whether the box has several lines.
        multiline: bool,
    },
    /// A colour chosen with a picker.
    ColorPicker {
        /// The name of the value kept (an `[u8; 3]`). Empty: the widget keeps its own.
        binding: String,
        /// The colour it starts as.
        value: crate::theme::Rgb,
    },
    /// A check box.
    Checkbox {
        /// The caption.
        text: String,
        /// The name of the value the state is kept in. Empty: the widget keeps its own.
        binding: String,
    },
    /// A link.
    Hyperlink {
        /// What the link says.
        text: String,
        /// Where it goes. Only `http://` and `https://` addresses are opened.
        url: String,
    },
    /// A slider.
    Slider {
        /// The name of the value kept. Empty: the widget keeps its own.
        binding: String,
        /// The smallest value.
        min: f32,
        /// The largest value.
        max: f32,
        /// The value it starts at.
        value: f32,
        /// Whether it runs up and down.
        vertical: bool,
        /// The type generated code keeps the value in.
        #[serde(default, skip_serializing_if = "NumberType::is_default")]
        number: NumberType,
    },
    /// A draggable number.
    DragValue {
        /// The name of the value kept. Empty: the widget keeps its own.
        binding: String,
        /// The smallest value.
        min: f32,
        /// The largest value.
        max: f32,
        /// The value it starts at.
        value: f32,
        /// How much the value changes for each point the pointer is dragged.
        speed: f32,
        /// The type generated code keeps the value in.
        #[serde(default, skip_serializing_if = "NumberType::is_default")]
        number: NumberType,
    },
    /// A drop-down list.
    ComboBox {
        /// The name of the value kept (the number of the chosen item). Empty: its own.
        binding: String,
        /// The items.
        options: Vec<String>,
        /// The item chosen at the start, counting from 0.
        selected: usize,
        /// The program's enum this keeps the chosen item in, such as `crate::Theme`. Empty: the
        /// number of the item.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        enum_type: String,
        /// The enum's variant for each item, in the same order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        variants: Vec<String>,
    },
    /// Radio buttons.
    RadioGroup {
        /// The name of the value kept (the number of the chosen item). Empty: its own.
        binding: String,
        /// The items.
        options: Vec<String>,
        /// The item chosen at the start, counting from 0.
        selected: usize,
        /// Whether they sit side by side.
        horizontal: bool,
        /// The program's enum this keeps the chosen item in, such as `crate::Theme`. Empty: the
        /// number of the item.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        enum_type: String,
        /// The enum's variant for each item, in the same order.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        variants: Vec<String>,
    },
    /// A progress bar.
    ProgressBar {
        /// The name of the value shown, from 0 to 1. Empty: the widget keeps its own.
        binding: String,
        /// The value it starts at, from 0 to 1.
        value: f32,
        /// Whether to write the percentage on the bar.
        show_percentage: bool,
    },
    /// A busy indicator.
    Spinner,
    /// A line.
    Separator {
        /// Whether it runs up and down.
        vertical: bool,
    },
    /// An empty gap.
    Spacer {
        /// How big the gap is, in points.
        size: f32,
    },
    /// A picture kept in the document. Its width and height are the layout's: left natural it is
    /// shown as big as it is, and never bigger than the room.
    Image {
        /// The name of the picture in the document's images.
        image: String,
    },
    /// A place where the program's own code draws, such as a plot.
    Custom {
        /// The path of the function that draws it, such as `crate::widgets::chart`. Generated
        /// code calls it as `function(ui, state)`.
        function: String,
    },
    /// A use of a component, with what it is given for each of its inputs.
    Use {
        /// The component.
        component: crate::component::ComponentId,
        /// What each input is given. An input not listed has its default (a text) or no field (a
        /// slot).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        args: Vec<crate::component::Arg>,
    },
    /// Children top to bottom.
    Vertical {
        /// The gap between children, in points; the theme's if not set.
        #[serde(default)]
        spacing: Option<f32>,
    },
    /// Children left to right.
    Horizontal {
        /// The gap between children, in points; the theme's if not set.
        #[serde(default)]
        spacing: Option<f32>,
    },
    /// Children in rows and columns. With `striped` and `header` it is a table.
    Grid {
        /// How many children make a row.
        columns: usize,
        /// Whether every other row has a shade behind it.
        #[serde(default)]
        striped: bool,
        /// Whether the first row is a header: its texts are drawn in the strong colour.
        #[serde(default)]
        header: bool,
        /// The gap between cells, in points; the theme's if not set.
        #[serde(default)]
        spacing: Option<f32>,
    },
    /// Children top to bottom, inside a border.
    Group {
        /// The gap between children, in points; the theme's if not set.
        #[serde(default)]
        spacing: Option<f32>,
    },
    /// Children under a title that opens and closes.
    Collapsing {
        /// The title.
        title: String,
        /// Whether it starts open.
        open: bool,
    },
    /// Children in an area that scrolls when they don't fit its height.
    ScrollArea,
    /// Children top to bottom, drawn once for each element of a list of the program's. What they
    /// are bound to is a field of that element (`done`, not `todos.done`).
    Repeat {
        /// The path of the list in the program's own type (`todos`, or `account.todos`): a `Vec`
        /// whose elements have the fields the children are bound to.
        list: String,
        /// How many rows the designer draws, since it has no list. (The program has as many as its
        /// list.)
        rows: usize,
        /// The gap between rows and between children, in points; the theme's if not set.
        #[serde(default)]
        spacing: Option<f32>,
    },
    /// Children in a window over the rest, shown while its flag is true.
    Window {
        /// The title.
        title: String,
        /// The name of the flag that says whether it is shown. Empty: the widget keeps its own.
        binding: String,
        /// Whether it is shown to begin with.
        open: bool,
    },
    /// Children in a panel against an edge: the rest of the design fills what is left. A panel
    /// is drawn before everything else in the top layout, whatever its place in the list.
    Panel {
        /// The edge.
        side: PanelSide,
        /// How wide (down the side) or tall (along the top or bottom) it is: exactly, or at least
        /// that when it can be dragged bigger.
        size: f32,
        /// Whether the user can drag its edge to make it bigger.
        resizable: bool,
    },
    /// Menus side by side, usually in a top panel.
    MenuBar,
    /// Children in a list that opens from its title: buttons, tick boxes, separators and other
    /// menus (which are submenus). In the designer it is drawn open, so that it can be edited.
    Menu {
        /// What the menu is called on the bar.
        title: String,
    },
    /// Children in a dialog over the rest, which is dimmed, shown while its flag is true.
    Modal {
        /// The name of the flag that says whether it is shown. Empty: the widget keeps its own.
        binding: String,
        /// Whether it is shown to begin with.
        open: bool,
        /// How wide the dialog is. (egui sizes a dialog from its contents with no room to wrap
        /// text in, so it is given a width.)
        width: f32,
    },
    /// Children as pages, each titled by the name of the child, one shown at a time.
    Tabs {
        /// The name of the value kept: the number of the page shown. Empty: the widget keeps its
        /// own.
        binding: String,
        /// The page shown to begin with, counting from 0.
        selected: usize,
    },
}

/// One editable property of a widget, as the inspector shows it.
#[derive(Debug)]
pub enum Prop<'a> {
    /// Free text.
    Text {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut String,
    },
    /// On or off.
    Flag {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut bool,
    },
    /// A number between two limits.
    Number {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut f32,
        /// The smallest value.
        min: f32,
        /// The largest value.
        max: f32,
        /// How much dragging changes it.
        speed: f32,
    },
    /// A whole number between two limits.
    Count {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut usize,
        /// The smallest value.
        min: usize,
        /// The largest value.
        max: usize,
    },
    /// A number that may be left to the theme.
    OptionalNumber {
        /// What the property is called.
        label: &'static str,
        /// The value; `None` means the theme's.
        value: &'a mut Option<f32>,
        /// The smallest value.
        min: f32,
        /// The largest value.
        max: f32,
        /// How much dragging changes it.
        speed: f32,
    },
    /// A colour.
    Color {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut crate::theme::Rgb,
    },
    /// Which edge a panel is on.
    Side {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut PanelSide,
    },
    /// Which kind of text.
    Role {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut TextRole,
    },
    /// The Rust type of a number in generated code.
    NumberKind {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut NumberType,
    },
    /// A list of lines of text, edited one to a line.
    Lines {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut Vec<String>,
    },
    /// The runs of a rich label, each with its own text and marks.
    Runs {
        /// What the property is called.
        label: &'static str,
        /// The value.
        value: &'a mut Vec<Run>,
    },
}

/// The widest range the number properties of sliders and the like are allowed.
const RANGE: f32 = 1.0e6;

fn text<'a>(label: &'static str, value: &'a mut String) -> Prop<'a> {
    Prop::Text { label, value }
}

fn flag<'a>(label: &'static str, value: &'a mut bool) -> Prop<'a> {
    Prop::Flag { label, value }
}

fn number<'a>(label: &'static str, value: &'a mut f32, min: f32, max: f32, speed: f32) -> Prop<'a> {
    Prop::Number {
        label,
        value,
        min,
        max,
        speed,
    }
}

/// A number with the limits and speed that suit a slider's or drag value's own range.
fn ranged<'a>(label: &'static str, value: &'a mut f32) -> Prop<'a> {
    number(label, value, -RANGE, RANGE, 0.1)
}

fn spacing(value: &mut Option<f32>) -> Prop<'_> {
    Prop::OptionalNumber {
        label: "Spacing",
        value,
        min: 0.0,
        max: 64.0,
        speed: 0.25,
    }
}

impl Widget {
    /// The most sample rows a `Repeat` draws. A file asking for more is brought down to this, as
    /// each row is drawn (and copied) every frame.
    pub const MAX_ROWS: usize = 20;

    /// A new widget of `kind` with sensible starting properties.
    #[must_use]
    pub fn new(kind: Kind) -> Self {
        let options = || vec!["One".to_owned(), "Two".to_owned(), "Three".to_owned()];
        match kind {
            Kind::Label => Widget::Label {
                text: "Label".into(),
                role: TextRole::Body,
                look: TextLook::default(),
            },
            Kind::RichLabel => Widget::RichLabel {
                runs: vec![
                    Run::plain("Some "),
                    Run {
                        text: "rich".into(),
                        look: TextLook {
                            strong: true,
                            ..TextLook::default()
                        },
                        ..Run::default()
                    },
                    Run::plain(" text"),
                ],
            },
            Kind::Button => Widget::Button {
                text: "Button".into(),
                action: String::new(),
                shortcut: String::new(),
            },
            Kind::TextEdit => Widget::TextEdit {
                binding: String::new(),
                hint: String::new(),
                multiline: false,
            },
            Kind::Checkbox => Widget::Checkbox {
                text: "Check box".into(),
                binding: String::new(),
            },
            Kind::ColorPicker => Widget::ColorPicker {
                binding: String::new(),
                value: crate::theme::Rgb::new(255, 128, 0),
            },
            Kind::Hyperlink => Widget::Hyperlink {
                text: "Link".into(),
                url: "https://".into(),
            },
            Kind::Slider => Widget::Slider {
                binding: String::new(),
                min: 0.0,
                max: 100.0,
                value: 50.0,
                vertical: false,
                number: NumberType::F32,
            },
            Kind::DragValue => Widget::DragValue {
                binding: String::new(),
                min: 0.0,
                max: 100.0,
                value: 0.0,
                speed: 1.0,
                number: NumberType::F32,
            },
            Kind::ComboBox => Widget::ComboBox {
                binding: String::new(),
                options: options(),
                selected: 0,
                enum_type: String::new(),
                variants: Vec::new(),
            },
            Kind::RadioGroup => Widget::RadioGroup {
                binding: String::new(),
                options: options(),
                selected: 0,
                horizontal: false,
                enum_type: String::new(),
                variants: Vec::new(),
            },
            Kind::ProgressBar => Widget::ProgressBar {
                binding: String::new(),
                value: 0.5,
                show_percentage: true,
            },
            Kind::Spinner => Widget::Spinner,
            Kind::Separator => Widget::Separator { vertical: false },
            Kind::Spacer => Widget::Spacer { size: 16.0 },
            Kind::Image => Widget::Image {
                image: String::new(),
            },
            Kind::Use => Widget::Use {
                component: crate::component::ComponentId(0),
                args: Vec::new(),
            },
            Kind::Custom => Widget::Custom {
                function: String::new(),
            },
            Kind::Vertical => Widget::Vertical { spacing: None },
            Kind::Horizontal => Widget::Horizontal { spacing: None },
            Kind::Grid => Widget::Grid {
                columns: 2,
                striped: false,
                header: false,
                spacing: None,
            },
            Kind::Group => Widget::Group { spacing: None },
            Kind::Collapsing => Widget::Collapsing {
                title: "Section".into(),
                open: true,
            },
            Kind::ScrollArea => Widget::ScrollArea,
            Kind::MenuBar => Widget::MenuBar,
            Kind::Menu => Widget::Menu {
                title: "Menu".into(),
            },
            Kind::Repeat => Widget::Repeat {
                list: String::new(),
                rows: 3,
                spacing: None,
            },
            Kind::Window => Widget::Window {
                title: "Window".into(),
                binding: String::new(),
                open: false,
            },
            Kind::Panel => Widget::Panel {
                side: PanelSide::Top,
                size: 120.0,
                resizable: true,
            },
            Kind::Modal => Widget::Modal {
                binding: String::new(),
                open: false,
                width: 320.0,
            },
            Kind::Tabs => Widget::Tabs {
                binding: String::new(),
                selected: 0,
            },
        }
    }

    /// Which kind this widget is.
    #[must_use]
    pub fn kind(&self) -> Kind {
        match self {
            Widget::Label { .. } => Kind::Label,
            Widget::RichLabel { .. } => Kind::RichLabel,
            Widget::Button { .. } => Kind::Button,
            Widget::TextEdit { .. } => Kind::TextEdit,
            Widget::Checkbox { .. } => Kind::Checkbox,
            Widget::Hyperlink { .. } => Kind::Hyperlink,
            Widget::ColorPicker { .. } => Kind::ColorPicker,
            Widget::Slider { .. } => Kind::Slider,
            Widget::DragValue { .. } => Kind::DragValue,
            Widget::ComboBox { .. } => Kind::ComboBox,
            Widget::RadioGroup { .. } => Kind::RadioGroup,
            Widget::ProgressBar { .. } => Kind::ProgressBar,
            Widget::Spinner => Kind::Spinner,
            Widget::Separator { .. } => Kind::Separator,
            Widget::Spacer { .. } => Kind::Spacer,
            Widget::Image { .. } => Kind::Image,
            Widget::Custom { .. } => Kind::Custom,
            Widget::Use { .. } => Kind::Use,
            Widget::Vertical { .. } => Kind::Vertical,
            Widget::Horizontal { .. } => Kind::Horizontal,
            Widget::Grid { .. } => Kind::Grid,
            Widget::Group { .. } => Kind::Group,
            Widget::Collapsing { .. } => Kind::Collapsing,
            Widget::Repeat { .. } => Kind::Repeat,
            Widget::Tabs { .. } => Kind::Tabs,
            Widget::Window { .. } => Kind::Window,
            Widget::Modal { .. } => Kind::Modal,
            Widget::Panel { .. } => Kind::Panel,
            Widget::ScrollArea => Kind::ScrollArea,
            Widget::MenuBar => Kind::MenuBar,
            Widget::Menu { .. } => Kind::Menu,
        }
    }

    /// Whether this widget holds other widgets.
    #[must_use]
    pub fn is_container(&self) -> bool {
        self.kind().is_container()
    }

    /// Whether a screen reader would have nothing to say about this widget without a name of the
    /// designer's own: it shows no text, or none that says what it is for. (A text box's hint
    /// counts as its text.)
    #[must_use]
    pub fn needs_accessible_name(&self) -> bool {
        match self {
            Widget::Image { .. }
            | Widget::Slider { .. }
            | Widget::DragValue { .. }
            | Widget::ColorPicker { .. }
            | Widget::ComboBox { .. }
            | Widget::RadioGroup { .. }
            | Widget::ProgressBar { .. } => true,
            Widget::TextEdit { hint: text, .. }
            | Widget::Button { text, .. }
            | Widget::Checkbox { text, .. }
            | Widget::Hyperlink { text, .. } => text.trim().is_empty(),
            _ => false,
        }
    }

    /// How a container places its children; `None` for a widget that has none.
    #[must_use]
    pub fn flow(&self) -> Option<Flow> {
        match self {
            Widget::Horizontal { .. } | Widget::MenuBar => Some(Flow::Row),
            Widget::Grid { .. } => Some(Flow::Grid),
            Widget::Vertical { .. }
            | Widget::Group { .. }
            | Widget::Collapsing { .. }
            | Widget::Repeat { .. }
            | Widget::Tabs { .. }
            | Widget::Window { .. }
            | Widget::Modal { .. }
            | Widget::Panel { .. }
            | Widget::Menu { .. }
            | Widget::ScrollArea => Some(Flow::Column),
            _ => None,
        }
    }

    /// Whether this is drawn over the rest, outside the layout it was put in, when it is shown.
    #[must_use]
    pub fn is_floating(&self) -> bool {
        matches!(
            self,
            Widget::Window { .. } | Widget::Modal { .. } | Widget::Panel { .. }
        )
    }

    /// What kind of value this widget keeps, for a condition to test. `None` for a widget that
    /// keeps none, or one (a colour) that nothing can be tested against.
    #[must_use]
    pub fn value_kind(&self) -> Option<crate::gate::ValueKind> {
        use crate::gate::ValueKind;
        match self {
            Widget::TextEdit { .. } => Some(ValueKind::Text),
            Widget::Checkbox { .. } | Widget::Window { .. } | Widget::Modal { .. } => {
                Some(ValueKind::Flag)
            }
            Widget::Slider { .. } | Widget::DragValue { .. } | Widget::ProgressBar { .. } => {
                Some(ValueKind::Number)
            }
            Widget::ComboBox { .. } | Widget::RadioGroup { .. } | Widget::Tabs { .. } => {
                Some(ValueKind::Choice)
            }
            _ => None,
        }
    }

    /// The name of the value this widget keeps, if it keeps one. Empty means it keeps its own.
    #[must_use]
    pub fn binding(&self) -> Option<&str> {
        match self {
            Widget::TextEdit { binding, .. }
            | Widget::Checkbox { binding, .. }
            | Widget::ColorPicker { binding, .. }
            | Widget::Tabs { binding, .. }
            | Widget::Window { binding, .. }
            | Widget::Modal { binding, .. }
            | Widget::Slider { binding, .. }
            | Widget::DragValue { binding, .. }
            | Widget::ComboBox { binding, .. }
            | Widget::RadioGroup { binding, .. }
            | Widget::ProgressBar { binding, .. } => Some(binding),
            _ => None,
        }
    }

    /// Calls `f` on each text of this widget that the user reads (not an address or a name), to
    /// change it.
    pub fn for_each_text_mut(&mut self, f: &mut dyn FnMut(&mut String)) {
        match self {
            Widget::Label { text, .. }
            | Widget::Button { text, .. }
            | Widget::Checkbox { text, .. }
            | Widget::Hyperlink { text, .. } => f(text),
            Widget::TextEdit { hint, .. } => f(hint),
            Widget::RichLabel { runs } => runs.iter_mut().for_each(|r| f(&mut r.text)),
            Widget::Collapsing { title, .. }
            | Widget::Window { title, .. }
            | Widget::Menu { title } => f(title),
            Widget::ComboBox { options, .. } | Widget::RadioGroup { options, .. } => {
                options.iter_mut().for_each(f);
            }
            _ => {}
        }
    }

    /// The name of the value this widget keeps, to change it.
    pub fn binding_mut(&mut self) -> Option<&mut String> {
        match self {
            Widget::TextEdit { binding, .. }
            | Widget::Checkbox { binding, .. }
            | Widget::ColorPicker { binding, .. }
            | Widget::Tabs { binding, .. }
            | Widget::Window { binding, .. }
            | Widget::Modal { binding, .. }
            | Widget::Slider { binding, .. }
            | Widget::DragValue { binding, .. }
            | Widget::ComboBox { binding, .. }
            | Widget::RadioGroup { binding, .. }
            | Widget::ProgressBar { binding, .. } => Some(binding),
            _ => None,
        }
    }

    /// The properties the inspector offers, in display order.
    pub fn props_mut(&mut self) -> Vec<Prop<'_>> {
        match self {
            Widget::Label {
                text: t,
                role,
                look,
            } => vec![
                text("Text", t),
                Prop::Role {
                    label: "Style",
                    value: role,
                },
                flag("Strong", &mut look.strong),
                flag("Italic", &mut look.italic),
                flag("Underline", &mut look.underline),
                flag("Strikethrough", &mut look.strikethrough),
            ],
            Widget::RichLabel { runs } => vec![Prop::Runs {
                label: "Runs",
                value: runs,
            }],
            Widget::Button {
                text: t,
                action,
                shortcut,
            } => vec![
                text("Text", t),
                text("Action", action),
                text("Shortcut", shortcut),
            ],
            Widget::TextEdit {
                binding,
                hint,
                multiline,
            } => vec![
                text("Binding", binding),
                text("Hint", hint),
                flag("Multiline", multiline),
            ],
            Widget::Checkbox { text: t, binding } => {
                vec![text("Text", t), text("Binding", binding)]
            }
            Widget::Hyperlink { text: t, url } => vec![text("Text", t), text("Address", url)],
            Widget::ColorPicker { binding, value } => {
                vec![
                    text("Binding", binding),
                    Prop::Color {
                        label: "Colour",
                        value,
                    },
                ]
            }
            Widget::Slider {
                binding,
                min,
                max,
                value,
                vertical,
                number,
            } => vec![
                text("Binding", binding),
                Prop::NumberKind {
                    label: "Type",
                    value: number,
                },
                ranged("Minimum", min),
                ranged("Maximum", max),
                ranged("Value", value),
                flag("Vertical", vertical),
            ],
            Widget::DragValue {
                binding,
                min,
                max,
                value,
                speed,
                number: kind,
            } => vec![
                text("Binding", binding),
                Prop::NumberKind {
                    label: "Type",
                    value: kind,
                },
                ranged("Minimum", min),
                ranged("Maximum", max),
                ranged("Value", value),
                number("Speed", speed, 0.001, 1000.0, 0.05),
            ],
            Widget::ComboBox {
                binding,
                options,
                selected,
                enum_type,
                variants,
            } => {
                let last = options.len().saturating_sub(1);
                vec![
                    text("Binding", binding),
                    Prop::Lines {
                        label: "Items",
                        value: options,
                    },
                    Prop::Count {
                        label: "Selected",
                        value: selected,
                        min: 0,
                        max: last,
                    },
                    text("Enum", enum_type),
                    Prop::Lines {
                        label: "Variants",
                        value: variants,
                    },
                ]
            }
            Widget::RadioGroup {
                binding,
                options,
                selected,
                horizontal,
                enum_type,
                variants,
            } => {
                let last = options.len().saturating_sub(1);
                vec![
                    text("Binding", binding),
                    Prop::Lines {
                        label: "Items",
                        value: options,
                    },
                    Prop::Count {
                        label: "Selected",
                        value: selected,
                        min: 0,
                        max: last,
                    },
                    flag("Horizontal", horizontal),
                    text("Enum", enum_type),
                    Prop::Lines {
                        label: "Variants",
                        value: variants,
                    },
                ]
            }
            Widget::ProgressBar {
                binding,
                value,
                show_percentage,
            } => vec![
                text("Binding", binding),
                number("Value", value, 0.0, 1.0, 0.01),
                flag("Show percentage", show_percentage),
            ],
            Widget::Spinner | Widget::ScrollArea | Widget::MenuBar => Vec::new(),
            Widget::Separator { vertical } => vec![flag("Vertical", vertical)],
            Widget::Spacer { size } => vec![number("Size", size, 0.0, 512.0, 0.5)],
            Widget::Image { image } => vec![text("Image", image)],
            Widget::Custom { function } => vec![text("Function", function)],
            // A use's inputs depend on its component, which the widget does not hold.
            Widget::Use { .. } => Vec::new(),
            Widget::Vertical { spacing: s }
            | Widget::Horizontal { spacing: s }
            | Widget::Group { spacing: s } => vec![spacing(s)],
            Widget::Repeat {
                list,
                rows,
                spacing: s,
            } => vec![
                text("List", list),
                Prop::Count {
                    label: "Sample rows",
                    value: rows,
                    min: 1,
                    max: Self::MAX_ROWS,
                },
                spacing(s),
            ],
            Widget::Grid {
                columns,
                striped,
                header,
                spacing: s,
            } => vec![
                Prop::Count {
                    label: "Columns",
                    value: columns,
                    min: 1,
                    max: 32,
                },
                flag("Striped rows", striped),
                flag("Header row", header),
                spacing(s),
            ],
            Widget::Collapsing { title, open } => vec![text("Title", title), flag("Open", open)],
            Widget::Menu { title } => vec![text("Title", title)],
            Widget::Window {
                title,
                binding,
                open,
            } => vec![
                text("Title", title),
                text("Binding", binding),
                flag("Open to begin with", open),
            ],
            Widget::Panel {
                side,
                size,
                resizable,
            } => vec![
                Prop::Side {
                    label: "Side",
                    value: side,
                },
                Prop::Number {
                    label: "Size",
                    value: size,
                    min: 20.0,
                    max: 2000.0,
                    speed: 1.0,
                },
                flag("Can be dragged bigger", resizable),
            ],
            Widget::Modal {
                binding,
                open,
                width,
            } => vec![
                text("Binding", binding),
                flag("Open to begin with", open),
                Prop::Number {
                    label: "Width",
                    value: width,
                    min: 80.0,
                    max: 2000.0,
                    speed: 1.0,
                },
            ],
            Widget::Tabs { binding, selected } => vec![
                text("Binding", binding),
                Prop::Count {
                    label: "First page",
                    value: selected,
                    min: 0,
                    max: 99,
                },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rich_label_keeps_its_runs_through_a_file_and_leaves_out_what_is_plain() {
        let mut doc = crate::Document::new();
        let root = doc.root.id;
        let mut node = doc.create(Kind::RichLabel);
        node.widget = Widget::RichLabel {
            runs: vec![
                Run::plain("Hello "),
                Run {
                    text: "world".into(),
                    look: TextLook {
                        italic: true,
                        ..TextLook::default()
                    },
                    monospace: true,
                    color: Some(crate::theme::Rgb::new(200, 0, 0)),
                    size: Some(20.0),
                    link: "https://example.com".into(),
                },
            ],
        };
        doc.insert(root, 0, node).unwrap();
        let text = doc.to_ron().unwrap();
        assert_eq!(
            text.matches("look:").count(),
            1,
            "a plain run has no marks written"
        );
        let back = crate::Document::from_ron(&text).unwrap();
        assert_eq!(back.root.children[0].widget, doc.root.children[0].widget);
    }

    #[test]
    fn runs_are_cut_and_sizes_brought_into_range_when_a_file_is_read() {
        let mut doc = crate::Document::new();
        let root = doc.root.id;
        let mut node = doc.create(Kind::RichLabel);
        node.widget = Widget::RichLabel {
            runs: (0..Run::MAX + 10)
                .map(|i| Run {
                    size: Some(if i == 0 { 1.0e9 } else { f32::NAN }),
                    ..Run::plain("x")
                })
                .collect(),
        };
        doc.insert(root, 0, node).unwrap();
        let back = crate::Document::from_ron(&doc.to_ron().unwrap()).unwrap();
        let Widget::RichLabel { runs } = &back.root.children[0].widget else {
            panic!("a rich label")
        };
        assert_eq!(runs.len(), Run::MAX);
        assert_eq!(runs[0].size, Some(Run::SIZES.1));
        assert_eq!(runs[1].size, None);
    }

    #[test]
    fn a_rich_labels_texts_are_the_ones_translated_and_substituted() {
        let mut w = Widget::new(Kind::RichLabel);
        let mut seen = Vec::new();
        w.for_each_text_mut(&mut |t| seen.push(t.clone()));
        assert_eq!(seen, ["Some ", "rich", " text"]);
    }

    #[test]
    fn every_kind_builds_the_widget_of_its_own_kind() {
        for kind in Kind::ALL {
            assert_eq!(Widget::new(kind).kind(), kind);
        }
    }

    #[test]
    fn every_kind_is_in_the_palette_once() {
        for kind in Kind::ALL {
            assert_eq!(Kind::ALL.iter().filter(|k| **k == kind).count(), 1);
        }
        // ALL is how the palette lists them: nothing may be missing.
        assert_eq!(Kind::ALL.len(), 30);
    }

    #[test]
    fn only_layouts_have_a_flow_and_hold_children() {
        for kind in Kind::ALL {
            let widget = Widget::new(kind);
            assert_eq!(widget.is_container(), widget.flow().is_some(), "{kind:?}");
            assert_eq!(widget.is_container(), kind.category() == Category::Layouts);
        }
    }

    #[test]
    fn every_widget_lists_its_properties() {
        for kind in Kind::ALL {
            let mut widget = Widget::new(kind);
            let has_binding = widget.binding().is_some();
            let props = widget.props_mut();
            let binds = props
                .iter()
                .any(|p| matches!(p, Prop::Text { label, .. } if *label == "Binding"));
            assert_eq!(binds, has_binding, "{kind:?}");
            // Only these have nothing to set (a scroll area is sized by its layout, a menu bar
            // is only a row of menus).
            assert_eq!(
                props.is_empty(),
                matches!(kind, Kind::Spinner | Kind::ScrollArea | Kind::MenuBar),
                "{kind:?}"
            );
        }
    }
    #[test]
    fn menus_hold_buttons_and_other_menus_and_have_a_title() {
        let mut menu = Widget::new(Kind::Menu);
        assert!(menu.is_container());
        assert_eq!(menu.flow(), Some(Flow::Column));
        assert_eq!(Widget::new(Kind::MenuBar).flow(), Some(Flow::Row));
        let mut seen = String::new();
        menu.for_each_text_mut(&mut |t| seen = t.clone());
        assert_eq!(seen, "Menu", "the title is a text, so it is translated");
    }
}
