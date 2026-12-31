//! One key of a singleton section, named for locks and edits: the look and
//! colours, `[start]`, `[window_list]`, `[hives]`, `[dock]`, `[quick_ring]`, `[clock]`, `[monitoring]`,
//! `[region]`, `[calendar]`, `[quick_settings]`, `[media]`, `[personality]`,
//! `[quiet]` and `[account]`. Where each lives is `setting_key_place`.

/// One singleton key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SettingKey {
    Preset,
    Form,
    BarStyle,
    /// Whether the look is glass, what it is made of, and the lens's colour.
    Style,
    Material,
    LensColour,
    Details,
    Thickness,
    Width,
    Accent,
    StartStyle,
    StartHotkey,
    StartLockLayout,
    /// The side Start's side panel runs down, and what it holds.
    StartSide,
    StartSideItems,
    /// The shell Terminal opens.
    StartTerminal,
    /// Where Start sits on a screen in dock form, whether the dock's icons
    /// grow under the pointer, how it makes room, the top bar's shelf, and
    /// the shortcut that steps the keyboard through them.
    DockStart,
    Magnification,
    DockRoom,
    Shelf,
    AppMenus,
    StepHotkey,
    /// The shortcut and the mouse side button that open the quick ring, the
    /// shape of its items and its size.
    RingHotkey,
    RingSideButton,
    RingMouseClick,
    RingShape,
    RingSize,
    RingEditor,
    /// Where a top or bottom bar puts Start and its windows.
    WindowAlignment,
    WindowButtons,
    WindowGrouping,
    WindowShowPins,
    WindowScope,
    WindowExpand,
    HiveDefaultMode,
    HiveMemberTabs,
    HiveOutlines,
    HivePutBackHotkey,
    Motion,
    WindowPreviews,
    PreviewDelay,
    /// A minimized window's preview shows Windows' image of it.
    MinimizedPreviews,
    ClockSeconds,
    /// Whether the bar's far corner is the Show desktop button.
    ShowDesktopButton,
    SampleInterval,
    Language,
    NewScreens,
    HotkeyScreen,
    StartButton,
    StartButtonIcon,
    StartButtonFocus,
    StartButtonZoom,
    StartButtonUnderline,
    /// Whether the Start button widens into a search field where there is
    /// room.
    StartButtonSearch,
    Surfaces,
    Text,
    ObjectColors,
    /// The ground drawn on, and the light ground's surfaces and text seed.
    Mode,
    LightSurfaces,
    LightText,
    /// One calendar file slot, from 0.
    CalendarFile(u8),
    /// Whether the bar names the next event, and whether the calendar shows
    /// the agenda.
    CalendarNextEvent,
    CalendarAgenda,
    /// A world clock's zone and its own name, by slot from 0.
    WorldZone(u8),
    WorldLabel(u8),
    /// The wheel changes the volume, a middle click mutes, and the panel
    /// offers each app's volume.
    QuickWheel,
    QuickMiddleClick,
    QuickMixer,
    /// The cluster's icons, the network's name, and the Bluetooth guard.
    QuickIcons,
    QuickNetworkName,
    QuickBluetoothGuard,
    /// The media controls' titles, how long a paused player stays, and the
    /// players kept off the bar.
    MediaTitles,
    MediaLinger,
    MediaHidden,
    /// Where the media controls sit on a left-aligned and on a centred bar.
    MediaPlace,
    MediaPlaceCentred,
    /// The living logo, the calm on energy saver, and the startup reveal.
    LivingMark,
    CalmOnSaver,
    StartupReveal,
    /// The indicators name the apps using a device.
    QuickIndicatorApps,
    /// Quiet mode while presenting, and its shortcut.
    QuietPresenting,
    QuietHotkey,
    /// The shortcut to the tray's keyboard panel.
    TrayHotkey,
    /// The shortcut that opens the modules' history.
    HistoryHotkey,
    /// The apps that keep the Windows key while they are in front.
    LeaveWinKeyTo,
    /// The name and picture Start shows for the person, and the picture's
    /// crop.
    AccountAlias,
    AccountPicture,
    AccountPictureFocus,
    AccountPictureZoom,
    /// How Start's head shows the person.
    AccountLayout,
    /// How large the notch's picture is.
    AccountNotchSize,
    /// Whether Hexway looks for a newer version by itself.
    LookForUpdates,
}

