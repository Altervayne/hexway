//! The `[window_list]` keys: how window buttons show, whether they group by
//! app, whether pinned apps show, which windows a bar lists, and how a Wide
//! bar's tree expands. Both files read them through here. They are behaviour,
//! not look, so no preset sets them.

// -- Crate Imports --
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::{LayerSource, parse_token};
use crate::config::values::{parse_bool, read_value, report_unknown_keys};

pub(in crate::config) const SECTION_WINDOW_LIST: &str = "window_list";
pub(in crate::config) const KEY_BUTTONS: &str = "buttons";
pub(in crate::config) const KEY_GROUPING: &str = "grouping";
pub(in crate::config) const KEY_SHOW_PINS: &str = "show_pins";
pub(in crate::config) const KEY_SCOPE: &str = "scope";
pub(in crate::config) const KEY_EXPAND_WINDOWS: &str = "expand_windows";
/// A monitor section's own scope, in `config.ini` only.
pub(in crate::config) const KEY_WINDOW_SCOPE: &str = "window_scope";

const WINDOW_LIST_KEYS: &[&str] = &[
    KEY_BUTTONS,
    KEY_GROUPING,
    KEY_SHOW_PINS,
    KEY_SCOPE,
    KEY_EXPAND_WINDOWS,
];

// ##############
// # Vocabulary #
// ##############

/// How a window button shows on a horizontal bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowButtons {
    Icons,
    Labels,
    /// Labels while they fit at their narrowest, else icons.
    Adaptive,
}

impl WindowButtons {
    const TOKENS: [(WindowButtons, &'static str); 3] = [
        (WindowButtons::Icons, "icons"),
        (WindowButtons::Labels, "labels"),
        (WindowButtons::Adaptive, "adaptive"),
    ];

    fn parse(raw_value: &str) -> Result<WindowButtons, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "icons, labels, or adaptive")
    }
}

/// Whether an app's windows share one button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowGrouping {
    App,
    Window,
}

impl WindowGrouping {
    const TOKENS: [(WindowGrouping, &'static str); 2] = [
        (WindowGrouping::App, "app"),
        (WindowGrouping::Window, "window"),
    ];

    fn parse(raw_value: &str) -> Result<WindowGrouping, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "app or window")
    }
}

/// Which windows a bar lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowScope {
    /// The windows on the bar's own screen.
    ThisScreen,
    AllScreens,
    /// The bar's own screen's windows, and the main screen's on every bar.
    MainAndThis,
}

impl WindowScope {
    const TOKENS: [(WindowScope, &'static str); 3] = [
        (WindowScope::ThisScreen, "this_screen"),
        (WindowScope::AllScreens, "all_screens"),
        (WindowScope::MainAndThis, "main_and_this"),
    ];

    pub(in crate::config) fn parse(raw_value: &str) -> Result<WindowScope, &'static str> {
        parse_token(
            raw_value,
            &Self::TOKENS,
            "this_screen, all_screens, or main_and_this",
        )
    }
}

/// When a Wide bar shows an app's windows under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowExpand {
    Always,
    ActiveApp,
    Never,
}

impl WindowExpand {
    const TOKENS: [(WindowExpand, &'static str); 3] = [
        (WindowExpand::Always, "always"),
        (WindowExpand::ActiveApp, "active_app"),
        (WindowExpand::Never, "never"),
    ];

    fn parse(raw_value: &str) -> Result<WindowExpand, &'static str> {
        parse_token(raw_value, &Self::TOKENS, "always, active_app, or never")
    }
}

// #########
// # Layer #
// #########

/// What one file says about the window list. An absent or invalid key leaves
/// its field `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowListLayer {
    pub buttons: Option<WindowButtons>,
    pub grouping: Option<WindowGrouping>,
    pub show_pins: Option<bool>,
    pub scope: Option<WindowScope>,
    pub expand_windows: Option<WindowExpand>,
}

/// The window list every bar runs on when no file says otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveWindowList {
    pub buttons: WindowButtons,
    pub grouping: WindowGrouping,
    pub show_pins: bool,
    pub scope: WindowScope,
    pub expand_windows: WindowExpand,
}

