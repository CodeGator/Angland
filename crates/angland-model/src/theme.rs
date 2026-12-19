//! The look of a whole document: colors, text, spacing, shape and fonts.

use std::sync::Arc;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The font egui uses unless told otherwise.
pub const DEFAULT_FONT: &str = "Default";

/// The fonts that come with Angland, by the names a theme uses for them.
pub const BUNDLED_FONTS: [&str; 2] = ["Inter", "JetBrains Mono"];

/// The font files that come with Angland, by name: what [`BUNDLED_FONTS`] names. They are here so
/// that the program that generates code needs no egui to find them.
#[must_use]
pub fn bundled_font_files() -> &'static [(&'static str, &'static [u8])] {
    const FILES: [(&str, &[u8]); 2] = [
        (
            BUNDLED_FONTS[0],
            include_bytes!("../fonts/Inter-Variable.ttf"),
        ),
        (
            BUNDLED_FONTS[1],
            include_bytes!("../fonts/JetBrainsMono-Regular.ttf"),
        ),
    ];
    &FILES
}

/// The largest font that may be imported, in bytes. A font is stored inside the document.
pub const MAX_FONT_BYTES: usize = 12 * 1024 * 1024;

/// A color, kept in a file as `"#rrggbb"`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgb(pub [u8; 3]);

impl Rgb {
    /// A color from its parts.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self([r, g, b])
    }

    /// The color as `#rrggbb`.
    #[must_use]
    pub fn to_hex(self) -> String {
        let [r, g, b] = self.0;
        format!("#{r:02x}{g:02x}{b:02x}")
    }

    /// Reads `#rrggbb` or `rrggbb`.
    #[must_use]
    pub fn from_hex(text: &str) -> Option<Self> {
        let digits = text.trim().trim_start_matches('#');
        if digits.len() != 6 || !digits.is_ascii() {
            return None;
        }
        let part = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
        Some(Self([part(0)?, part(2)?, part(4)?]))
    }
}

impl Serialize for Rgb {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Rgb {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Rgb::from_hex(&text).ok_or_else(|| {
            serde::de::Error::custom(format!("\"{text}\" is not a color like #4f9cf9"))
        })
    }
}

/// Dark or light.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Base {
    /// Light text on a dark ground.
    #[default]
    Dark,
    /// Dark text on a light ground.
    Light,
}

impl Base {
    /// The name shown to the user.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Base::Dark => "Dark",
            Base::Light => "Light",
        }
    }
}

/// How big each kind of text is, in points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct TextSizes {
    /// Ordinary text.
    pub body: f32,
    /// Headings.
    pub heading: f32,
    /// Captions on buttons.
    pub button: f32,
    /// Small print.
    pub small: f32,
    /// Code.
    pub monospace: f32,
}

impl Default for TextSizes {
    fn default() -> Self {
        Self {
            body: 14.0,
            heading: 22.0,
            button: 14.0,
            small: 11.0,
            monospace: 13.0,
        }
    }
}

/// A font that is kept inside the document, so it travels with it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmbeddedFont {
    /// The name a theme uses for it.
    pub name: String,
    /// The `.ttf` or `.otf` file, written to a document as base64 text.
    #[serde(with = "base64_bytes")]
    pub data: Arc<[u8]>,
}

pub(crate) mod base64_bytes {
    use std::sync::Arc;

    use base64::Engine as _;
    use serde::{Deserialize, Deserializer, Serializer};

    use base64::engine::general_purpose::STANDARD;

    pub(crate) fn serialize<S: Serializer>(
        data: &Arc<[u8]>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&STANDARD.encode(data))
    }

    pub(crate) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Arc<[u8]>, D::Error> {
        let text = String::deserialize(deserializer)?;
        let bytes = STANDARD.decode(text.trim()).map_err(|e| {
            serde::de::Error::custom(format!("embedded data is not valid base64: {e}"))
        })?;
        Ok(bytes.into())
    }
}

