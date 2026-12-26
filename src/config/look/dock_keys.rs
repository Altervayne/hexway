//! The `[dock]` keys of the look layer: where Start sits on a screen in dock
//! form, whether the dock's icons grow under the pointer, what the dock does
//! when a window needs its place, whether the top bar carries the file shelf,
//! whether it shows the menus of the app in front, and the shortcut that steps
//! the keyboard through them. Both files read them through here.

// -- Crate Imports --
use super::look_keys::{LayerSource, LookLayer};
use super::vocabulary::{parse_token, token_of};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::start::{HotkeyChord, HotkeyKey, HotkeySetting};
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_DOCK: &str = "dock";
pub(in crate::config) const KEY_DOCK_START: &str = "start";
pub(in crate::config) const KEY_MAGNIFICATION: &str = "magnification";
pub(in crate::config) const KEY_DOCK_ROOM: &str = "room";
pub(in crate::config) const KEY_SHELF: &str = "shelf";
pub(in crate::config) const KEY_APP_MENUS: &str = "app_menus";
pub(in crate::config) const KEY_STEP_HOTKEY: &str = "step_hotkey";

/// The shortcut that steps the keyboard through the top bar, the shelf and the
/// dock, until the person sets another or none: Ctrl+Alt+Space.
const STEP_HOTKEY: HotkeySetting =
    HotkeySetting::Chord(HotkeyChord { control: true, alt: true, shift: false, key: HotkeyKey::Space });

// ##########
// # Values #
// ##########

/// Where the Start button of a screen in dock form sits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DockStart {
    /// First on the dock, beside the apps.
    #[default]
    Dock,
    /// At the left end of the top bar.
    Corner,
}

impl DockStart {
    const TOKENS: [(DockStart, &'static str); 2] = [(DockStart::Dock, "dock"), (DockStart::Corner, "corner")];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<DockStart, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "dock or corner")
    }
}

/// What the dock does when a window needs its place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DockRoom {
    /// It leaves while a window covers its place, and comes back at the edge.
    #[default]
    MovesAside,
    /// It becomes a bar of the screen's whole width under a window that stands
    /// on its strip.
    SpreadsOut,
    /// Windows stop above it.
    Stays,
    /// It shows at the edge alone.
    AlwaysHides,
}

impl DockRoom {
    /// The ways the files name, in the order Settings lists them.
    const TOKENS: [(DockRoom, &'static str); 4] = [
        (DockRoom::MovesAside, "moves_aside"),
        (DockRoom::SpreadsOut, "spreads_out"),
        (DockRoom::Stays, "stays"),
        (DockRoom::AlwaysHides, "always_hides"),
    ];

    pub fn token(self) -> &'static str {
        token_of(self, &Self::TOKENS)
    }

    pub(in crate::config) fn parse(raw_value: &str) -> Result<DockRoom, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "moves_aside, spreads_out, stays or always_hides")
    }

    /// The strip windows leave free at the bottom of the screen, in DIPs: the
    /// same whether the dock is out or away, so no window moves with it.
    pub const fn strip(self) -> f32 {
        match self {
            DockRoom::MovesAside | DockRoom::AlwaysHides => 0.0,
            DockRoom::SpreadsOut => 71.0,
            DockRoom::Stays => 88.0,
        }
    }

    /// The thickness of the dock's band, in DIPs: the strip it keeps, or, for
    /// one that hides, what it would keep if it stayed.
    pub(in crate::config) const fn band(self) -> f32 {
        match self {
            DockRoom::SpreadsOut => self.strip(),
            DockRoom::MovesAside | DockRoom::Stays | DockRoom::AlwaysHides => DockRoom::Stays.strip(),
        }
    }

    /// Whether the dock leaves the screen at times, keeping no strip.
    pub fn hides(self) -> bool {
        self.strip() == 0.0
    }
}

/// What one file says under `[dock]`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DockLayer {
    pub start: Option<DockStart>,
    pub magnification: Option<bool>,
    pub room: Option<DockRoom>,
    pub shelf: Option<bool>,
    pub app_menus: Option<bool>,
    pub step_hotkey: Option<HotkeySetting>,
}

/// The `[dock]` keys as they apply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveDock {
    pub start: DockStart,
    pub magnification: bool,
    pub room: DockRoom,
    /// Whether the main screen's top bar carries the file shelf.
    pub shelf: bool,
    /// Whether a top bar shows the menus of the app in front after its name.
    pub app_menus: bool,
    pub step_hotkey: HotkeySetting,
}

impl EffectiveDock {
    pub const DEFAULT: EffectiveDock = EffectiveDock {
        start: DockStart::Dock,
        magnification: true,
        room: DockRoom::MovesAside,
        shelf: false,
        app_menus: false,
        step_hotkey: STEP_HOTKEY,
    };

