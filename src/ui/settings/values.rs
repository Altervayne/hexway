//! What each row's control shows, read from the settings as they resolve,
//! and the edit each choice makes, with the words the history names it by.
//! A choice that changes nothing makes no edit.

mod look_values;

// -- Crate Imports --
use self::look_values::{MOTIONS, THICKNESSES};
use super::copy;
use super::dock_rows::waits_on_dock;
use super::model::SettingsModel;
use super::rows::{RowId, spec_of};
use crate::config::{
    BarAlignment, BarForm, BarModule, BarWidth, CentredMediaPlace, ColourMode, Details, DockStart, Edit, HiveMode, HotkeyScreen,
    MediaLinger, MediaPlace, NewScreens, NotchSize, PanelSide, StartButtonMode, StartButtonSearch,
    WindowButtons, WindowExpand, WindowGrouping, WindowScope,
};
use crate::locale::TextKey;
use crate::ui::copy::Phrase;

pub(in crate::ui) use self::look_values::{custom_thickness, preset_choice_name};

const PREVIEW_DELAYS: [u64; 3] = [200, 400, 700];
const SAMPLE_INTERVALS: [u64; 4] = [500, 1000, 2000, 5000];
const BUTTONS: [WindowButtons; 3] = [
    WindowButtons::Icons,
    WindowButtons::Labels,
    WindowButtons::Adaptive,
];
const EXPANDS: [WindowExpand; 3] = [
    WindowExpand::Always,
    WindowExpand::ActiveApp,
    WindowExpand::Never,
];
/// The general window list scope's options, in the row's order.
pub(in crate::ui) const WINDOW_SCOPES: [WindowScope; 3] = [
    WindowScope::ThisScreen,
    WindowScope::AllScreens,
    WindowScope::MainAndThis,
];
/// The logo, and an icon of one's own, filling or not.
const START_BUTTONS: [StartButtonMode; 2] = [StartButtonMode::Logo, StartButtonMode::Icon];
const START_SEARCHES: [StartButtonSearch; 2] = [StartButtonSearch::WhenRoom, StartButtonSearch::Off];
const PANEL_SIDES: [PanelSide; 2] = [PanelSide::Left, PanelSide::Right];
const NOTCH_SIZES: [NotchSize; 3] = [NotchSize::Small, NotchSize::Medium, NotchSize::Large];
const LINGERS: [MediaLinger; 3] = [MediaLinger::TenMinutes, MediaLinger::UntilClosed, MediaLinger::Off];
/// The alignments, in the rows' order.
pub(in crate::ui) const ALIGNMENTS: [BarAlignment; 2] = [BarAlignment::Left, BarAlignment::Centred];
const MEDIA_PLACES: [MediaPlace; 2] = [MediaPlace::Middle, MediaPlace::BarEnd];
const CENTRED_MEDIA_PLACES: [CentredMediaPlace; 2] = [CentredMediaPlace::Left, CentredMediaPlace::BarEnd];
const HOTKEY_SCREENS: [HotkeyScreen; 3] = [
    HotkeyScreen::ActiveWindow,
    HotkeyScreen::Pointer,
    HotkeyScreen::Main,
];

const FORMS: [BarForm; 3] = [BarForm::Docked, BarForm::Islands, BarForm::Dock];
const DOCK_STARTS: [DockStart; 2] = [DockStart::Dock, DockStart::Corner];

fn position<Value: PartialEq>(values: &[Value], value: &Value) -> Option<usize> {
    values.iter().position(|candidate| candidate == value)
}