/// What a document looks like.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Theme {
    /// Dark or light.
    #[serde(default)]
    pub base: Base,
    /// The color of selection, focus, links, sliders and progress.
    #[serde(default = "default_accent")]
    pub accent: Rgb,
    /// The ground behind everything; the base's own if not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub background: Option<Rgb>,
    /// Pop-up menus and the like; the base's own if not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub surface: Option<Rgb>,
    /// The inside of text boxes, sliders and other inputs; the base's own if not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub input: Option<Rgb>,
    /// The color of text; the base's own if not set.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_color: Option<Rgb>,
    /// How big text is.
    #[serde(default)]
    pub text: TextSizes,
    /// The font for text and headings: "Default", a bundled font or an embedded one.
    #[serde(default = "default_text_font")]
    pub text_font: String,
    /// The font for code.
    #[serde(default = "default_code_font")]
    pub code_font: String,
    /// The gap between widgets, unless a layout sets its own.
    #[serde(default = "default_item_spacing")]
    pub item_spacing: f32,
    /// The space between a button's edge and its caption: across, then down.
    #[serde(default = "default_button_padding")]
    pub button_padding: [f32; 2],
    /// How round the corners of widgets are.
    #[serde(default = "default_rounding")]
    pub rounding: f32,
    /// Fonts kept in the document.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fonts: Vec<EmbeddedFont>,
}

fn default_accent() -> Rgb {
    Rgb::new(0x4f, 0x9c, 0xf9)
}
fn default_text_font() -> String {
    BUNDLED_FONTS[0].to_owned()
}
fn default_code_font() -> String {
    BUNDLED_FONTS[1].to_owned()
}
fn default_item_spacing() -> f32 {
    8.0
}
fn default_button_padding() -> [f32; 2] {
    [10.0, 5.0]
}
fn default_rounding() -> f32 {
    6.0
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            base: Base::Dark,
            accent: default_accent(),
            background: None,
            surface: None,
            input: None,
            text_color: None,
            text: TextSizes::default(),
            text_font: default_text_font(),
            code_font: default_code_font(),
            item_spacing: default_item_spacing(),
            button_padding: default_button_padding(),
            rounding: default_rounding(),
            fonts: Vec::new(),
        }
    }
}

impl Theme {
    /// The smallest and largest text, in points.
    pub const TEXT_RANGE: (f32, f32) = (6.0, 96.0);
    /// The largest gap, padding or rounding, in points.
    pub const SPACE_MAX: f32 = 64.0;

    /// Whether this is the starting theme, which isn't worth writing to a file.
    #[must_use]
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The names of every font a theme may choose, "Default" first.
    #[must_use]
    pub fn font_choices(&self) -> Vec<String> {
        std::iter::once(DEFAULT_FONT.to_owned())
            .chain(BUNDLED_FONTS.iter().map(|s| (*s).to_owned()))
            .chain(self.fonts.iter().map(|f| f.name.clone()))
            .collect()
    }

    /// Keeps a font in the document, under a name nothing else has, and returns that name. It is
    /// `wanted` unless that is taken (by "Default", a bundled font or another import).
    pub fn add_font(&mut self, wanted: &str, data: Arc<[u8]>) -> String {
        let base = match wanted.trim() {
            "" => "Font",
            other => other,
        };
        let taken = |name: &str| {
            self.font_choices()
                .iter()
                .any(|n| n.eq_ignore_ascii_case(name))
        };
        let mut name = base.to_owned();
        let mut n = 2;
        while taken(&name) {
            name = format!("{base} ({n})");
            n += 1;
        }
        self.fonts.push(EmbeddedFont {
            name: name.clone(),
            data,
        });
        name
    }

    /// Drops an imported font. Anything that used it goes back to the starting font.
    pub fn remove_font(&mut self, name: &str) {
        self.fonts.retain(|f| f.name != name);
        if self.text_font == name {
            self.text_font = default_text_font();
        }
        if self.code_font == name {
            self.code_font = default_code_font();
        }
    }

