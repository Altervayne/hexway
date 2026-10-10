//! `[screens] new_screens`: what a screen Hexway has no record of gets, a
//! Secondary bar on the main bar's edge or none. Both files read it through
//! here. The section's name has no dot, so it is never a `screen.` record.
//! Also `[start] hotkey_screen`, the screen Start's hotkey opens Start on,
//! which the `[start]` section reads.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::{LayerSource, LookLayer, parse_token, token_of};
use crate::config::values::{read_value, report_unknown_keys};

pub(in crate::config) const SECTION_SCREENS: &str = "screens";
pub(in crate::config) const KEY_NEW_SCREENS: &str = "new_screens";
pub(in crate::config) const KEY_HOTKEY_SCREEN: &str = "hotkey_screen";

/// What a screen with no setup of its own gets.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum NewScreens {
    /// A Secondary bar on the main bar's edge, never written until the
    /// person edits that screen.
    #[default]
    Secondary,
    /// No bar.
    Nothing,
}

impl NewScreens {
    const TOKENS: [(NewScreens, &'static str); 2] = [
        (NewScreens::Secondary, "secondary"),
        (NewScreens::Nothing, "none"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<NewScreens, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "secondary or none")
    }
}

/// The screen Start's hotkey opens Start on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum HotkeyScreen {
    /// The screen holding the window in front.
    #[default]
    ActiveWindow,
    /// The screen under the pointer.
    Pointer,
    /// The main screen.
    Main,
}

impl HotkeyScreen {
    const TOKENS: [(HotkeyScreen, &'static str); 3] = [
        (HotkeyScreen::ActiveWindow, "active_window"),
        (HotkeyScreen::Pointer, "pointer"),
        (HotkeyScreen::Main, "main"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<HotkeyScreen, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "active_window, pointer or main")
    }
}

/// Read the `[screens]` section into a layer.
pub(in crate::config) fn read_screens_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, &[KEY_NEW_SCREENS], diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or secondary",
        LayerSource::SettingsFile => "secondary",
    };
    layer.new_screens = read_value(
        section,
        KEY_NEW_SCREENS,
        NewScreens::parse,
        fallback,
        diagnostics,
    )
    .map(|(new_screens, _)| new_screens);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{HotkeyScreen, NewScreens};
    use crate::config::reload_config_file;
    use crate::config::store_from_text;

    #[test]
    fn both_files_read_new_screens() {
        let store = store_from_text("[Screens]\nnew_screens = NONE\n");
        assert_eq!(store.look().new_screens, Some(NewScreens::Nothing));
        let config = reload_config_file(Some(b"[screens]\nnew_screens = secondary\n"))
            .expect("the file reads");
        assert_eq!(config.look.new_screens, Some(NewScreens::Secondary));
        let unread = store_from_text("[screens]\nnew_screens = some\n");
        assert_eq!(unread.look().new_screens, None);
    }

    #[test]
    fn both_files_read_the_hotkey_screen_under_start() {
        let store = store_from_text("[start]\nhotkey_screen = Pointer\n");
        assert_eq!(store.look().start_hotkey_screen, Some(HotkeyScreen::Pointer));
        let config = reload_config_file(Some(b"[start]\nhotkey_screen = main\n"))
            .expect("the file reads");
        assert_eq!(config.look.start_hotkey_screen, Some(HotkeyScreen::Main));
        let unread = store_from_text("[start]\nhotkey_screen = mouse\n");
        assert_eq!(unread.look().start_hotkey_screen, None);
        assert_eq!(HotkeyScreen::default().token(), "active_window");
    }
}
