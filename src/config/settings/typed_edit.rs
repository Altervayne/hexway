//! The singleton settings as typed edits, each in its canonical text: tokens
//! lowercase, a custom accent `#RRGGBB` in upper case, a hotkey's modifiers in
//! one order, a list in table order keeping the tokens this build cannot read.
//! Every row of the settings app, and Start's Lock layout, writes through here;
//! a reset removes the key, so the next layer applies again.

// -- Crate Imports --
use super::operation::StoreOperation;
use super::reset::older_name_removal;
use crate::config::account::{AccountLayout, NotchSize};
use crate::config::hives::HiveMode;
use crate::config::ring::{MouseClick, RingEditor, RingSize, SideButton, shape_token};
use crate::config::look::{
    AccentSeed, BarForm, BarStyle, BarWidth, ColourMode, Details, DockRoom, DockStart, KEY_BAND, LanguageSetting, LightSurfaceSetting,
    LookPreset, LookStyle, HexColour, MaterialToken, MotionSetting, PanelSide, SECTION_START, SettingKey, SideItem,
    StartButtonMode, StartButtonSearch, SurfaceSetting, object_colours_text,
};
use crate::config::screens::{HotkeyScreen, NewScreens};
use crate::config::start::{HotkeySetting, TerminalChoice, TileIcon, fraction_text, icon_text};
use crate::config::status::{CentredMediaPlace, MediaLinger, MediaPlace, StatusIcons, hidden_apps_text};
use crate::config::windows::{BarAlignment, WindowButtons, WindowExpand, WindowGrouping, WindowScope};

