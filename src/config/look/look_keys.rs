//! The look key table: every `[look]` and `[colors]` key, defined once, and the
//! layer both files are read into (see `look_readers`), so `config.ini` and
//! `settings.ini` can never disagree on a key's spelling, type, or range.

// -- Crate Imports --
use super::region_keys::LanguageSetting;
use super::accent::AccentSeed;
use super::details::Details;
use super::dock_keys::DockLayer;
use super::glass_keys::{GlassLayer, KEY_LENS_COLOUR, KEY_MATERIAL, KEY_STYLE};
use super::vocabulary::{BarForm, BarStyle, BarWidth, LookPreset, MotionSetting};
use super::colors::{ColourSeeds, KEY_OBJECT_COLORS, KEY_SURFACES, KEY_TEXT};
use super::light_colors::{ColourMode, KEY_LIGHT_SURFACES, KEY_LIGHT_TEXT, KEY_MODE};
use super::setting_key::SettingKey;
use super::user_preset::UserPreset;
use super::start_button::{KEY_START_BUTTON, KEY_START_BUTTON_FOCUS, KEY_START_BUTTON_ICON, KEY_START_BUTTON_SEARCH};
use super::start_button::{KEY_START_BUTTON_UNDERLINE, KEY_START_BUTTON_ZOOM, StartButtonLayer};
use super::side_items::{PanelSide, SideItem};
use crate::config::hives::HivesLayer;
use crate::config::screens::{HotkeyScreen, NewScreens};
use crate::config::{start::HotkeySetting, windows::WindowListLayer};
use crate::config::status::{CalendarLayer, MediaLayer, PersonalityLayer, QuickSettingsLayer, QuietLayer, WorldClockLayer};

// ########
// # Keys #
// ########

pub(in crate::config) const SECTION_LOOK: &str = "look";
pub(in crate::config) const SECTION_COLORS: &str = "colors";

pub(in crate::config) const KEY_PRESET: &str = "preset";
pub(in crate::config) const KEY_FORM: &str = "form";
pub(in crate::config) const KEY_BAR_STYLE: &str = "bar_style";
pub(in crate::config) const KEY_DETAILS: &str = "details";
pub(in crate::config) const KEY_THICKNESS: &str = "thickness";
pub(in crate::config) const KEY_WIDTH: &str = "width";
pub(in crate::config) const KEY_ACCENT: &str = "accent";
pub(in crate::config) const KEY_START_STYLE: &str = "start_style";
pub(in crate::config) const KEY_MOTION: &str = "motion";
pub(in crate::config) const KEY_SHOW_DESKTOP_BUTTON: &str = "show_desktop_button";

pub(in crate::config) const SECTION_START: &str = "start";
pub(in crate::config) const KEY_HOTKEY: &str = "hotkey";
pub(in crate::config) const KEY_LOCK_LAYOUT: &str = "lock_layout";
pub(in crate::config) const KEY_BAND: &str = "band";
pub(in crate::config) const KEY_SIDE: &str = "side";
pub(in crate::config) const KEY_SIDE_ITEMS: &str = "side_items";
pub(in crate::config) const KEY_TERMINAL: &str = "terminal";

pub(in crate::config) const LOOK_KEYS: &[&str] = &[
    KEY_PRESET,
    KEY_FORM,
    KEY_BAR_STYLE,
    KEY_STYLE,
    KEY_MATERIAL,
    KEY_LENS_COLOUR,
    KEY_DETAILS,
    KEY_THICKNESS,
    KEY_WIDTH,
    KEY_START_STYLE,
    KEY_MOTION,
    KEY_SHOW_DESKTOP_BUTTON,
    KEY_START_BUTTON,
    KEY_START_BUTTON_ICON,
    KEY_START_BUTTON_FOCUS,
    KEY_START_BUTTON_ZOOM,
    KEY_START_BUTTON_UNDERLINE,
    KEY_START_BUTTON_SEARCH,
];
pub(in crate::config) const COLORS_KEYS: &[&str] = &[
    KEY_MODE,
    KEY_ACCENT,
    KEY_SURFACES,
    KEY_TEXT,
    KEY_LIGHT_SURFACES,
    KEY_LIGHT_TEXT,
    KEY_OBJECT_COLORS,
];