    /// `config.ini`'s keys over `settings.ini`'s over the defaults.
    pub(in crate::config) fn layered(config: &DockLayer, settings: &DockLayer) -> EffectiveDock {
        EffectiveDock {
            start: config.start.or(settings.start).unwrap_or(Self::DEFAULT.start),
            magnification: config.magnification.or(settings.magnification).unwrap_or(Self::DEFAULT.magnification),
            room: config.room.or(settings.room).unwrap_or(Self::DEFAULT.room),
            shelf: config.shelf.or(settings.shelf).unwrap_or(Self::DEFAULT.shelf),
            app_menus: config.app_menus.or(settings.app_menus).unwrap_or(Self::DEFAULT.app_menus),
            step_hotkey: config.step_hotkey.or(settings.step_hotkey).unwrap_or(Self::DEFAULT.step_hotkey),
        }
    }
}

// ###########
// # Section #
// ###########

/// Read the `[dock]` section into a layer, reporting unknown keys and invalid
/// values.
pub(in crate::config) fn read_dock_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut LookLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let known = [KEY_DOCK_START, KEY_MAGNIFICATION, KEY_DOCK_ROOM, KEY_SHELF, KEY_APP_MENUS, KEY_STEP_HOTKEY];
    report_unknown_keys(section, &known, diagnostics);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or dock",
        LayerSource::SettingsFile => "dock",
    };
    layer.dock.start = read_value(section, KEY_DOCK_START, DockStart::parse, fallback, diagnostics).map(|(start, _)| start);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or on",
        LayerSource::SettingsFile => "on",
    };
    layer.dock.magnification =
        read_value(section, KEY_MAGNIFICATION, parse_bool, fallback, diagnostics).map(|(on, _)| on);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or moves_aside",
        LayerSource::SettingsFile => "moves_aside",
    };
    layer.dock.room = read_value(section, KEY_DOCK_ROOM, DockRoom::parse, fallback, diagnostics).map(|(room, _)| room);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or off",
        LayerSource::SettingsFile => "off",
    };
    layer.dock.shelf = read_value(section, KEY_SHELF, parse_bool, fallback, diagnostics).map(|(on, _)| on);
    layer.dock.app_menus = read_value(section, KEY_APP_MENUS, parse_bool, fallback, diagnostics).map(|(on, _)| on);
    let fallback = match source {
        LayerSource::ConfigFile => "settings.ini or ctrl+alt+space",
        LayerSource::SettingsFile => "ctrl+alt+space",
    };
    layer.dock.step_hotkey =
        read_value(section, KEY_STEP_HOTKEY, HotkeySetting::parse, fallback, diagnostics).map(|(hotkey, _)| hotkey);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DockRoom, DockStart, EffectiveDock, STEP_HOTKEY};
    use crate::config::{ConfigFile, Edit, HotkeySetting, ScreenFacts, SettingKey, reload_config_file, resolve, store_from_text};

    fn resolved(settings: &str, config: &str) -> (EffectiveDock, bool) {
        let store = store_from_text(settings);
        let config: ConfigFile = reload_config_file(Some(config.as_bytes())).expect("the file reads");
        let screen = [ScreenFacts { device_name: r"\\.\DISPLAY1", is_main: true, is_primary: true, bar: None }];
        let settings = resolve(store.look(), &config, &screen, crate::config::ThemeRules::UNCHECKED).settings;
        (settings.dock, settings.is_locked(SettingKey::DockStart))
    }

    #[test]
    fn the_dock_keys_layer_over_their_defaults_and_config_ini_locks_them() {
        assert_eq!(resolved("", "").0, EffectiveDock::DEFAULT);
        let (dock, locked) = resolved("[dock]\nstart = Corner\nmagnification = off\n", "");
        assert_eq!((dock.start, dock.magnification, locked), (DockStart::Corner, false, false));
        let (dock, locked) = resolved("[dock]\nstart = corner\n", "[dock]\nstart = dock\n");
        assert_eq!((dock.start, locked), (DockStart::Dock, true));
    }

    #[test]
    fn an_unknown_value_falls_back_to_the_next_layer() {
        let (dock, locked) = resolved("[dock]\nstart = middle\nmagnification = big\n", "");
        assert_eq!((dock, locked), (EffectiveDock::DEFAULT, false));
        assert_eq!(resolved("[dock]\nstart = corner\n", "[dock]\nstart = left\n").0.start, DockStart::Corner);
    }

    #[test]
    fn making_room_layers_locks_and_reads_only_the_ways_a_dock_can_do() {
        for (token, room) in [
            ("moves_aside", DockRoom::MovesAside),
            ("spreads_out", DockRoom::SpreadsOut),
            ("stays", DockRoom::Stays),
            ("always_hides", DockRoom::AlwaysHides),
        ] {
            assert_eq!(resolved(&format!("[dock]\nroom = {token}\n"), "").0.room, room);
            assert_eq!(resolved("[dock]\nroom = stays\n", &format!("[dock]\nroom = {token}\n")).0.room, room, "config.ini wins");
            assert_eq!(room.token(), token);
        }
        for unread in ["spreads", "hide", ""] {
            assert_eq!(resolved(&format!("[dock]\nroom = {unread}\n"), "").0.room, DockRoom::MovesAside, "{unread}");
        }
        let config = reload_config_file(Some(b"[dock]\nroom = stays\n")).expect("the file reads");
        let screen = [ScreenFacts { device_name: r"\\.\DISPLAY1", is_main: true, is_primary: true, bar: None }];
        let settings = resolve(store_from_text("").look(), &config, &screen, crate::config::ThemeRules::UNCHECKED).settings;
        assert!(settings.is_locked(SettingKey::DockRoom) && !settings.is_locked(SettingKey::DockStart));
    }

    #[test]
    fn each_way_keeps_one_strip_whatever_the_dock_does() {
        let rooms = [DockRoom::MovesAside, DockRoom::SpreadsOut, DockRoom::Stays, DockRoom::AlwaysHides];
        assert_eq!(rooms.map(DockRoom::strip), [0.0, 71.0, 88.0, 0.0]);
        assert_eq!(rooms.map(DockRoom::band), [88.0, 71.0, 88.0, 88.0]);
        assert!(DockRoom::MovesAside.hides() && DockRoom::AlwaysHides.hides());
        assert!(!DockRoom::SpreadsOut.hides() && !DockRoom::Stays.hides());
    }

    #[test]
    fn the_shelf_is_off_until_a_file_turns_it_on() {
        assert!(!resolved("", "").0.shelf && !resolved("[dock]\nshelf = maybe\n", "").0.shelf);
        assert!(resolved("[dock]\nshelf = on\n", "").0.shelf);
        assert!(!resolved("[dock]\nshelf = on\n", "[dock]\nshelf = off\n").0.shelf, "config.ini wins");
    }

    #[test]
    fn the_app_s_menus_are_off_until_a_file_turns_them_on() {
        assert!(!resolved("", "").0.app_menus && !resolved("[dock]\napp_menus = maybe\n", "").0.app_menus);
        assert!(resolved("[dock]\napp_menus = on\n", "").0.app_menus);
        assert!(!resolved("[dock]\napp_menus = on\n", "[dock]\napp_menus = off\n").0.app_menus, "config.ini wins");
    }

    #[test]
    fn the_step_shortcut_has_a_chord_until_a_file_gives_another_or_none() {
        assert_eq!(resolved("", "").0.step_hotkey, STEP_HOTKEY);
        assert_eq!(STEP_HOTKEY.canonical_text(), "ctrl+alt+space");
        for off in ["off", "none"] {
            assert_eq!(resolved(&format!("[dock]\nstep_hotkey = {off}\n"), "").0.step_hotkey, HotkeySetting::Off, "{off}");
        }
        let other = HotkeySetting::parse("ctrl+shift+d").expect("reads");
        assert_eq!(resolved("[dock]\nstep_hotkey = off\n", "[dock]\nstep_hotkey = ctrl+shift+d\n").0.step_hotkey, other, "config.ini wins");
        assert_eq!(resolved("[dock]\nstep_hotkey = win+d\n", "").0.step_hotkey, STEP_HOTKEY, "a chord that does not read");
    }

    #[test]
    fn the_edits_write_the_section_and_read_back() {
        for edit in [
            Edit::DockStart(DockStart::Corner),
            Edit::Magnification(false),
            Edit::DockRoom(DockRoom::AlwaysHides),
            Edit::Shelf(true),
            Edit::AppMenus(true),
            Edit::StepHotkey(HotkeySetting::Off),
        ] {
            let key = edit.key();
            let store = store_from_text("").with_operations(&edit.operations()).expect("applies").0;
            assert!(store.line_texts().iter().any(|line| *line == "[dock]"), "{key:?}");
            let layer = store.look().dock;
            let read = layer.start == Some(DockStart::Corner)
                || layer.magnification == Some(false)
                || layer.room == Some(DockRoom::AlwaysHides)
                || layer.shelf == Some(true)
                || layer.app_menus == Some(true)
                || layer.step_hotkey == Some(HotkeySetting::Off);
            assert!(read, "{key:?}");
        }
    }
}