/// One change to a singleton key, as a typed value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    /// Take this key out, so what stands under it applies again.
    Unset(SettingKey),
    Preset(LookPreset),
    Form(BarForm),
    BarStyle(BarStyle),
    StartStyle(BarStyle),
    Style(LookStyle),
    Material(MaterialToken),
    LensColour(HexColour),
    /// The details chosen, and the tokens of the value written now that this
    /// build cannot read.
    Details {
        details: Details,
        unread: Vec<String>,
    },
    /// In whole DIPs; the resolver clamps it.
    Thickness(u32),
    Width(BarWidth),
    Accent(AccentSeed),
    Motion(MotionSetting),
    /// Whether drags outside Start's edit mode do nothing.
    LockLayout(bool),
    /// The shell Terminal opens, by name.
    StartTerminal(TerminalChoice),
    /// Where a dock screen's Start sits, whether its icons grow, what it does
    /// when a window needs its place, whether its top bar has the shelf, and
    /// the shortcut that steps the keyboard through them.
    DockStart(DockStart),
    Magnification(bool),
    DockRoom(DockRoom),
    Shelf(bool),
    AppMenus(bool),
    StepHotkey(HotkeySetting),
    RingSideButton(SideButton),
    RingMouseClick(MouseClick),
    RingShape(crate::ring::Shape),
    RingSize(RingSize),
    RingEditor(RingEditor),
    /// The side Start's side panel runs down, and what it holds: every
    /// write of it takes the retired `band` out (`operations`).
    StartSide(PanelSide),
    SideItems(Vec<SideItem>),
    StartHotkey(HotkeySetting),
    WindowButtons(WindowButtons),
    WindowGrouping(WindowGrouping),
    ShowPins(bool),
    WindowExpand(WindowExpand),
    Previews(bool),
    /// In milliseconds.
    PreviewDelay(u64),
    MinimizedPreviews(bool),
    ClockSeconds(bool),
    ShowDesktopButton(bool),
    /// In milliseconds.
    SampleInterval(u64),
    HiveMode(HiveMode),
    MemberTabs(bool),
    Outlines(bool),
    PutBackHotkey(HotkeySetting),
    Language(LanguageSetting),
    NewScreens(NewScreens),
    HotkeyScreen(HotkeyScreen),
    WindowScope(WindowScope),
    Alignment(BarAlignment),
    StartButton(StartButtonMode),
    StartButtonIcon(TileIcon),
    /// Where a fill centres, in percent across and down, and how far it
    /// zooms, in percent.
    StartButtonFocus((u16, u16)),
    StartButtonZoom(u16),
    StartButtonUnderline(bool),
    StartButtonSearch(StartButtonSearch),
    Surfaces(SurfaceSetting),
    Text(HexColour),
    /// The ground drawn on, and the light ground's own surfaces and text.
    Mode(ColourMode),
    LightSurfaces(LightSurfaceSetting),
    LightText(HexColour),
    ObjectColors(Vec<HexColour>),
    /// Choose the person's preset with this id.
    UserPreset(String),
    /// A calendar file slot's path, as the person gave it.
    CalendarFile { slot: u8, path: String },
    /// Whether the bar names the next event, and whether the calendar shows
    /// the agenda.
    CalendarNextEvent(bool),
    CalendarAgenda(bool),
    /// A world clock's zone, and the name it shows in place of the zone's.
    WorldZone { slot: u8, zone: String },
    WorldLabel { slot: u8, label: String },
    QuickWheel(bool),
    QuickMiddleClick(bool),
    QuickMixer(bool),
    /// The cluster's icons, and the tokens of the value written now that
    /// this build cannot read.
    QuickIcons {
        icons: StatusIcons,
        unread: Vec<String>,
    },
    QuickNetworkName(bool),
    QuickBluetoothGuard(bool),
    MediaTitles(bool),
    MediaLinger(MediaLinger),
    /// The players kept off the bar, by app id.
    MediaHidden(Vec<String>),
    MediaPlace(MediaPlace),
    MediaPlaceCentred(CentredMediaPlace),
    LivingMark(bool),
    CalmOnSaver(bool),
    StartupReveal(bool),
    IndicatorApps(bool),
    QuietPresenting(bool),
    LookForUpdates(bool),
    QuietHotkey(HotkeySetting),
    TrayHotkey(HotkeySetting),
    HistoryHotkey(HotkeySetting),
    RingHotkey(HotkeySetting),
    /// The apps that keep the Windows key, as the key's text (`none` or the
    /// comma-separated list).
    LeaveWinKeyTo(String),
    /// The name Start shows for the person, as `normalize_alias` makes it;
    /// empty takes the key out.
    AccountAlias(String),
    /// The picture Start shows for the person, and where its crop centres
    /// and how far it zooms, in percent.
    AccountPicture(TileIcon),
    AccountPictureFocus((u16, u16)),
    AccountPictureZoom(u16),
    /// How Start's head shows the person.
    AccountLayout(AccountLayout),
    /// How large the notch's picture is.
    AccountNotchSize(NotchSize),
}

impl Edit {
    /// The edit as the store operation that makes it: an empty world clock
    /// zone or name, or alias, removes its key rather than writing it blank.
    pub fn operation(&self) -> StoreOperation {
        let key = self.key();
        let (section, name) = (key.section().to_owned(), key.name().to_owned());
        match self {
            Edit::Unset(_) => StoreOperation::RemoveKey { section, key: name },
            Edit::WorldZone { zone: text, .. }
            | Edit::WorldLabel { label: text, .. }
            | Edit::AccountAlias(text)
                if text.trim().is_empty() =>
            {
                StoreOperation::RemoveKey { section, key: name }
            }
            _ => StoreOperation::SetKey {
                section,
                key: name,
                value: self.value_text(),
            },
        }
    }

    /// The edit as every store operation it takes: a key's older name goes,
    /// and the side panel's items take the retired `band` out in the same
    /// step, so the two never disagree.
    pub fn operations(&self) -> Vec<StoreOperation> {
        let mut operations = vec![self.operation()];
        operations.extend(older_name_removal(self.key()));
        if let Edit::SideItems(_) = self {
            operations.push(StoreOperation::RemoveKey {
                section: SECTION_START.to_owned(),
                key: KEY_BAND.to_owned(),
            });
        }
        operations
    }