// ##############
// # Look layer #
// ##############

/// A custom or curated accent with the line it was read from, so a refusal by
/// the renderer's guard can cite it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccentSetting {
    pub seed: AccentSeed,
    pub line_number: usize,
}

/// What one file says about the look. Every key is optional: an absent or invalid key leaves its field `None`, and
/// the resolver takes the next layer. The thickness is kept as written; only the resolver clamps it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LookLayer {
    pub preset: Option<LookPreset>,
    pub form: Option<BarForm>,
    pub bar_style: Option<BarStyle>,
    pub glass: GlassLayer,
    pub details: Option<Details>,
    pub thickness_logical_pixels: Option<f32>,
    pub width: Option<BarWidth>,
    pub accent: Option<AccentSetting>,
    /// The look of Start, independent of the bar's.
    pub start_style: Option<BarStyle>,
    pub start_hotkey: Option<HotkeySetting>,
    /// The screen the hotkey opens Start on.
    pub start_hotkey_screen: Option<HotkeyScreen>,
    /// Whether drags outside edit mode do nothing.
    pub start_lock_layout: Option<bool>,
    /// The side of Start its side panel runs down, and what the panel holds
    /// (read from the retired `band` where `side_items` is not written).
    pub start_side: Option<PanelSide>,
    pub start_side_items: Option<Vec<SideItem>>,
    /// The shell Terminal opens.
    pub start_terminal: Option<crate::config::start::TerminalChoice>,
    pub window_list: WindowListLayer,
    pub dock: DockLayer,
    pub ring: crate::config::ring::RingLayer,
    pub hives: HivesLayer,
    /// The calendar files, which stay on this PC.
    pub calendar: CalendarLayer,
    /// The places the world clocks show.
    pub world_clocks: WorldClockLayer,
    /// The cluster's icons, the volume's gestures and mixer, the network's name, the Bluetooth guard.
    pub quick_settings: QuickSettingsLayer,
    /// The bar's media controls.
    pub media: MediaLayer,
    /// The living logo, the calm on energy saver and the startup reveal.
    pub personality: PersonalityLayer,
    /// Quiet mode while presenting, and its shortcut.
    pub quiet: QuietLayer,
    /// The shortcut to the tray's keyboard panel.
    pub tray: crate::config::tray::TrayLayer,
    /// The shortcut that opens the modules' history.
    pub history: crate::config::history_hotkey::HistoryLayer,
    pub updates: crate::config::update::UpdatesLayer,
    /// The apps that keep the Windows key while they are in front.
    pub keys: crate::config::keys::KeysLayer,
    /// The name and picture Start shows for the person.
    pub account: crate::config::account::AccountLayer,
    /// How much Hexway animates.
    pub motion: Option<MotionSetting>,
    /// The ground drawn on; only the two files set it, never a preset.
    pub colour_mode: Option<ColourMode>,
    /// Whether the clock shows seconds.
    pub clock_seconds: Option<bool>,
    /// Whether the bar's far corner is the Show desktop button.
    pub show_desktop_button: Option<bool>,
    /// How often the system status is sampled, in milliseconds, clamped.
    pub sample_interval: Option<u64>,
    /// The language Hexway shows.
    pub language: Option<LanguageSetting>,
    /// What a screen with no setup of its own gets.
    pub new_screens: Option<NewScreens>,
    /// The Start button's own look.
    pub start_button: StartButtonLayer,
    /// The surfaces, text and object colour seeds.
    pub colour_seeds: ColourSeeds,
    /// The id of the person's preset `[look] preset` chooses; `preset` is then unset.
    pub user_preset: Option<String>,
    /// The person's presets: only `settings.ini` holds them.
    pub user_presets: Vec<UserPreset>,
}

