//! The custom Start button: the `[look] start_button*` keys. The button shows
//! the Hexway logo, an icon of its own (a picture by content name, one of
//! Hexway's glyphs, or one or two letters, as a tile's icon is written), or
//! a picture filling a compact container; and whether it widens into a
//! search field where the bar has room. A picture kept while the logo is
//! chosen comes back with Icon; a missing or unreadable one shows the logo,
//! its reference kept. The logo is written `logo`; `mark`, its older name,
//! still reads as the logo.

// -- Crate Imports --
use super::vocabulary::{parse_token, token_of};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::start::{TileIcon, parse_focus, parse_icon, parse_percent};
use crate::config::values::{parse_bool, read_value};

pub(in crate::config) const KEY_START_BUTTON: &str = "start_button";
pub(in crate::config) const KEY_START_BUTTON_ICON: &str = "start_button_icon";
pub(in crate::config) const KEY_START_BUTTON_FOCUS: &str = "start_button_image_focus";
pub(in crate::config) const KEY_START_BUTTON_ZOOM: &str = "start_button_image_zoom";
pub(in crate::config) const KEY_START_BUTTON_UNDERLINE: &str = "start_button_underline";
pub(in crate::config) const KEY_START_BUTTON_SEARCH: &str = "start_button_search";

/// Whether the Start button widens into a search field where the bar has
/// room. A slim side bar never has room.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartButtonSearch {
    #[default]
    WhenRoom,
    Off,
}

impl StartButtonSearch {
    const TOKENS: [(StartButtonSearch, &'static str); 2] =
        [(StartButtonSearch::WhenRoom, "when_room"), (StartButtonSearch::Off, "off")];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<StartButtonSearch, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "when_room or off")
    }
}

/// What the Start button shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StartButtonMode {
    #[default]
    Logo,
    Icon,
    /// A picture filling a compact container; a field takes it as an icon.
    Fill,
}

impl StartButtonMode {
    /// Each mode's token, the written one first: `mark` is only read.
    const TOKENS: [(StartButtonMode, &'static str); 4] = [
        (StartButtonMode::Logo, "logo"),
        (StartButtonMode::Icon, "icon"),
        (StartButtonMode::Fill, "fill"),
        (StartButtonMode::Logo, "mark"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    fn parse(raw_value: &str) -> Result<StartButtonMode, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "logo, icon, or fill")
    }
}

/// What one file says about the Start button.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StartButtonLayer {
    pub mode: Option<StartButtonMode>,
    pub icon: Option<TileIcon>,
    /// Where a fill centres, in percent across and down.
    pub focus: Option<(u16, u16)>,
    /// How far a fill zooms, in percent: 100 to 400.
    pub zoom: Option<u16>,
    pub underline: Option<bool>,
    pub search: Option<StartButtonSearch>,
}

impl StartButtonLayer {
    /// Each key from this layer, else from `under`.
    pub(in crate::config) fn under(&self, under: &StartButtonLayer) -> StartButtonLayer {
        StartButtonLayer {
            mode: self.mode.or(under.mode),
            icon: self.icon.clone().or_else(|| under.icon.clone()),
            focus: self.focus.or(under.focus),
            zoom: self.zoom.or(under.zoom),
            underline: self.underline.or(under.underline),
            search: self.search.or(under.search),
        }
    }
}

/// The Start button as it resolves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StartButtonLook {
    pub mode: StartButtonMode,
    pub icon: Option<TileIcon>,
    pub focus: (u16, u16),
    pub zoom: u16,
    /// The corridor line under an icon.
    pub underline: bool,
    /// Whether the button widens into a search field where there is room.
    pub search: StartButtonSearch,
}