impl EffectiveWindowList {
    pub const DEFAULT: EffectiveWindowList = EffectiveWindowList {
        buttons: WindowButtons::Icons,
        grouping: WindowGrouping::App,
        show_pins: true,
        scope: WindowScope::ThisScreen,
        expand_windows: WindowExpand::ActiveApp,
    };

    /// `config.ini` over `settings.ini` over the defaults, key by key.
    pub(in crate::config) fn layered(
        config: &WindowListLayer,
        settings: &WindowListLayer,
    ) -> EffectiveWindowList {
        let default = EffectiveWindowList::DEFAULT;
        EffectiveWindowList {
            buttons: config
                .buttons
                .or(settings.buttons)
                .unwrap_or(default.buttons),
            grouping: config
                .grouping
                .or(settings.grouping)
                .unwrap_or(default.grouping),
            show_pins: config
                .show_pins
                .or(settings.show_pins)
                .unwrap_or(default.show_pins),
            scope: config.scope.or(settings.scope).unwrap_or(default.scope),
            expand_windows: config
                .expand_windows
                .or(settings.expand_windows)
                .unwrap_or(default.expand_windows),
        }
    }
}

/// Read the `[window_list]` section into a layer, reporting unknown keys and
/// invalid values.
pub(in crate::config) fn read_window_list_section(
    section: &IniSection,
    source: LayerSource,
    layer: &mut WindowListLayer,
    diagnostics: &mut Vec<Diagnostic>,
) {
    report_unknown_keys(section, WINDOW_LIST_KEYS, diagnostics);
    let fallback = |default: &str| match source {
        LayerSource::ConfigFile => format!("settings.ini or {default}"),
        LayerSource::SettingsFile => default.to_owned(),
    };
    layer.buttons = read_value(
        section,
        KEY_BUTTONS,
        WindowButtons::parse,
        fallback("icons"),
        diagnostics,
    )
    .map(|(value, _)| value);
    layer.grouping = read_value(
        section,
        KEY_GROUPING,
        WindowGrouping::parse,
        fallback("app"),
        diagnostics,
    )
    .map(|(value, _)| value);
    layer.show_pins = read_value(
        section,
        KEY_SHOW_PINS,
        parse_bool,
        fallback("on"),
        diagnostics,
    )
    .map(|(value, _)| value);
    layer.scope = read_value(
        section,
        KEY_SCOPE,
        WindowScope::parse,
        fallback("this_screen"),
        diagnostics,
    )
    .map(|(value, _)| value);
    layer.expand_windows = read_value(
        section,
        KEY_EXPAND_WINDOWS,
        WindowExpand::parse,
        fallback("active_app"),
        diagnostics,
    )
    .map(|(value, _)| value);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EffectiveWindowList, WindowButtons, WindowListLayer, WindowScope};
    use crate::config::store_from_text;

    #[test]
    fn the_keys_read_ignoring_case_and_an_invalid_value_leaves_the_default() {
        let store = store_from_text(
            "[Window_List]\nbuttons = Adaptive\nscope = all_screens\nshow_pins = no\n\
             grouping = sideways\n",
        );
        let layer = store.look().window_list;
        assert_eq!(layer.buttons, Some(WindowButtons::Adaptive));
        assert_eq!(layer.scope, Some(WindowScope::AllScreens));
        assert_eq!(layer.show_pins, Some(false));
        assert_eq!(layer.grouping, None);
    }

    #[test]
    fn config_wins_key_by_key_over_settings_over_the_defaults() {
        let config = WindowListLayer {
            buttons: Some(WindowButtons::Labels),
            ..WindowListLayer::default()
        };
        let settings = WindowListLayer {
            buttons: Some(WindowButtons::Adaptive),
            scope: Some(WindowScope::MainAndThis),
            ..WindowListLayer::default()
        };
        let effective = EffectiveWindowList::layered(&config, &settings);
        assert_eq!(effective.buttons, WindowButtons::Labels);
        assert_eq!(effective.scope, WindowScope::MainAndThis);
        assert!(effective.show_pins);
    }
}