impl SettingKey {
    /// Every key, for the locks `config.ini` sets.
    pub const ALL: [SettingKey; 97] = [
        SettingKey::Preset,
        SettingKey::Form,
        SettingKey::BarStyle,
        SettingKey::Style,
        SettingKey::Material,
        SettingKey::LensColour,
        SettingKey::Details,
        SettingKey::Thickness,
        SettingKey::Width,
        SettingKey::Accent,
        SettingKey::StartStyle,
        SettingKey::StartHotkey,
        SettingKey::StartLockLayout,
        SettingKey::StartSide,
        SettingKey::StartSideItems,
        SettingKey::StartTerminal,
        SettingKey::DockStart,
        SettingKey::Magnification,
        SettingKey::DockRoom,
        SettingKey::Shelf,
        SettingKey::AppMenus,
        SettingKey::StepHotkey,
        SettingKey::RingHotkey,
        SettingKey::RingSideButton,
        SettingKey::RingMouseClick,
        SettingKey::RingShape,
        SettingKey::RingSize,
        SettingKey::RingEditor,
        SettingKey::WindowAlignment,
        SettingKey::WindowButtons,
        SettingKey::WindowGrouping,
        SettingKey::WindowShowPins,
        SettingKey::WindowScope,
        SettingKey::WindowExpand,
        SettingKey::HiveDefaultMode,
        SettingKey::HiveMemberTabs,
        SettingKey::HiveOutlines,
        SettingKey::HivePutBackHotkey,
        SettingKey::Motion,
        SettingKey::WindowPreviews,
        SettingKey::PreviewDelay,
        SettingKey::MinimizedPreviews,
        SettingKey::ClockSeconds,
        SettingKey::ShowDesktopButton,
        SettingKey::SampleInterval,
        SettingKey::Language,
        SettingKey::NewScreens,
        SettingKey::HotkeyScreen,
        SettingKey::StartButton,
        SettingKey::StartButtonIcon,
        SettingKey::StartButtonFocus,
        SettingKey::StartButtonZoom,
        SettingKey::StartButtonUnderline,
        SettingKey::StartButtonSearch,
        SettingKey::Surfaces,
        SettingKey::Text,
        SettingKey::ObjectColors,
        SettingKey::Mode,
        SettingKey::LightSurfaces,
        SettingKey::LightText,
        SettingKey::CalendarFile(0),
        SettingKey::CalendarFile(1),
        SettingKey::CalendarFile(2),
        SettingKey::CalendarFile(3),
        SettingKey::CalendarNextEvent,
        SettingKey::CalendarAgenda,
        SettingKey::WorldZone(0),
        SettingKey::WorldZone(1),
        SettingKey::WorldLabel(0),
        SettingKey::WorldLabel(1),
        SettingKey::QuickWheel,
        SettingKey::QuickMiddleClick,
        SettingKey::QuickMixer,
        SettingKey::QuickIcons,
        SettingKey::QuickNetworkName,
        SettingKey::QuickBluetoothGuard,
        SettingKey::MediaTitles,
        SettingKey::MediaLinger,
        SettingKey::MediaHidden,
        SettingKey::MediaPlace,
        SettingKey::MediaPlaceCentred,
        SettingKey::LivingMark,
        SettingKey::CalmOnSaver,
        SettingKey::StartupReveal,
        SettingKey::QuickIndicatorApps,
        SettingKey::QuietPresenting,
        SettingKey::QuietHotkey,
        SettingKey::TrayHotkey,
        SettingKey::HistoryHotkey,
        SettingKey::LeaveWinKeyTo,
        SettingKey::AccountAlias,
        SettingKey::AccountPicture,
        SettingKey::AccountPictureFocus,
        SettingKey::AccountPictureZoom,
        SettingKey::AccountLayout,
        SettingKey::AccountNotchSize,
        SettingKey::LookForUpdates,
    ];

    /// The keys Reset all leaves as they are: the calendar files name files on
    /// this PC, and the account's name, picture, layout and notch size are
    /// the person's own, which a reset made while sharing the screen must not
    /// take away. Nor the answer on looking for updates.
    pub fn kept_by_reset_all(self) -> bool {
        matches!(
            self,
            SettingKey::CalendarFile(_)
                | SettingKey::AccountAlias
                | SettingKey::AccountPicture
                | SettingKey::AccountPictureFocus
                | SettingKey::AccountPictureZoom
                | SettingKey::AccountLayout
                | SettingKey::AccountNotchSize
                | SettingKey::LookForUpdates
        )
    }
}