impl StartButtonLook {
    /// `config.ini`'s keys over `settings.ini`'s, each key on its own.
    pub(in crate::config) fn layered(
        config: &StartButtonLayer,
        settings: &StartButtonLayer,
    ) -> StartButtonLook {
        StartButtonLook {
            mode: config.mode.or(settings.mode).unwrap_or_default(),
            icon: config.icon.clone().or_else(|| settings.icon.clone()),
            focus: config.focus.or(settings.focus).unwrap_or((50, 50)),
            zoom: config.zoom.or(settings.zoom).unwrap_or(100),
            underline: config.underline.or(settings.underline).unwrap_or(true),
            search: config.search.or(settings.search).unwrap_or_default(),
        }
    }

    /// The icon the button shows in place of the logo: none while the logo
    /// is chosen or no icon is set.
    pub fn shown_icon(&self) -> Option<&TileIcon> {
        match self.mode {
            StartButtonMode::Logo => None,
            StartButtonMode::Icon | StartButtonMode::Fill => self.icon.as_ref(),
        }
    }
}

/// Read the Start button keys of the `[look]` section into `layer`.
pub(in crate::config) fn read_start_button_keys(
    section: &IniSection,
    layer: &mut StartButtonLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let read_icon = |text: &str| parse_icon(text).ok_or(ICON_EXPECTED);
    let read_focus = |text: &str| parse_focus(text).ok_or(FOCUS_EXPECTED);
    let read_zoom = |text: &str| {
        parse_percent(text)
            .filter(|zoom| (100..=400).contains(zoom))
            .ok_or("a number from 1.0 to 4.0")
    };
    layer.mode = read_value(section, KEY_START_BUTTON, StartButtonMode::parse, "logo", diagnostics)
        .map(|(mode, _)| mode);
    layer.icon = read_value(section, KEY_START_BUTTON_ICON, read_icon, "the logo", diagnostics)
        .map(|(icon, _)| icon);
    layer.focus = read_value(section, KEY_START_BUTTON_FOCUS, read_focus, "0.5, 0.5", diagnostics)
        .map(|(focus, _)| focus);
    layer.zoom = read_value(section, KEY_START_BUTTON_ZOOM, read_zoom, "1.0", diagnostics)
        .map(|(zoom, _)| zoom);
    layer.underline = read_value(section, KEY_START_BUTTON_UNDERLINE, parse_bool, "true", diagnostics)
        .map(|(underline, _)| underline);
    layer.search = read_value(section, KEY_START_BUTTON_SEARCH, StartButtonSearch::parse, "when_room", diagnostics)
        .map(|(search, _)| search);
}