/// The option chosen in `id`'s segmented control, if one is.
pub(in crate::ui) fn chosen_option(model: &SettingsModel, id: RowId) -> Option<usize> {
    let settings = &model.settings;
    let look = &settings.look;
    let window_list = &settings.window_list;
    match id {
        RowId::Preset => super::pictures::chosen_preset(model),
        RowId::Form => position(&FORMS, &look.form),
        RowId::DockStart => position(&DOCK_STARTS, &settings.dock.start),
        RowId::BarStyle | RowId::StartStyle => super::style_rows::chosen(model, id),
        RowId::Material => super::colours::material_chosen(model),
        RowId::Seed(super::colours::Seed::Lens) => super::colours::lens_swatch_chosen(model),
        RowId::Thickness => match custom_thickness(model) {
            Some(_) => Some(3),
            None => position(
                &THICKNESSES,
                &(look.thickness_logical_pixels.round() as u32),
            ),
        },
        RowId::Width => position(&[BarWidth::Slim, BarWidth::Wide], &look.width),
        RowId::Motion => position(&MOTIONS, &settings.motion),
        RowId::WindowButtons => position(&BUTTONS, &window_list.buttons),
        RowId::Alignment => position(&ALIGNMENTS, &window_list.alignment),
        RowId::MediaPlace => position(&MEDIA_PLACES, &settings.media.place),
        RowId::CentredMediaPlace => position(&CENTRED_MEDIA_PLACES, &settings.media.place_centred),
        RowId::Grouping => position(
            &[WindowGrouping::App, WindowGrouping::Window],
            &window_list.grouping,
        ),
        RowId::WideExpand => position(&EXPANDS, &window_list.expand_windows),
        RowId::PreviewDelay if !window_list.previews => Some(3),
        RowId::PreviewDelay => position(&PREVIEW_DELAYS, &window_list.preview_delay),
        RowId::MediaLinger => position(&LINGERS, &settings.media.linger),
        RowId::SampleInterval => position(
            &SAMPLE_INTERVALS,
            &(settings.monitoring.sample_interval.as_millis() as u64),
        ),
        RowId::HiveMode => position(
            &[HiveMode::OnlyThis, HiveMode::OnTop],
            &settings.hives.default_mode,
        ),
        RowId::Language => super::language_row::chosen_language(model),
        RowId::TerminalOpens => model.terminal.chosen,
        RowId::TerminalCustom => model.terminal.custom.is_some().then_some(0),
        RowId::NewScreens => position(
            &[NewScreens::Secondary, NewScreens::Nothing],
            &settings.new_screens,
        ),
        RowId::HotkeyScreen => position(&HOTKEY_SCREENS, &settings.hotkey_screen),
        RowId::WindowScope => position(&WINDOW_SCOPES, &window_list.scope),
        RowId::StartButton => Some(usize::from(look.start_button.mode != StartButtonMode::Logo)),
        RowId::StartButtonSearch => position(&START_SEARCHES, &look.start_button.search),
        RowId::PanelSide => position(&PANEL_SIDES, &settings.start_side),
        RowId::AccountLayout => super::account_layout_row::chosen(model),
        RowId::DockRoom => super::dock_room_row::chosen(model),
        RowId::NotchSize => position(&NOTCH_SIZES, &settings.account.notch_size),
        RowId::HiveOwnMode => super::editor::hive_editor::chosen_mode(model),
        RowId::Surfaces => super::colours::surfaces_chosen(model),
        RowId::Mode => position(&ColourMode::ALL, &look.mode),
        RowId::ImportMode => model
            .import_preview
            .as_ref()
            .map(|preview| usize::from(preview.replace)),
        _ => super::module_rows::chosen(model, id).or_else(|| super::shortcut_list::chosen_filter(model, id)).or_else(|| super::ring_page::chosen(model, id)),
    }
}