    /// Brings every number within what can be drawn, as a hand-edited file may not, and points a
    /// font that isn't there at the starting one.
    pub fn clamp(&mut self) {
        let (lo, hi) = Self::TEXT_RANGE;
        let fix = |v: &mut f32, lo: f32, hi: f32, fallback: f32| {
            *v = if v.is_finite() {
                v.clamp(lo, hi)
            } else {
                fallback
            };
        };
        let d = TextSizes::default();
        fix(&mut self.text.body, lo, hi, d.body);
        fix(&mut self.text.heading, lo, hi, d.heading);
        fix(&mut self.text.button, lo, hi, d.button);
        fix(&mut self.text.small, lo, hi, d.small);
        fix(&mut self.text.monospace, lo, hi, d.monospace);
        fix(
            &mut self.item_spacing,
            0.0,
            Self::SPACE_MAX,
            default_item_spacing(),
        );
        fix(&mut self.rounding, 0.0, 32.0, default_rounding());
        let [x, y] = default_button_padding();
        fix(&mut self.button_padding[0], 0.0, Self::SPACE_MAX, x);
        fix(&mut self.button_padding[1], 0.0, Self::SPACE_MAX, y);
        let choices = self.font_choices();
        if !choices.contains(&self.text_font) {
            self.text_font = default_text_font();
        }
        if !choices.contains(&self.code_font) {
            self.code_font = default_code_font();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_are_written_as_hex_and_read_back() {
        assert_eq!(Rgb::new(0x4f, 0x9c, 0xf9).to_hex(), "#4f9cf9");
        assert_eq!(Rgb::from_hex("#4F9CF9"), Some(Rgb::new(0x4f, 0x9c, 0xf9)));
        assert_eq!(Rgb::from_hex("00ff00"), Some(Rgb::new(0, 255, 0)));
        for bad in ["", "#12345", "#gggggg", "#1234567", "é12345"] {
            assert_eq!(Rgb::from_hex(bad), None, "{bad}");
        }
    }

    #[test]
    fn the_starting_theme_is_default_and_is_not_written() {
        assert!(Theme::default().is_default());
        let t = Theme {
            rounding: 2.0,
            ..Theme::default()
        };
        assert!(!t.is_default());
    }

    #[test]
    fn imported_fonts_get_names_nothing_else_has() {
        let mut t = Theme::default();
        let data: Arc<[u8]> = vec![1, 2, 3].into();
        assert_eq!(t.add_font("Fira", data.clone()), "Fira");
        assert_eq!(t.add_font("fira", data.clone()), "fira (2)");
        assert_eq!(t.add_font("Inter", data.clone()), "Inter (2)");
        assert_eq!(t.add_font("Default", data.clone()), "Default (2)");
        assert_eq!(t.add_font("  ", data), "Font");
    }

    #[test]
    fn removing_a_font_puts_back_what_used_it() {
        let mut t = Theme::default();
        let name = t.add_font("Fira", vec![0].into());
        t.text_font = name.clone();
        t.remove_font(&name);
        assert!(t.fonts.is_empty());
        assert_eq!(t.text_font, "Inter");
    }

    #[test]
    fn clamping_tames_a_hand_edited_theme() {
        let mut t = Theme::default();
        t.text.body = f32::NAN;
        t.text.heading = 1.0e9;
        t.rounding = -3.0;
        t.button_padding = [f32::INFINITY, 1.0e9];
        t.text_font = "No such font".into();
        t.clamp();
        assert_eq!(t.text.body, 14.0);
        assert_eq!(t.text.heading, Theme::TEXT_RANGE.1);
        assert_eq!(t.rounding, 0.0);
        assert_eq!(t.button_padding, [10.0, Theme::SPACE_MAX]);
        assert_eq!(t.text_font, "Inter");
    }
}
