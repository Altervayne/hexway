//! The `[window_list]` keys: where Start and the windows sit on a top or
//! bottom bar, how window buttons show, whether they group by app, whether
//! pinned apps show, which windows a bar lists, how a Wide bar's tree
//! expands, and how previews show. Both files read them through here. They
//! are behaviour, not look, so no preset sets them.

// -- Crate Imports --
use super::window_list_vocabulary::{BarAlignment, WindowButtons, WindowExpand, WindowGrouping, WindowScope};
use crate::config::diagnostic::Diagnostic;
use crate::config::ini::IniSection;
use crate::config::look::LayerSource;
use crate::config::values::{
    clamp_reported, parse_bool, parse_milliseconds, read_value, report_unknown_keys,
};

pub(in crate::config) const SECTION_WINDOW_LIST: &str = "window_list";
/// Also a bar record's and a monitor section's own key.
pub(in crate::config) const KEY_ALIGNMENT: &str = "alignment";
pub(in crate::config) const KEY_BUTTONS: &str = "buttons";
pub(in crate::config) const KEY_GROUPING: &str = "grouping";
pub(in crate::config) const KEY_SHOW_PINS: &str = "show_pins";
pub(in crate::config) const KEY_SCOPE: &str = "scope";
pub(in crate::config) const KEY_EXPAND_WINDOWS: &str = "expand_windows";
pub(in crate::config) const KEY_PREVIEWS: &str = "previews";
pub(in crate::config) const KEY_PREVIEW_DELAY: &str = "preview_delay_ms";
pub(in crate::config) const KEY_MINIMIZED_PREVIEWS: &str = "minimized_previews";
/// A monitor section's own scope, in `config.ini` only.
pub(in crate::config) const KEY_WINDOW_SCOPE: &str = "window_scope";

const WINDOW_LIST_KEYS: &[&str] = &[
    KEY_ALIGNMENT,
    KEY_BUTTONS,
    KEY_GROUPING,
    KEY_SHOW_PINS,
    KEY_SCOPE,
    KEY_EXPAND_WINDOWS,
    KEY_PREVIEWS,
    KEY_PREVIEW_DELAY,
    KEY_MINIMIZED_PREVIEWS,
];

/// The hover preview delay's range, in milliseconds.
const MINIMUM_PREVIEW_DELAY: u64 = 100;
const MAXIMUM_PREVIEW_DELAY: u64 = 2000;

// #########
// # Layer #
// #########

/// What one file says about the window list. An absent or invalid key leaves
/// its field `None`, and the resolver takes the next layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WindowListLayer {
    pub alignment: Option<BarAlignment>,
    pub buttons: Option<WindowButtons>,
    pub grouping: Option<WindowGrouping>,
    pub show_pins: Option<bool>,
    pub scope: Option<WindowScope>,
    pub expand_windows: Option<WindowExpand>,
    pub previews: Option<bool>,
    /// In milliseconds, clamped as read.
    pub preview_delay: Option<u64>,
    pub minimized_previews: Option<bool>,
}

/// The window list every bar runs on when no file says otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EffectiveWindowList {
    /// Where a top or bottom bar without its own value puts Start and the
    /// windows.
    pub alignment: BarAlignment,
    pub buttons: WindowButtons,
    pub grouping: WindowGrouping,
    pub show_pins: bool,
    pub scope: WindowScope,
    pub expand_windows: WindowExpand,
    /// Whether resting on a button shows its windows' previews, and after
    /// how long, in milliseconds. Turning previews off keeps the delay.
    pub previews: bool,
    pub preview_delay: u64,
    /// Whether a minimized window's preview, on a card or in a hive card's
    /// zone, shows the image Windows keeps of it rather than its icon.
    pub minimized_previews: bool,
}

impl EffectiveWindowList {
    pub const DEFAULT: EffectiveWindowList = EffectiveWindowList {
        alignment: BarAlignment::Left,
        buttons: WindowButtons::Icons,
        grouping: WindowGrouping::App,
        show_pins: true,
        scope: WindowScope::ThisScreen,
        expand_windows: WindowExpand::ActiveApp,
        previews: true,
        preview_delay: 400,
        minimized_previews: true,
    };

    /// `config.ini` over `settings.ini` over the defaults, key by key.
    pub(in crate::config) fn layered(
        config: &WindowListLayer,
        settings: &WindowListLayer,
    ) -> EffectiveWindowList {
        let default = EffectiveWindowList::DEFAULT;
        EffectiveWindowList {
            alignment: config.alignment.or(settings.alignment).unwrap_or(default.alignment),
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
            previews: config
                .previews
                .or(settings.previews)
                .unwrap_or(default.previews),
            preview_delay: config
                .preview_delay
                .or(settings.preview_delay)
                .unwrap_or(default.preview_delay),
            minimized_previews: config
                .minimized_previews
                .or(settings.minimized_previews)
                .unwrap_or(default.minimized_previews),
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
    layer.alignment = read_value(section, KEY_ALIGNMENT, BarAlignment::parse, fallback("left"), diagnostics)
        .map(|(value, _)| value);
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
    layer.previews = read_value(
        section,
        KEY_PREVIEWS,
        parse_bool,
        fallback("on"),
        diagnostics,
    )
    .map(|(value, _)| value);
    layer.preview_delay = read_value(
        section,
        KEY_PREVIEW_DELAY,
        parse_milliseconds,
        fallback("400"),
        diagnostics,
    )
    .map(|(value, entry)| {
        clamp_reported(
            section,
            entry,
            value,
            MINIMUM_PREVIEW_DELAY,
            MAXIMUM_PREVIEW_DELAY,
            diagnostics,
        )
    });
    layer.minimized_previews = read_value(
        section,
        KEY_MINIMIZED_PREVIEWS,
        parse_bool,
        fallback("on"),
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

    #[test]
    fn the_alignment_reads_both_spellings_and_stays_left_by_default() {
        use super::BarAlignment;
        let unset = WindowListLayer::default();
        assert_eq!(EffectiveWindowList::layered(&unset, &unset).alignment, BarAlignment::Left);
        for written in ["centred", "Centered", "centre", "center"] {
            let layer = store_from_text(&format!("[window_list]\nalignment = {written}\n")).look().window_list;
            assert_eq!(layer.alignment, Some(BarAlignment::Centred), "{written}");
        }
        assert_eq!(BarAlignment::Centred.token(), "center", "the spelling every build reads");
        let unread = store_from_text("[window_list]\nalignment = middle\n").look().window_list;
        assert_eq!(unread.alignment, None);
    }

    #[test]
    fn minimized_previews_are_on_unless_a_file_turns_them_off() {
        let unset = WindowListLayer::default();
        assert!(EffectiveWindowList::layered(&unset, &unset).minimized_previews);
        let off = store_from_text("[window_list]\nminimized_previews = off\n").look().window_list;
        assert_eq!(off.minimized_previews, Some(false));
        let effective = EffectiveWindowList::layered(&WindowListLayer::default(), &off);
        assert!(!effective.minimized_previews);
        let config = WindowListLayer { minimized_previews: Some(true), ..WindowListLayer::default() };
        assert!(EffectiveWindowList::layered(&config, &off).minimized_previews, "config.ini wins");
        let unread = store_from_text("[window_list]\nminimized_previews = sometimes\n").look().window_list;
        assert_eq!(unread.minimized_previews, None, "an invalid value leaves the default");
    }
}