/// The edits choosing option `index` of `id` makes, and what the history
/// calls them. `None` when nothing changes, or for "Other...", which opens
/// its field.
pub(in crate::ui) fn option_edits(
    model: &SettingsModel,
    id: RowId,
    index: usize,
) -> Option<(Vec<Edit>, Phrase)> {
    if waits_on_dock(model, 0, id) || chosen_option(model, id) == Some(index) {
        return None;
    }
    if let RowId::BarStyle | RowId::StartStyle = id {
        return super::style_rows::edits(model, id, index);
    }
    if id == RowId::RingClick(super::ring_page::ClickRow::Keys) { return super::ring_page::key_edit(model, index); }
    let spec = spec_of(id)?;
    let label = choice_step(spec.step?).with_copy("choice", *spec.control.labels()?.get(index)?);
    let previews = model.settings.window_list.previews;
    let edits = match id {
        RowId::Form => vec![Edit::Form(*FORMS.get(index)?)],
        RowId::DockStart => vec![Edit::DockStart(*DOCK_STARTS.get(index)?)],
        RowId::Thickness => vec![Edit::Thickness(*THICKNESSES.get(index)?)],
        RowId::Width => vec![Edit::Width(*[BarWidth::Slim, BarWidth::Wide].get(index)?)],
        RowId::Motion => vec![Edit::Motion(*MOTIONS.get(index)?)],
        RowId::WindowButtons => vec![Edit::WindowButtons(*BUTTONS.get(index)?)],
        RowId::Alignment => vec![Edit::Alignment(*ALIGNMENTS.get(index)?)],
        RowId::MediaPlace => vec![Edit::MediaPlace(*MEDIA_PLACES.get(index)?)],
        RowId::CentredMediaPlace => vec![Edit::MediaPlaceCentred(*CENTRED_MEDIA_PLACES.get(index)?)],
        RowId::Grouping => vec![Edit::WindowGrouping(
            *[WindowGrouping::App, WindowGrouping::Window].get(index)?,
        )],
        RowId::WideExpand => vec![Edit::WindowExpand(*EXPANDS.get(index)?)],
        RowId::PreviewDelay if index == 3 => vec![Edit::Previews(false)],
        RowId::PreviewDelay => {
            let mut edits = vec![Edit::PreviewDelay(*PREVIEW_DELAYS.get(index)?)];
            if !previews {
                edits.insert(0, Edit::Previews(true));
            }
            edits
        }
        RowId::SampleInterval => vec![Edit::SampleInterval(*SAMPLE_INTERVALS.get(index)?)],
        RowId::MediaLinger => vec![Edit::MediaLinger(*LINGERS.get(index)?)],
        RowId::HiveMode => vec![Edit::HiveMode(
            *[HiveMode::OnlyThis, HiveMode::OnTop].get(index)?,
        )],
        RowId::NewScreens => vec![Edit::NewScreens(
            *[NewScreens::Secondary, NewScreens::Nothing].get(index)?,
        )],
        RowId::HotkeyScreen => vec![Edit::HotkeyScreen(*HOTKEY_SCREENS.get(index)?)],
        RowId::WindowScope => vec![Edit::WindowScope(*WINDOW_SCOPES.get(index)?)],
        RowId::StartButton => vec![Edit::StartButton(*START_BUTTONS.get(index)?)],
        RowId::StartButtonSearch => vec![Edit::StartButtonSearch(*START_SEARCHES.get(index)?)],
        RowId::PanelSide => vec![Edit::StartSide(*PANEL_SIDES.get(index)?)],
        RowId::NotchSize => vec![Edit::AccountNotchSize(*NOTCH_SIZES.get(index)?)],
        RowId::Mode => vec![Edit::Mode(*ColourMode::ALL.get(index)?)],
        _ => vec![super::ring_page::look_edit(model, id, index)?],
    };
    Some((edits, label))
}

/// A step setting `setting` to a choice the caller adds: "Thickness to 40".
pub(in crate::ui) fn choice_step(setting: TextKey) -> Phrase {
    Phrase::new(copy::STEP_CHOICE).with_copy("setting", setting)
}