const ICON_EXPECTED: &str = "image:<16 hex>.png, glyph:<name>, or letters:<1 or 2 characters>";
const FOCUS_EXPECTED: &str = "two fractions from 0 to 1, such as 0.5, 0.35";

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{StartButtonLook, StartButtonMode};
    use crate::config::start::TileIcon;
    use crate::config::store_from_text;

    #[test]
    fn the_keys_read_and_a_picture_kept_under_the_logo_shows_nothing() {
        let store = store_from_text(
            "[look]\nstart_button = Logo\nstart_button_icon = image:9f3c0a17e2b4d861.png\n\
             start_button_image_focus = 0.25, 0.75\nstart_button_image_zoom = 1.5\n\
             start_button_underline = no\n",
        );
        let layer = &store.look().start_button;
        assert_eq!(layer.mode, Some(StartButtonMode::Logo));
        assert_eq!(layer.focus, Some((25, 75)));
        assert_eq!(layer.zoom, Some(150));
        assert_eq!(layer.underline, Some(false));
        let look = StartButtonLook::layered(&Default::default(), layer);
        assert_eq!(look.shown_icon(), None);
        let icon = StartButtonLook {
            mode: StartButtonMode::Icon,
            ..look
        };
        assert_eq!(
            icon.shown_icon(),
            Some(&TileIcon::Image("9f3c0a17e2b4d861.png".to_owned()))
        );
    }

    #[test]
    fn a_bad_value_falls_back_on_its_own_and_config_ini_wins_per_key() {
        let settings = store_from_text(
            "[look]\nstart_button = picture\nstart_button_icon = image:../x.png\n\
             start_button_image_zoom = 9\nstart_button_underline = false\n",
        );
        let layer = settings.look().start_button.clone();
        assert_eq!(layer.mode, None);
        assert_eq!(layer.icon, None);
        assert_eq!(layer.zoom, None);
        let config = super::StartButtonLayer {
            mode: Some(StartButtonMode::Icon),
            ..Default::default()
        };
        let look = StartButtonLook::layered(&config, &layer);
        assert_eq!(look.mode, StartButtonMode::Icon);
        assert!(!look.underline);
        assert_eq!((look.focus, look.zoom), ((50, 50), 100));
    }

    #[test]
    fn the_search_field_shows_where_there_is_room_unless_turned_off_and_nothing_is_written_for_it() {
        use super::StartButtonSearch;
        use crate::config::SettingKey;
        let read = |text: &str| store_from_text(&format!("[look]\n{text}\n")).look().start_button.search;
        assert_eq!(read("start_button_search = OFF"), Some(StartButtonSearch::Off));
        assert_eq!(read("start_button_search = When_Room"), Some(StartButtonSearch::WhenRoom));
        assert_eq!(read("start_button_search = never"), None, "strict tokens");
        assert_eq!(read(""), None);
        let look = StartButtonLook::layered(&Default::default(), &Default::default());
        assert_eq!(look.search, StartButtonSearch::WhenRoom, "a missing key reads as when_room");
        let config = super::StartButtonLayer { search: Some(StartButtonSearch::Off), ..Default::default() };
        let settings = super::StartButtonLayer { search: Some(StartButtonSearch::WhenRoom), ..Default::default() };
        assert_eq!(StartButtonLook::layered(&config, &settings).search, StartButtonSearch::Off, "config.ini wins");
        assert_eq!(StartButtonSearch::Off.token(), "off");
        let at = |key| SettingKey::ALL.iter().position(|listed| *listed == key);
        assert_eq!(at(SettingKey::StartButtonSearch), at(SettingKey::StartButtonUnderline).map(|at| at + 1));
        assert!(store_from_text("").setting_text(SettingKey::StartButtonSearch).is_none(), "nothing written");
        let layer = store_from_text("[look]\nstart_button_search = off\n").look().clone();
        let rules = crate::config::ThemeRules::UNCHECKED;
        let mut effective = crate::config::resolve::resolve(&layer, &Default::default(), &[], rules).settings.look;
        assert_eq!(effective.start_button.search, StartButtonSearch::Off);
        effective.start_button.underline = false;
        let saved = crate::config::preset_entries(&effective);
        assert!(saved.iter().all(|(key, _)| *key != SettingKey::StartButtonSearch), "behaviour, not paint: no preset holds it");
        let resolved = |text: &str| {
            let layer = store_from_text(text).look().clone();
            crate::config::resolve::resolve(&layer, &Default::default(), &[], rules).settings
        };
        assert!(resolved("[look]\nstart_button_search = off\n").away_from_default().contains(&SettingKey::StartButtonSearch));
        assert!(!resolved("[look]\nstart_button_search = when_room\n").away_from_default().contains(&SettingKey::StartButtonSearch));
        let mut diagnostics = Vec::new();
        let text = b"[look]\nstart_button_search = off\n";
        crate::config::settings::SettingsStore::from_bytes(Some(text), &mut diagnostics).expect("decodes");
        assert!(diagnostics.is_empty(), "a key of its own: {diagnostics:?}");
    }

    #[test]
    fn the_older_name_reads_as_the_logo_and_the_logo_is_written_logo() {
        for older in ["mark", "MARK"] {
            let store = store_from_text(&format!("[look]\nstart_button = {older}\n"));
            assert_eq!(store.look().start_button.mode, Some(StartButtonMode::Logo), "{older}");
        }
        assert_eq!(StartButtonMode::Logo.token(), "logo");
        assert_eq!(StartButtonMode::Icon.token(), "icon");
        assert_eq!(StartButtonMode::Fill.token(), "fill");
        assert_eq!(StartButtonMode::default(), StartButtonMode::Logo);
    }
}
