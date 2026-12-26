//! The rows of the Appearance and Bar pages.

// -- Crate Imports --
use super::copy;
use super::pages::Page;
use super::colours::Seed;
use super::rows::{Control, ON_OFF, RowId, RowSpec, STYLES, row};
use crate::config::{Detail, SettingKey};

const DETAIL: Option<SettingKey> = Some(SettingKey::Details);
const RESET: Control = Control::Confirm(copy::RESET_BUTTON);

pub(super) const APPEARANCE: &[RowSpec] = &[
    row(
        RowId::Preset,
        copy::PRESET,
        Some(SettingKey::Preset),
        Control::Pictures(copy::PRESET_CHOICES),
    ),
    row(
        RowId::Form,
        copy::FORM,
        Some(SettingKey::Form),
        Control::Pictures(copy::FORM_CHOICES),
    ),
    row(
        RowId::BarStyle,
        copy::BAR_STYLE,
        Some(SettingKey::BarStyle),
        STYLES,
    ),
    row(
        RowId::StartStyle,
        copy::START_STYLE,
        Some(SettingKey::StartStyle),
        STYLES,
    ),
    row(
        RowId::Detail(Detail::HexagonIsland),
        copy::HEXAGON_ISLAND,
        DETAIL,
        Control::Checkbox,
    ),
    row(
        RowId::Detail(Detail::TodayHexagon),
        copy::TODAY_HEXAGON,
        DETAIL,
        Control::Checkbox,
    ),
    row(
        RowId::Detail(Detail::HexBars),
        copy::HEX_BARS,
        DETAIL,
        Control::Checkbox,
    ),
    row(
        RowId::Detail(Detail::CapsLabels),
        copy::CAPS_LABELS,
        DETAIL,
        Control::Checkbox,
    ),
    row(
        RowId::Detail(Detail::QueryTime),
        copy::QUERY_TIME,
        DETAIL,
        Control::Checkbox,
    ),
    row(RowId::Material, copy::MATERIAL, Some(SettingKey::Material), Control::Theme),
    row(RowId::Seed(Seed::Lens), copy::LENS_COLOUR, Some(SettingKey::LensColour), Control::Theme),
    row(
        RowId::Accent,
        copy::ACCENT,
        Some(SettingKey::Accent),
        Control::Swatches,
    ),
    row(
        RowId::CustomAccent,
        copy::CUSTOM_ACCENT,
        Some(SettingKey::Accent),
        Control::HexField,
    ),
    row(
        RowId::Surfaces,
        copy::SURFACES,
        Some(SettingKey::Surfaces),
        Control::Theme,
    ),
    row(
        RowId::CustomizeColours,
        copy::CUSTOMIZE_COLOURS,
        None,
        Control::Door(Page::Colours),
    ),
    row(
        RowId::StartButtonPage,
        copy::START_BUTTON_PAGE,
        None,
        Control::Door(Page::StartButton),
    ),
    row(RowId::LivingMark, copy::LIVING_MARK, Some(SettingKey::LivingMark), ON_OFF),
    row(RowId::CalmOnSaver, copy::CALM_ON_SAVER, Some(SettingKey::CalmOnSaver), ON_OFF),
    row(RowId::StartupReveal, copy::STARTUP_REVEAL, Some(SettingKey::StartupReveal), ON_OFF),
    row(
        RowId::DockStart,
        copy::DOCK_START,
        Some(SettingKey::DockStart),
        Control::PictureKeys(copy::DOCK_START_CHOICES),
    ),
    row(RowId::Magnification, copy::MAGNIFICATION, Some(SettingKey::Magnification), ON_OFF),
    row(RowId::DockRoom, copy::DOCK_ROOM, Some(SettingKey::DockRoom), Control::DockRooms),
    row(RowId::Shelf, copy::SHELF, Some(SettingKey::Shelf), ON_OFF),
    row(RowId::AppMenus, copy::APP_MENUS, Some(SettingKey::AppMenus), ON_OFF),
    row(
        RowId::Thickness,
        copy::THICKNESS,
        Some(SettingKey::Thickness),
        Control::Segmented(copy::THICKNESS_CHOICES),
    ),
    row(
        RowId::Width,
        copy::WIDTH,
        Some(SettingKey::Width),
        Control::Segmented(copy::WIDTH_CHOICES),
    ),
    row(
        RowId::Motion,
        copy::MOTION,
        Some(SettingKey::Motion),
        Control::Segmented(copy::MOTION_CHOICES),
    ),
    row(
        RowId::ResetPage(Page::Appearance),
        copy::RESET_APPEARANCE,
        None,
        RESET,
    ),
];

pub(super) const BAR: &[RowSpec] = &[
    row(
        RowId::MediaPlace,
        copy::MEDIA_PLACE,
        Some(SettingKey::MediaPlace),
        Control::Segmented(copy::MEDIA_PLACE_CHOICES),
    ),
    row(
        RowId::CentredMediaPlace,
        copy::CENTRED_MEDIA_PLACE,
        Some(SettingKey::MediaPlaceCentred),
        Control::Segmented(copy::CENTRED_MEDIA_PLACE_CHOICES),
    ),
    super::status_page::ON_THE_BAR,
    super::status_page::CALENDAR_PAGE,
    super::status_page::QUICK_SETTINGS_PAGE,
    super::status_page::TRAY_PAGE,
    row(RowId::ShowDesktopButton, copy::SHOW_DESKTOP_BUTTON, Some(SettingKey::ShowDesktopButton), ON_OFF),
    row(
        RowId::Alignment,
        copy::ALIGNMENT,
        Some(SettingKey::WindowAlignment),
        Control::Pictures(copy::ALIGNMENT_CHOICES),
    ),
    row(
        RowId::WindowButtons,
        copy::WINDOW_BUTTONS,
        Some(SettingKey::WindowButtons),
        Control::Segmented(copy::WINDOW_BUTTONS_CHOICES),
    ),
    row(
        RowId::Grouping,
        copy::GROUPING,
        Some(SettingKey::WindowGrouping),
        Control::Pictures(copy::GROUPING_CHOICES),
    ),
    row(
        RowId::ShowPins,
        copy::SHOW_PINS,
        Some(SettingKey::WindowShowPins),
        ON_OFF,
    ),
    row(
        RowId::WindowScope,
        copy::WINDOW_SCOPE,
        Some(SettingKey::WindowScope),
        Control::Radio(copy::WINDOW_SCOPE_CHOICES),
    ),
    row(
        RowId::WideExpand,
        copy::WIDE_EXPAND,
        Some(SettingKey::WindowExpand),
        Control::Segmented(copy::WIDE_EXPAND_CHOICES),
    ),
    row(
        RowId::PreviewDelay,
        copy::PREVIEW_DELAY,
        Some(SettingKey::PreviewDelay),
        Control::Segmented(copy::PREVIEW_DELAY_CHOICES),
    ),
    row(
        RowId::MinimizedPreviews,
        copy::MINIMIZED_PREVIEWS,
        Some(SettingKey::MinimizedPreviews),
        ON_OFF,
    ),
    row(
        RowId::ClockSeconds,
        copy::CLOCK_SECONDS,
        Some(SettingKey::ClockSeconds),
        ON_OFF,
    ),
    row(
        RowId::SampleInterval,
        copy::SAMPLE_INTERVAL,
        Some(SettingKey::SampleInterval),
        Control::Segmented(copy::SAMPLE_INTERVAL_CHOICES),
    ),
    row(RowId::ResetPage(Page::Bar), copy::RESET_BAR, None, RESET),
];