/// Whether `id`'s switch or checkbox is on.
pub(in crate::ui) fn toggle_state(model: &SettingsModel, id: RowId) -> bool {
    let settings = &model.settings;
    match id {
        RowId::Detail(detail) => settings.look.details.contains(detail),
        RowId::ShowPins => settings.window_list.show_pins,
        RowId::MinimizedPreviews => settings.window_list.minimized_previews,
        RowId::ClockSeconds => settings.look.clock_seconds,
        RowId::ShowDesktopButton => settings.look.show_desktop_button,
        RowId::NextEvent => settings.calendar_next_event,
        RowId::Agenda => settings.calendar_agenda,
        RowId::LockLayout => settings.start_lock_layout,
        RowId::Outlines => settings.hives.outlines,
        RowId::MemberTabs => settings.hives.member_tabs,
        RowId::StartWithWindows => model.start_with_windows == Some(true),
        RowId::ReplaceTaskbar => super::taskbar_page::replace_on(model),
        RowId::WinKeyStart => model.taskbar.win_key.is_on(),
        RowId::WinKeyShortcuts => model.taskbar.shortcuts.is_on(),
        RowId::StartButtonUnderline => settings.look.start_button.underline,
        RowId::StartButtonFill => settings.look.start_button.mode == StartButtonMode::Fill,
        RowId::VolumeWheel => settings.quick_settings.wheel,
        RowId::MiddleClick => settings.quick_settings.middle_click,
        RowId::VolumePerApp => settings.quick_settings.mixer,
        RowId::MediaTitles => settings.media.titles,
        RowId::StatusIcon(icon) => settings.quick_settings.icons.contains(icon),
        RowId::NetworkName => settings.quick_settings.network_name,
        RowId::IndicatorApps => settings.quick_settings.indicator_apps,
        RowId::QuietPresenting => settings.quiet.presenting,
        RowId::BluetoothGuard => settings.quick_settings.bluetooth_guard,
        RowId::LivingMark => settings.personality.living_mark,
        RowId::CalmOnSaver => settings.personality.calm_on_saver,
        RowId::StartupReveal => settings.personality.startup_reveal,
        RowId::Magnification => settings.dock.magnification,
        RowId::Shelf => settings.dock.shelf,
        RowId::RingSideButton | RowId::RingClick(_) => super::ring_page::toggled(model, id),
        RowId::AppMenus => settings.dock.app_menus,
        RowId::MediaControls => super::status_page::main_shows(model, BarModule::Media),
        _ => super::update_page::toggled(model, id).unwrap_or_else(|| super::module_rows::toggled(model, id)),
    }
}