    /// The value as written to the file.
    pub fn value_text(&self) -> String {
        let flag = |on: bool| if on { "true" } else { "false" }.to_owned();
        match self {
            Edit::Unset(_) => String::new(),
            Edit::Preset(preset) => preset.token().to_owned(),
            Edit::Form(form) => form.token().to_owned(),
            Edit::BarStyle(style) | Edit::StartStyle(style) => style.token().to_owned(),
            Edit::Style(style) => style.token().to_owned(),
            Edit::Material(material) => material.token().to_owned(),
            Edit::Details { details, unread } => details.text(unread),
            Edit::Thickness(thickness) => thickness.to_string(),
            Edit::Width(width) => width.token().to_owned(),
            Edit::Accent(accent) => accent.canonical_text(),
            Edit::Motion(motion) => motion.token().to_owned(),
            Edit::StartTerminal(choice) => choice.token(),
            Edit::DockStart(start) => start.token().to_owned(),
            Edit::DockRoom(room) => room.token().to_owned(),
            Edit::RingSideButton(button) => button.token().to_owned(),
            Edit::RingMouseClick(click) => click.token(),
            Edit::RingShape(shape) => shape_token(*shape).to_owned(),
            Edit::RingSize(size) => size.token().to_owned(),
            Edit::RingEditor(editor) => editor.token().to_owned(),
            Edit::StartSide(side) => side.token().to_owned(),
            Edit::SideItems(items) => SideItem::list_text(items),
            Edit::StartHotkey(hotkey)
            | Edit::PutBackHotkey(hotkey)
            | Edit::QuietHotkey(hotkey)
            | Edit::TrayHotkey(hotkey)
            | Edit::StepHotkey(hotkey)
            | Edit::HistoryHotkey(hotkey)
            | Edit::RingHotkey(hotkey) => hotkey.canonical_text(),
            Edit::WindowButtons(buttons) => buttons.token().to_owned(),
            Edit::WindowGrouping(grouping) => grouping.token().to_owned(),
            Edit::WindowExpand(expand) => expand.token().to_owned(),
            Edit::PreviewDelay(milliseconds) | Edit::SampleInterval(milliseconds) => {
                milliseconds.to_string()
            }
            Edit::HiveMode(mode) => mode.token().to_owned(),
            Edit::Language(language) => language.token().to_owned(),
            Edit::NewScreens(new_screens) => new_screens.token().to_owned(),
            Edit::HotkeyScreen(screen) => screen.token().to_owned(),
            Edit::WindowScope(scope) => scope.token().to_owned(),
            Edit::Alignment(alignment) => alignment.token().to_owned(),
            Edit::MediaPlace(place) => place.token().to_owned(),
            Edit::MediaPlaceCentred(place) => place.token().to_owned(),
            Edit::AccountLayout(layout) => layout.token().to_owned(),
            Edit::AccountNotchSize(size) => size.token().to_owned(),
            Edit::StartButton(mode) => mode.token().to_owned(),
            Edit::StartButtonSearch(search) => search.token().to_owned(),
            Edit::StartButtonIcon(icon) | Edit::AccountPicture(icon) => icon_text(icon),
            Edit::StartButtonFocus((across, down)) | Edit::AccountPictureFocus((across, down)) => {
                format!("{}, {}", fraction_text(*across), fraction_text(*down))
            }
            Edit::StartButtonZoom(zoom) | Edit::AccountPictureZoom(zoom) => fraction_text(*zoom),
            Edit::Surfaces(surfaces) => surfaces.canonical_text(),
            Edit::LightSurfaces(surfaces) => surfaces.canonical_text(),
            Edit::Text(text) | Edit::LightText(text) | Edit::LensColour(text) => text.canonical_text(),
            Edit::Mode(mode) => mode.token().to_owned(),
            Edit::ObjectColors(colours) => object_colours_text(colours),
            Edit::UserPreset(id) => format!("preset.{id}"),
            Edit::MediaLinger(linger) => linger.token().to_owned(),
            Edit::MediaHidden(apps) => hidden_apps_text(apps),
            Edit::QuickIcons { icons, unread } => icons.text(unread),
            Edit::CalendarFile { path: text, .. }
            | Edit::WorldZone { zone: text, .. }
            | Edit::WorldLabel { label: text, .. }
            | Edit::LeaveWinKeyTo(text)
            | Edit::AccountAlias(text) => text.clone(),
            Edit::LockLayout(on)
            | Edit::Magnification(on)
            | Edit::Shelf(on)
            | Edit::AppMenus(on)
            | Edit::ShowPins(on)
            | Edit::Previews(on)
            | Edit::MinimizedPreviews(on)
            | Edit::ClockSeconds(on)
            | Edit::ShowDesktopButton(on)
            | Edit::MemberTabs(on)
            | Edit::Outlines(on)
            | Edit::StartButtonUnderline(on)
            | Edit::CalendarNextEvent(on)
            | Edit::CalendarAgenda(on)
            | Edit::QuickWheel(on)
            | Edit::QuickMiddleClick(on)
            | Edit::QuickMixer(on)
            | Edit::MediaTitles(on)
            | Edit::QuickNetworkName(on)
            | Edit::QuickBluetoothGuard(on)
            | Edit::LivingMark(on)
            | Edit::CalmOnSaver(on)
            | Edit::StartupReveal(on)
            | Edit::IndicatorApps(on)
            | Edit::QuietPresenting(on)
            | Edit::LookForUpdates(on) => flag(*on),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Edit, StoreOperation};
    use crate::config::look::{AccentSeed, BandEntry, Detail, Details, PanelSide, SettingKey, SideItem};
    use crate::config::start::HotkeySetting;
    use crate::config::store_from_text;

    /// The value an edit writes, read back through the store.
    fn round_trip(edit: &Edit) -> crate::config::LookLayer {
        let key = edit.key();
        let text = format!(
            "[{}]\n{} = {}\n",
            key.section(),
            key.name(),
            edit.value_text()
        );
        store_from_text(&text).look().clone()
    }

    #[test]
    fn the_colour_and_preset_edits_read_back_as_they_wrote() {
        use crate::config::look::{HexColour, SurfaceSetting};
        let colour = HexColour {
            red: 0x1A,
            green: 0x16,
            blue: 0x12,
        };
        let seeds = round_trip(&Edit::Surfaces(SurfaceSetting::Custom(colour))).colour_seeds;
        assert_eq!(seeds.surfaces, Some(SurfaceSetting::Custom(colour)));
        let seeds = round_trip(&Edit::ObjectColors(vec![colour])).colour_seeds;
        assert_eq!(seeds.object_colors, Some(vec![colour]));
        assert_eq!(Edit::ObjectColors(Vec::new()).value_text(), "none");
        let chosen = round_trip(&Edit::UserPreset("0a1b2c3d".to_owned()));
        assert_eq!(chosen.user_preset.as_deref(), Some("0a1b2c3d"));
    }

    #[test]
    fn the_mode_and_the_light_seeds_read_back_as_they_wrote() {
        use crate::config::look::{ColourMode, HexColour, LightFamilyToken, LightSurfaceSetting};
        for mode in ColourMode::ALL {
            assert_eq!(round_trip(&Edit::Mode(mode)).colour_mode, Some(mode));
        }
        assert_eq!(Edit::Mode(ColourMode::System).value_text(), "system");
        let fog = LightSurfaceSetting::Family(LightFamilyToken::Fog);
        assert_eq!(round_trip(&Edit::LightSurfaces(fog)).colour_seeds.light_surfaces, Some(fog));
        let colour = HexColour { red: 0x1F, green: 0x1B, blue: 0x16 };
        assert_eq!(round_trip(&Edit::LightText(colour)).colour_seeds.light_text, Some(colour));
        assert_eq!(Edit::LightText(colour).key(), SettingKey::LightText);
        assert_eq!(Edit::Mode(ColourMode::Light).key(), SettingKey::Mode);
    }

    #[test]
    fn every_edit_reads_back_as_the_value_it_wrote() {
        let accent = AccentSeed::Custom {
            red: 0x3C,
            green: 0xC4,
            blue: 0xD8,
        };
        assert_eq!(
            round_trip(&Edit::Accent(accent)).accent.map(|set| set.seed),
            Some(accent)
        );
        assert_eq!(
            round_trip(&Edit::Thickness(40)).thickness_logical_pixels,
            Some(40.0)
        );
        assert_eq!(
            round_trip(&Edit::ClockSeconds(true)).clock_seconds,
            Some(true)
        );
        assert_eq!(round_trip(&Edit::ShowDesktopButton(false)).show_desktop_button, Some(false));
        assert_eq!(Edit::ShowDesktopButton(false).value_text(), "false");
        assert_eq!(
            round_trip(&Edit::SampleInterval(2000)).sample_interval,
            Some(2000)
        );
        assert_eq!(
            round_trip(&Edit::PreviewDelay(700))
                .window_list
                .preview_delay,
            Some(700)
        );
        let minimized = round_trip(&Edit::MinimizedPreviews(false)).window_list;
        assert_eq!(minimized.minimized_previews, Some(false));
        assert_eq!(Edit::MinimizedPreviews(false).value_text(), "false");
        let hotkey = HotkeySetting::parse("alt+shift+k").expect("a chord");
        assert_eq!(
            round_trip(&Edit::StartHotkey(hotkey)).start_hotkey,
            Some(hotkey)
        );
        let items = vec![
            SideItem::Icons(vec![BandEntry::Builtin("hexway_settings".to_owned())]),
            SideItem::Divider,
            SideItem::Unreadable("live:clock".to_owned()),
        ];
        assert_eq!(round_trip(&Edit::SideItems(items.clone())).start_side_items, Some(items));
        assert_eq!(round_trip(&Edit::StartSide(PanelSide::Left)).start_side, Some(PanelSide::Left));
        let written = Edit::SideItems(Vec::new()).operations();
        assert!(matches!(&written[1], StoreOperation::RemoveKey { key, .. } if key == "band"), "{written:?}");
        let terminal = crate::config::TerminalChoice::Command("msys".to_owned());
        assert_eq!(round_trip(&Edit::StartTerminal(terminal.clone())).start_terminal, Some(terminal));
        let git = crate::config::TerminalChoice::GitBash;
        assert_eq!(round_trip(&Edit::StartTerminal(git.clone())).start_terminal, Some(git));
    }

    #[test]
    fn the_calendar_and_world_clock_slots_read_back_as_they_wrote() {
        let path = r"%USERPROFILE%\Calendars\work, team.ics".to_owned();
        let calendar = round_trip(&Edit::CalendarFile { slot: 2, path: path.clone() }).calendar;
        assert_eq!(calendar.files[2], Some(path));
        let zone = Edit::WorldZone { slot: 1, zone: "Asia/Tokyo".to_owned() };
        assert_eq!(round_trip(&zone).world_clocks.zones[1].as_deref(), Some("Asia/Tokyo"));
        let label = Edit::WorldLabel { slot: 0, label: "Montreal".to_owned() };
        assert_eq!(round_trip(&label).world_clocks.labels[0].as_deref(), Some("Montreal"));
        assert_eq!(label.key(), SettingKey::WorldLabel(0));
        let cleared = Edit::WorldLabel { slot: 0, label: " ".to_owned() };
        assert!(matches!(cleared.operation(), StoreOperation::RemoveKey { ref key, .. } if key == "world_label_1"));
    }

    #[test]
    fn the_alignment_and_the_media_places_read_back_as_they_wrote() {
        use crate::config::{BarAlignment, CentredMediaPlace, MediaPlace};
        assert_eq!(round_trip(&Edit::Alignment(BarAlignment::Centred)).window_list.alignment, Some(BarAlignment::Centred));
        assert_eq!(round_trip(&Edit::MediaPlace(MediaPlace::Middle)).media.place, Some(MediaPlace::Middle));
        let centred = round_trip(&Edit::MediaPlaceCentred(CentredMediaPlace::BarEnd)).media;
        assert_eq!(centred.place_centred, Some(CentredMediaPlace::BarEnd));
        assert_eq!(Edit::Alignment(BarAlignment::Left).key(), SettingKey::WindowAlignment);
    }

    #[test]
    fn a_details_edit_keeps_the_tokens_it_cannot_read() {
        let edit = Edit::Details {
            details: Details::NONE.with(Detail::HexBars),
            unread: vec!["sparkle".to_owned()],
        };
        assert_eq!(edit.value_text(), "hex_bars, sparkle");
        assert_eq!(edit.key(), SettingKey::Details);
    }

    #[test]
    fn the_icons_the_radios_and_the_personality_read_back_as_they_wrote() {
        use crate::config::status::{StatusIcon, StatusIcons};
        let icons = StatusIcons::NONE.with(StatusIcon::Battery).with(StatusIcon::Network);
        let edit = Edit::QuickIcons { icons, unread: vec!["wifi_signal".to_owned()] };
        assert_eq!(edit.value_text(), "network, battery, wifi_signal");
        assert_eq!(round_trip(&edit).quick_settings.icons, Some(icons));
        let quick = round_trip(&Edit::QuickNetworkName(true)).quick_settings;
        assert_eq!(quick.network_name, Some(true));
        assert_eq!(round_trip(&Edit::QuickBluetoothGuard(false)).quick_settings.bluetooth_guard, Some(false));
        assert_eq!(round_trip(&Edit::LivingMark(false)).personality.living_mark, Some(false));
        assert_eq!(round_trip(&Edit::CalmOnSaver(false)).personality.calm_on_saver, Some(false));
        assert_eq!(round_trip(&Edit::StartupReveal(true)).personality.startup_reveal, Some(true));
        assert_eq!(Edit::StartupReveal(true).key(), SettingKey::StartupReveal);
        assert_eq!(round_trip(&Edit::IndicatorApps(true)).quick_settings.indicator_apps, Some(true));
        assert_eq!(round_trip(&Edit::QuietPresenting(false)).quiet.presenting, Some(false));
        let chord = HotkeySetting::parse("ctrl+shift+q").expect("a chord");
        assert_eq!(round_trip(&Edit::QuietHotkey(chord)).quiet.hotkey, Some(chord));
        assert_eq!(round_trip(&Edit::QuietHotkey(HotkeySetting::Off)).quiet.hotkey, Some(HotkeySetting::Off));
        assert_eq!(round_trip(&Edit::TrayHotkey(chord)).tray.hotkey, Some(chord));
        assert_eq!(round_trip(&Edit::TrayHotkey(HotkeySetting::Off)).tray.hotkey, Some(HotkeySetting::Off));
        assert_eq!(round_trip(&Edit::HistoryHotkey(chord)).history.hotkey, Some(chord));
        assert_eq!(round_trip(&Edit::RingHotkey(chord)).ring.hotkey, Some(chord));
        assert_eq!(round_trip(&Edit::HistoryHotkey(HotkeySetting::Off)).history.hotkey, Some(HotkeySetting::Off));
        assert_eq!(round_trip(&Edit::RingHotkey(HotkeySetting::Off)).ring.hotkey, Some(HotkeySetting::Off));
        assert_eq!(Edit::HistoryHotkey(chord).key(), SettingKey::HistoryHotkey);
        assert_eq!(Edit::RingHotkey(chord).key(), SettingKey::RingHotkey);
        let exclusions = round_trip(&Edit::LeaveWinKeyTo("mstsc.exe, vmconnect.exe".to_owned())).keys;
        assert_eq!(
            exclusions.leave_win_key_to,
            Some(crate::config::keys::WinKeyExclusions::List(vec![
                "mstsc.exe".to_owned(),
                "vmconnect.exe".to_owned()
            ]))
        );
        assert_eq!(Edit::LeaveWinKeyTo("none".to_owned()).key(), SettingKey::LeaveWinKeyTo);
        assert!(matches!(
            Edit::LivingMark(true).operation(),
            StoreOperation::SetKey { ref section, ref key, .. } if section == "personality" && key == "living_mark"
        ));
    }
}