impl LookLayer {
    /// Whether this layer sets a key with a valid value.
    pub fn sets(&self, key: SettingKey) -> bool {
        match key {
            SettingKey::Preset => self.preset.is_some() || self.user_preset.is_some(),
            SettingKey::Form => self.form.is_some(),
            SettingKey::BarStyle => self.bar_style.is_some(),
            SettingKey::Style => self.glass.style.is_some(),
            SettingKey::Material => self.glass.material.is_some(),
            SettingKey::LensColour => self.glass.lens_colour.is_some(),
            SettingKey::Details => self.details.is_some(),
            SettingKey::Thickness => self.thickness_logical_pixels.is_some(),
            SettingKey::Width => self.width.is_some(),
            SettingKey::Accent => self.accent.is_some(),
            SettingKey::StartStyle => self.start_style.is_some(),
            SettingKey::StartHotkey => self.start_hotkey.is_some(),
            SettingKey::StartLockLayout => self.start_lock_layout.is_some(),
            SettingKey::StartSide => self.start_side.is_some(),
            SettingKey::StartSideItems => self.start_side_items.is_some(),
            SettingKey::StartTerminal => self.start_terminal.is_some(),
            SettingKey::DockStart => self.dock.start.is_some(),
            SettingKey::Magnification => self.dock.magnification.is_some(),
            SettingKey::DockRoom => self.dock.room.is_some(),
            SettingKey::Shelf => self.dock.shelf.is_some(),
            SettingKey::AppMenus => self.dock.app_menus.is_some(),
            SettingKey::StepHotkey => self.dock.step_hotkey.is_some(),
            SettingKey::RingHotkey => self.ring.hotkey.is_some(),
            SettingKey::RingSideButton => self.ring.side_button.is_some(),
            SettingKey::RingMouseClick => self.ring.mouse_click.is_some(),
            SettingKey::RingShape => self.ring.shape.is_some(),
            SettingKey::RingSize => self.ring.size.is_some(),
            SettingKey::RingEditor => self.ring.editor.is_some(),
            SettingKey::WindowAlignment => self.window_list.alignment.is_some(),
            SettingKey::WindowButtons => self.window_list.buttons.is_some(),
            SettingKey::WindowGrouping => self.window_list.grouping.is_some(),
            SettingKey::WindowShowPins => self.window_list.show_pins.is_some(),
            SettingKey::WindowScope => self.window_list.scope.is_some(),
            SettingKey::WindowExpand => self.window_list.expand_windows.is_some(),
            SettingKey::HiveDefaultMode => self.hives.default_mode.is_some(),
            SettingKey::HiveMemberTabs => self.hives.member_tabs.is_some(),
            SettingKey::HiveOutlines => self.hives.outlines.is_some(),
            SettingKey::HivePutBackHotkey => self.hives.put_back_hotkey.is_some(),
            SettingKey::CalendarFile(slot) => {
                self.calendar.files.get(usize::from(slot)).is_some_and(Option::is_some)
            }
            SettingKey::CalendarNextEvent => self.calendar.next_event.is_some(),
            SettingKey::CalendarAgenda => self.calendar.agenda.is_some(),
            SettingKey::QuickWheel => self.quick_settings.wheel.is_some(),
            SettingKey::QuickMiddleClick => self.quick_settings.middle_click.is_some(),
            SettingKey::QuickMixer => self.quick_settings.mixer.is_some(),
            SettingKey::QuickIcons => self.quick_settings.icons.is_some(),
            SettingKey::QuickNetworkName => self.quick_settings.network_name.is_some(),
            SettingKey::QuickBluetoothGuard => self.quick_settings.bluetooth_guard.is_some(),
            SettingKey::QuickIndicatorApps => self.quick_settings.indicator_apps.is_some(),
            SettingKey::QuietPresenting => self.quiet.presenting.is_some(),
            SettingKey::QuietHotkey => self.quiet.hotkey.is_some(),
            SettingKey::TrayHotkey => self.tray.hotkey.is_some(),
            SettingKey::HistoryHotkey => self.history.hotkey.is_some(),
            SettingKey::LookForUpdates => self.updates.check.is_some(),
            SettingKey::LeaveWinKeyTo => self.keys.leave_win_key_to.is_some(),
            SettingKey::AccountAlias => {
                matches!(self.account.alias, Some(crate::config::account::Held::Usable(_)))
            }
            SettingKey::AccountPicture => {
                matches!(self.account.picture, Some(crate::config::account::Held::Usable(_)))
            }
            SettingKey::AccountPictureFocus => self.account.focus.is_some(),
            SettingKey::AccountPictureZoom => self.account.zoom.is_some(),
            SettingKey::AccountLayout => self.account.layout.is_some(),
            SettingKey::AccountNotchSize => self.account.notch_size.is_some(),
            SettingKey::LivingMark => self.personality.living_mark.is_some(),
            SettingKey::CalmOnSaver => self.personality.calm_on_saver.is_some(),
            SettingKey::StartupReveal => self.personality.startup_reveal.is_some(),
            SettingKey::MediaTitles => self.media.titles.is_some(),
            SettingKey::MediaLinger => self.media.linger.is_some(),
            SettingKey::MediaHidden => self.media.hidden_apps.is_some(),
            SettingKey::MediaPlace => self.media.place.is_some(),
            SettingKey::MediaPlaceCentred => self.media.place_centred.is_some(),
            SettingKey::WorldZone(slot) => {
                self.world_clocks.zones.get(usize::from(slot)).is_some_and(Option::is_some)
            }
            SettingKey::WorldLabel(slot) => {
                self.world_clocks.labels.get(usize::from(slot)).is_some_and(Option::is_some)
            }
            SettingKey::Motion => self.motion.is_some(),
            SettingKey::WindowPreviews => self.window_list.previews.is_some(),
            SettingKey::PreviewDelay => self.window_list.preview_delay.is_some(),
            SettingKey::MinimizedPreviews => self.window_list.minimized_previews.is_some(),
            SettingKey::ClockSeconds => self.clock_seconds.is_some(),
            SettingKey::ShowDesktopButton => self.show_desktop_button.is_some(),
            SettingKey::SampleInterval => self.sample_interval.is_some(),
            SettingKey::Language => self.language.is_some(),
            SettingKey::NewScreens => self.new_screens.is_some(),
            SettingKey::HotkeyScreen => self.start_hotkey_screen.is_some(),
            SettingKey::StartButton => self.start_button.mode.is_some(),
            SettingKey::StartButtonIcon => self.start_button.icon.is_some(),
            SettingKey::StartButtonFocus => self.start_button.focus.is_some(),
            SettingKey::StartButtonZoom => self.start_button.zoom.is_some(),
            SettingKey::StartButtonUnderline => self.start_button.underline.is_some(),
            SettingKey::StartButtonSearch => self.start_button.search.is_some(),
            SettingKey::Surfaces => self.colour_seeds.surfaces.is_some(),
            SettingKey::Text => self.colour_seeds.text.is_some(),
            SettingKey::ObjectColors => self.colour_seeds.object_colors.is_some(),
            SettingKey::Mode => self.colour_mode.is_some(),
            SettingKey::LightSurfaces => self.colour_seeds.light_surfaces.is_some(),
            SettingKey::LightText => self.colour_seeds.light_text.is_some(),
        }
    }
}

/// Which file a layer is read from, for naming what applies instead of a value
/// that does not parse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::config) enum LayerSource {
    ConfigFile,
    SettingsFile,
}

impl LayerSource {
    /// What applies in place of an invalid look key.
    pub(super) fn look_fallback(self) -> &'static str {
        match self {
            LayerSource::ConfigFile => "settings.ini or the preset",
            LayerSource::SettingsFile => "the preset",
        }
    }

    /// What applies in place of an invalid preset.
    pub(super) fn preset_fallback(self) -> &'static str {
        match self {
            LayerSource::ConfigFile => "settings.ini or corridor",
            LayerSource::SettingsFile => "corridor",
        }
    }
}
