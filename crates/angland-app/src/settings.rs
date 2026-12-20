//! What the user has chosen in Edit > Preferences, kept with the panel layout (in a browser, in
//! its local storage) between runs.

use serde::{Deserialize, Serialize};

/// Where the settings are kept. Change the suffix if they change in a way an old copy can't be read as.
pub(crate) const SETTINGS_KEY: &str = "angland.settings.v1";

/// The user's choices.
#[derive(Clone, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub(crate) struct Settings {
    /// The welcome tour has been shown, so it does not start by itself. Unticking "Show the tour
    /// when Angland starts" in Preferences clears it.
    #[serde(default)]
    pub(crate) tour_seen: bool,
}

impl Settings {
    /// What was saved. With nothing saved, someone who has used Angland before there were settings
    /// (they have a saved layout) has found their way around: the tour is not for them.
    pub(crate) fn restore(storage: Option<&dyn eframe::Storage>, used_before: bool) -> Self {
        storage
            .and_then(|s| eframe::get_value(s, SETTINGS_KEY))
            .unwrap_or(Self {
                tour_seen: used_before,
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_survive_being_saved_and_read_and_unknown_fields_are_ignored() {
        let s = Settings { tour_seen: true };
        let text = ron::to_string(&s).expect("written");
        assert_eq!(ron::from_str::<Settings>(&text).expect("read"), s);
        let old: Settings = ron::from_str("(tour_seen: true, something_new: 3)").expect("read");
        assert!(old.tour_seen);
        let empty: Settings = ron::from_str("()").expect("read");
        assert!(!empty.tour_seen);
    }
}