/// The edit flipping `id`'s switch or checkbox makes, and its words.
pub(in crate::ui) fn toggle_edit(model: &SettingsModel, id: RowId) -> Option<(Edit, Phrase)> {
    if waits_on_dock(model, 0, id) {
        return None;
    }
    let on = !toggle_state(model, id);
    let spec = spec_of(id)?;
    let edit = match id {
        RowId::Detail(detail) => {
            let details = model.settings.look.details;
            let details: Details = if on {
                details.with(detail)
            } else {
                details.without(detail)
            };
            Edit::Details {
                details,
                unread: model.unread_details.clone(),
            }
        }
        RowId::ShowPins => Edit::ShowPins(on),
        RowId::MinimizedPreviews => Edit::MinimizedPreviews(on),
        RowId::ClockSeconds => Edit::ClockSeconds(on),
        RowId::ShowDesktopButton => Edit::ShowDesktopButton(on),
        RowId::NextEvent => Edit::CalendarNextEvent(on),
        RowId::Agenda => Edit::CalendarAgenda(on),
        RowId::LockLayout => Edit::LockLayout(on),
        RowId::Outlines => Edit::Outlines(on),
        RowId::MemberTabs => Edit::MemberTabs(on),
        RowId::StartButtonUnderline => Edit::StartButtonUnderline(on),
        RowId::StartButtonFill => Edit::StartButton(if on { StartButtonMode::Fill } else { StartButtonMode::Icon }),
        RowId::VolumeWheel => Edit::QuickWheel(on),
        RowId::MiddleClick => Edit::QuickMiddleClick(on),
        RowId::VolumePerApp => Edit::QuickMixer(on),
        RowId::MediaTitles => Edit::MediaTitles(on),
        RowId::StatusIcon(icon) => {
            let icons = model.settings.quick_settings.icons;
            let icons = if on { icons.with(icon) } else { icons.without(icon) };
            if icons.is_empty() {
                return None;
            }
            Edit::QuickIcons { icons, unread: model.unread_icons.clone() }
        }
        RowId::NetworkName => Edit::QuickNetworkName(on),
        RowId::IndicatorApps => Edit::IndicatorApps(on),
        RowId::QuietPresenting => Edit::QuietPresenting(on),
        RowId::BluetoothGuard => Edit::QuickBluetoothGuard(on),
        RowId::LivingMark => Edit::LivingMark(on),
        RowId::CalmOnSaver => Edit::CalmOnSaver(on),
        RowId::StartupReveal => Edit::StartupReveal(on),
        RowId::Magnification => Edit::Magnification(on),
        RowId::Shelf => Edit::Shelf(on),
        RowId::RingSideButton | RowId::RingClick(_) => super::ring_page::toggle_edit(id, on)?,
        RowId::AppMenus => Edit::AppMenus(on),
        _ => super::update_page::toggle_edit(id, on)?,
    };
    let step = if on { copy::STEP_ON } else { copy::STEP_OFF };
    Some((edit, Phrase::new(step).with_copy("setting", spec.step?)))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{chosen_option, option_edits, toggle_edit};
    use crate::config::{Detail, Edit};
    use crate::ui::settings::rows::RowId;
    use crate::ui::settings::test_model::model;

    #[test]
    fn choosing_another_option_makes_its_edit_and_choosing_the_same_makes_none() {
        let model = model();
        assert_eq!(chosen_option(&model, RowId::Thickness), Some(2));
        assert_eq!(option_edits(&model, RowId::Thickness, 2), None);
        let (edits, label) = option_edits(&model, RowId::Thickness, 1).expect("an edit");
        assert_eq!(edits, [Edit::Thickness(40)]);
        assert_eq!(
            label.render(crate::locale::Catalog::english()),
            "Thickness to 40"
        );
        assert_eq!(option_edits(&model, RowId::Thickness, 3), None);
    }

    #[test]
    fn turning_previews_off_keeps_the_delay_and_choosing_one_turns_them_on() {
        let mut model = model();
        let (edits, _) = option_edits(&model, RowId::PreviewDelay, 3).expect("an edit");
        assert_eq!(edits, [Edit::Previews(false)]);
        model.settings.window_list.previews = false;
        assert_eq!(chosen_option(&model, RowId::PreviewDelay), Some(3));
        let (edits, _) = option_edits(&model, RowId::PreviewDelay, 2).expect("an edit");
        assert_eq!(edits, [Edit::Previews(true), Edit::PreviewDelay(700)]);
    }

    #[test]
    fn the_minimized_previews_switch_is_on_by_default_and_turns_off_in_one_edit() {
        let mut model = model();
        assert!(super::toggle_state(&model, RowId::MinimizedPreviews));
        let (edit, label) = toggle_edit(&model, RowId::MinimizedPreviews).expect("an edit");
        assert_eq!(edit, Edit::MinimizedPreviews(false));
        assert_eq!(label.render(crate::locale::Catalog::english()), "Previews of minimized windows off");
        model.settings.window_list.minimized_previews = false;
        let back_on = toggle_edit(&model, RowId::MinimizedPreviews).map(|(edit, _)| edit);
        assert_eq!(back_on, Some(Edit::MinimizedPreviews(true)));
    }

    #[test]
    fn the_start_button_rows_choose_its_look_flip_its_line_and_fill_and_turn_its_field_off() {
        use crate::config::{StartButtonMode, StartButtonSearch};
        let english = crate::locale::Catalog::english();
        let mut model = model();
        assert_eq!(chosen_option(&model, RowId::StartButton), Some(0));
        let (edits, label) = option_edits(&model, RowId::StartButton, 1).expect("an edit");
        assert_eq!(edits, [Edit::StartButton(StartButtonMode::Icon)]);
        assert_eq!(label.render(english), "Start button to Your icon");
        assert_eq!(option_edits(&model, RowId::StartButton, 2), None, "two choices");
        let (edit, label) = toggle_edit(&model, RowId::StartButtonUnderline).expect("an edit");
        assert_eq!(edit, Edit::StartButtonUnderline(false));
        assert_eq!(label.render(english), "Accent line under the icon off");
        assert_eq!(chosen_option(&model, RowId::StartButtonSearch), Some(0), "when there's room by default");
        let (edits, label) = option_edits(&model, RowId::StartButtonSearch, 1).expect("an edit");
        assert_eq!(edits, [Edit::StartButtonSearch(StartButtonSearch::Off)]);
        assert_eq!(label.render(english), "Search field to Off");
        model.settings.look.start_button.mode = StartButtonMode::Fill;
        assert_eq!(chosen_option(&model, RowId::StartButton), Some(1), "a fill is an icon of one's own");
        assert!(super::toggle_state(&model, RowId::StartButtonFill));
        let (edit, label) = toggle_edit(&model, RowId::StartButtonFill).expect("an edit");
        assert_eq!(edit, Edit::StartButton(StartButtonMode::Icon));
        assert_eq!(label.render(english), "Fill the button off");
    }

    #[test]
    fn a_detail_flips_alone_and_keeps_what_this_build_cannot_read() {
        let mut model = model();
        model.unread_details = vec!["sparkle".to_owned()];
        let (edit, label) = toggle_edit(&model, RowId::Detail(Detail::HexBars)).expect("an edit");
        let Edit::Details { details, unread } = edit else {
            panic!("a details edit");
        };
        assert!(!details.contains(Detail::HexBars));
        assert!(details.contains(Detail::CapsLabels));
        assert_eq!(unread, ["sparkle"]);
        assert_eq!(
            label.render(crate::locale::Catalog::english()),
            "Hex-bar indicators off"
        );
    }

    #[test]
    fn an_icon_flips_alone_keeps_what_it_cannot_read_and_the_last_one_stays() {
        use crate::config::{StatusIcon, StatusIcons};
        let mut model = model();
        model.unread_icons = vec!["wifi_signal".to_owned()];
        let (edit, label) = toggle_edit(&model, RowId::StatusIcon(StatusIcon::Network)).expect("an edit");
        let Edit::QuickIcons { icons, unread } = edit else {
            panic!("an icons edit");
        };
        assert_eq!(icons, StatusIcons::ALL.without(StatusIcon::Network));
        assert_eq!(unread, ["wifi_signal"]);
        assert_eq!(label.render(crate::locale::Catalog::english()), "Network icon off");
        model.settings.quick_settings.icons = StatusIcons::NONE.with(StatusIcon::Volume);
        assert!(toggle_edit(&model, RowId::StatusIcon(StatusIcon::Volume)).is_none(), "the last icon stays");
        let (edit, _) = toggle_edit(&model, RowId::StatusIcon(StatusIcon::Battery)).expect("an edit");
        assert!(matches!(edit, Edit::QuickIcons { icons, .. } if icons.contains(StatusIcon::Battery) && icons.count() == 2));
        assert_eq!(toggle_edit(&model, RowId::LivingMark).map(|(edit, _)| edit), Some(Edit::LivingMark(false)));
        assert_eq!(toggle_edit(&model, RowId::StartupReveal).map(|(edit, _)| edit), Some(Edit::StartupReveal(true)));
        assert_eq!(toggle_edit(&model, RowId::NetworkName).map(|(edit, _)| edit), Some(Edit::QuickNetworkName(true)));
        assert_eq!(toggle_edit(&model, RowId::IndicatorApps).map(|(edit, _)| edit), Some(Edit::IndicatorApps(true)));
        assert_eq!(toggle_edit(&model, RowId::QuietPresenting).map(|(edit, _)| edit), Some(Edit::QuietPresenting(false)));
    }
}
