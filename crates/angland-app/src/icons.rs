//! The picture for each kind of widget, from the Phosphor icon font.

use angland_model::Kind;
use egui_phosphor::regular as icon;

/// The icon for `kind`: one letter of the icon font, which the app adds to egui's fonts when it
/// starts.
pub(crate) fn of(kind: Kind) -> &'static str {
    match kind {
        Kind::Vertical => icon::ROWS,
        Kind::Horizontal => icon::COLUMNS,
        Kind::Grid => icon::SQUARES_FOUR,
        Kind::Group => icon::SELECTION,
        Kind::Collapsing => icon::CARET_CIRCLE_DOWN,
        Kind::Repeat => icon::LIST_BULLETS,
        Kind::ScrollArea => icon::ARROWS_VERTICAL,
        Kind::Tabs => icon::BROWSERS,
        Kind::Window => icon::APP_WINDOW,
        Kind::Panel => icon::SIDEBAR_SIMPLE,
        Kind::Modal => icon::CHAT_CENTERED_TEXT,
        Kind::Label => icon::TEXT_AA,
        Kind::RichLabel => icon::TEXT_B,
        Kind::Button => icon::CURSOR_CLICK,
        Kind::TextEdit => icon::TEXTBOX,
        Kind::Checkbox => icon::CHECK_SQUARE,
        Kind::Hyperlink => icon::LINK,
        Kind::Slider => icon::SLIDERS_HORIZONTAL,
        Kind::DragValue => icon::NUMBER_SQUARE_ONE,
        Kind::ColorPicker => icon::PALETTE,
        Kind::ComboBox => icon::CARET_UP_DOWN,
        Kind::RadioGroup => icon::RADIO_BUTTON,
        Kind::ProgressBar => icon::BATTERY_MEDIUM,
        Kind::Spinner => icon::SPINNER,
        Kind::Separator => icon::MINUS,
        Kind::Spacer => icon::ARROWS_OUT_LINE_VERTICAL,
        Kind::Image => icon::IMAGE,
        Kind::Custom => icon::PUZZLE_PIECE,
        Kind::Use => icon::CUBE,
        Kind::MenuBar => icon::LIST,
        Kind::Menu => icon::LIST_DASHES,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_an_icon_of_its_own() {
        let icons: Vec<&str> = Kind::ALL.iter().map(|k| of(*k)).collect();
        for (i, a) in icons.iter().enumerate() {
            assert!(!a.is_empty());
            assert!(
                !icons[..i].contains(a),
                "{:?} shares its icon",
                Kind::ALL[i]
            );
        }
    }
}
