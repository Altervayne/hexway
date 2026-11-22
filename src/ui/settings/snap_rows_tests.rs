//! Hexsnap's rows on the Screen tools page: Print Screen while Windows holds
//! the key and while it is free, the switch writing its key in Hexsnap's file,
//! the microphone's row live or saying why it waits, the folder rows, the
//! countdown with its field for
//! a value of the person's own, and the shortcut row recorded here.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::content::{RowText, row_text};
use super::copy;
use super::model::SettingsModel;
use super::outcome::{HotkeyTarget, SettingsAction};
use super::pages::Page;
use super::row_rule::row_shown;
use super::rows::{Control, RowId, spec_of};
use super::screen_text::option_names;
use super::snap_rows::{countdown_field_shown, help};
use super::target::Target;
use super::test_model;
use crate::config::{BarStyle, HexsnapKey, HotkeyChord, HotkeySetting, SnipOpens, StoreOperation, countdown_operation};
use crate::locale::Catalog;
use crate::screen_tools::{MicrophoneAccess, SoundOffer};

fn model_with(change: impl FnOnce(&mut SettingsModel)) -> SettingsModel {
    let mut model = test_model::model();
    change(&mut model);
    model
}

fn view_of(model: SettingsModel) -> SettingsView {
    SettingsView::new(model, BarStyle::Premium, Catalog::english())
}

fn words(model: &SettingsModel, id: RowId, catalog: &Catalog) -> RowText {
    row_text(model, spec_of(id).expect("a row"), None, (false, Page::ScreenTools, 0), catalog)
}

fn change(action: SettingsAction) -> (String, StoreOperation) {
    match action {
        SettingsAction::ScreenTool { label, operation, .. } => (label.render(Catalog::english()), operation),
        other => panic!("{other:?}"),
    }
}

#[test]
fn print_screen_waits_with_its_reason_while_windows_holds_the_key_and_the_windows_page_opens() {
    let held = model_with(|model| model.screen_tools.snap.windows_holds_print_screen = true);
    for catalog in [Catalog::english(), Catalog::bundled("fr").expect("bundled")] {
        let text = words(&held, RowId::PrintScreen, catalog);
        assert_eq!(text.help, catalog.text(copy::PRINT_SCREEN_HELD), "the reason stands in for the help");
        assert!(text.disabled() && text.waits.is_some_and(|waits| waits.holds), "the switch waits");
        assert!(row_shown(&held, Page::ScreenTools, 0, RowId::PrintScreenWindows), "Windows' page is offered");
    }
    let mut view = view_of(held);
    let opened = view.activate(Target::Button(RowId::PrintScreenWindows), Instant::now());
    assert_eq!(opened.action, SettingsAction::OpenWindowsPage("ms-settings:easeofaccess-keyboard"));
    assert_eq!(spec_of(RowId::PrintScreenWindows).map(|spec| spec.control), Some(Control::Button(copy::OPEN_WINDOWS_SETTINGS)));
}

#[test]
fn print_screen_is_a_plain_switch_while_the_key_is_free_and_writes_its_key_either_way() {
    let free = test_model::model();
    let text = words(&free, RowId::PrintScreen, Catalog::english());
    assert_eq!(text.help, "Print Screen opens Hexsnap.");
    assert!(!text.disabled() && text.waits.is_none());
    assert!(!row_shown(&free, Page::ScreenTools, 0, RowId::PrintScreenWindows), "nothing to open while it is free");

    let mut view = view_of(free);
    let (words_on, on) = change(view.activate(Target::Toggle(RowId::PrintScreen), Instant::now()).action);
    assert_eq!((words_on.as_str(), on), ("Use Print Screen on", HexsnapKey::PrintScreen.operation("true")));
    let mut switched = view_of(model_with(|model| model.screen_tools.snap.settings.capture.print_screen = true));
    assert!(switched.toggled(RowId::PrintScreen));
    let (words_off, off) = change(switched.activate(Target::Toggle(RowId::PrintScreen), Instant::now()).action);
    assert_eq!((words_off.as_str(), off), ("Use Print Screen off", HexsnapKey::PrintScreen.operation("false")));
}

#[test]
fn every_switch_and_choice_writes_hexsnap_s_key_and_the_option_chosen_already_writes_nothing() {
    let mut view = view_of(test_model::model());
    let now = Instant::now();
    let switches = [
        (RowId::SaveCaptures, HexsnapKey::Save, "false"),
        (RowId::FindControls, HexsnapKey::FindControls, "true"),
        (RowId::HexsnapSnapToEdges, HexsnapKey::Snap, "false"),
        (RowId::Pointer, HexsnapKey::Pointer, "false"),
        (RowId::Clicks, HexsnapKey::Clicks, "true"),
    ];
    for (row, key, value) in switches {
        let (_, operation) = change(view.activate(Target::Toggle(row), now).action);
        assert_eq!(operation, key.operation(value), "{row:?}");
    }
    let (words, _) = change(view.activate(Target::Toggle(RowId::Clicks), now).action);
    assert_eq!(words, "Show clicks on", "the Undo step names the row");
    let (words, operation) = change(view.activate(Target::Segment(RowId::SnipOpens, 1), now).action);
    assert_eq!((words.as_str(), operation), ("Snip opens to Snipping Tool", HexsnapKey::SnipOpens.operation(SnipOpens::Windows.token())));
    assert_eq!(view.activate(Target::Segment(RowId::SnipOpens, 0), now).action, SettingsAction::None, "Hexsnap is chosen already");
}

#[test]
fn the_snapping_row_shows_the_mode_the_bar_remembers_and_says_so_in_both_languages() {
    let on = test_model::model();
    let off = model_with(|model| model.screen_tools.snap.settings.capture.snap = false);
    assert!(view_of(on.clone()).toggled(RowId::HexsnapSnapToEdges), "on until the file says otherwise");
    assert!(!view_of(off).toggled(RowId::HexsnapSnapToEdges), "the file's mode, set from the bar, shows here");
    let english = words(&on, RowId::HexsnapSnapToEdges, Catalog::english());
    assert_eq!(english.label, "Snap to edges");
    assert_eq!(english.help, "A drawn or moved area pulls to nearby edges. Ctrl flips it once.");
    let french = words(&on, RowId::HexsnapSnapToEdges, Catalog::bundled("fr").expect("bundled"));
    assert_eq!(french.label, "Magn\u{e9}tisme des bords");
    assert!(french.help.starts_with("Une zone trac\u{e9}e ou d\u{e9}plac\u{e9}e"), "{}", french.help);
    let (words_on, operation) = change(view_of(model_with(|model| model.screen_tools.snap.settings.capture.snap = false))
        .activate(Target::Toggle(RowId::HexsnapSnapToEdges), Instant::now())
        .action);
    assert_eq!((words_on.as_str(), operation), ("Snap to edges on", HexsnapKey::Snap.operation("true")));
}

/// A model whose recordings can take the system's sound, and the microphone
/// as `microphone`.
fn offering(microphone: MicrophoneAccess) -> SettingsModel {
    model_with(|model| model.screen_tools.snap.sound = SoundOffer { microphone, system_sound: true })
}

#[test]
fn the_microphone_row_is_live_when_ready_and_says_why_it_waits_when_blocked_or_absent() {
    let french = Catalog::bundled("fr").expect("bundled");
    let ready = words(&offering(MicrophoneAccess::Ready), RowId::Microphone, Catalog::english());
    assert!(!ready.disabled() && ready.help == "Starts each recording with the microphone on.");
    for (microphone, english) in [
        (MicrophoneAccess::Blocked, "Windows' privacy settings keep apps from the microphone."),
        (MicrophoneAccess::Absent, "No microphone found."),
    ] {
        let model = offering(microphone);
        let text = words(&model, RowId::Microphone, Catalog::english());
        assert!(text.disabled() && text.waits.is_some_and(|waits| waits.holds), "{microphone:?}");
        assert_eq!(text.help, english, "the reason stands in for the help");
        assert_ne!(words(&model, RowId::Microphone, french).help, english, "{microphone:?} is said in French too");
        assert!(!words(&model, RowId::SystemSound, Catalog::english()).disabled(), "the system's sound stays live");
    }
    let nothing = model_with(|model| model.screen_tools.snap.sound = SoundOffer::default());
    assert_eq!(words(&nothing, RowId::SystemSound, Catalog::english()).help, "Comes with a later update.");
    assert!(!words(&test_model::model(), RowId::Pointer, Catalog::english()).disabled(), "the pointer is not waiting");
}

#[test]
fn the_folder_rows_name_where_they_save_now_and_their_buttons_pick_a_folder() {
    let model = model_with(|model| {
        model.screen_tools.snap.save_folder = r"C:\Users\Sam\Pictures\Screenshots".to_owned();
        model.screen_tools.snap.record_folder = r"C:\Users\Sam\Videos\Screen Recordings".to_owned();
    });
    let catalog = Catalog::english();
    assert_eq!(
        words(&model, RowId::SaveFolder, catalog).help,
        r"Where captures are saved: C:\Users\Sam\Pictures\Screenshots"
    );
    assert!(help(&model, RowId::RecordFolder, catalog).is_some_and(|help| help.ends_with(r"Videos\Screen Recordings")));
    assert_eq!(words(&test_model::model(), RowId::SaveFolder, catalog).help, "Where captures are saved.", "unknown: the plain help");
    let mut view = view_of(model);
    let now = Instant::now();
    assert_eq!(view.activate(Target::Button(RowId::SaveFolder), now).action, SettingsAction::PickSnapFolder { recordings: false });
    assert_eq!(view.activate(Target::Button(RowId::RecordFolder), now).action, SettingsAction::PickSnapFolder { recordings: true });
}

#[test]
fn the_countdown_names_its_steps_and_a_value_of_the_person_s_own_takes_the_last_choice() {
    let now = Instant::now();
    let mut view = view_of(test_model::model());
    assert_eq!(view.chosen(RowId::Countdown), Some(1), "3 s");
    let (words, operation) = change(view.activate(Target::Segment(RowId::Countdown, 3), now).action);
    assert_eq!((words.as_str(), operation), ("Countdown to 10 s", countdown_operation(10)));
    let (_, off) = change(view.activate(Target::Segment(RowId::Countdown, 0), now).action);
    assert_eq!(off, countdown_operation(0));
    assert_eq!(view.activate(Target::Segment(RowId::Countdown, 1), now).action, SettingsAction::None, "3 s is chosen already");

    let own = model_with(|model| model.screen_tools.snap.settings.record.countdown = 12);
    assert_eq!(view_of(own.clone()).chosen(RowId::Countdown), Some(4));
    assert!(countdown_field_shown(&own) && !countdown_field_shown(&test_model::model()));
    let labels = match spec_of(RowId::Countdown).map(|spec| spec.control) {
        Some(Control::Segmented(labels)) => labels,
        other => panic!("{other:?}"),
    };
    let english = option_names(&own, RowId::Countdown, labels, Catalog::english());
    assert_eq!(english, ["Off", "3 s", "5 s", "10 s", "12 s"]);
    let french = option_names(&test_model::model(), RowId::Countdown, labels, Catalog::bundled("fr").expect("bundled"));
    assert_eq!(french, ["Aucun", "3\u{a0}s", "5\u{a0}s", "10\u{a0}s", "Autre..."], "French keeps a unit beside its number");
    assert_eq!(option_names(&test_model::model(), RowId::Countdown, labels, Catalog::english())[4], "Other...");
}

#[test]
fn the_other_choice_opens_the_field_and_it_takes_whole_seconds_from_0_to_30_only() {
    let now = Instant::now();
    let mut view = view_of(test_model::model());
    let opened = view.activate(Target::Segment(RowId::Countdown, 4), now);
    assert_eq!(opened.action, SettingsAction::None);
    assert!(view.model.screen_tools.snap.countdown_field && view.field.as_ref().is_some_and(|field| field.row == Some(RowId::Countdown)));

    let refused = view.apply_countdown_field("45").expect("said");
    assert_eq!(refused.action, SettingsAction::None);
    assert!(view.note.as_ref().is_some_and(|(row, _)| *row == RowId::Countdown), "refused under the row");
    assert!(view.model.screen_tools.snap.countdown_field, "the field stays");
    for text in ["31", "soon", "-1", "2.5"] {
        assert!(view.apply_countdown_field(text).is_some_and(|outcome| outcome.action == SettingsAction::None), "{text}");
    }

    let set = view.apply_countdown_field(" 12 ").expect("applied");
    let (words, operation) = change(set.action);
    assert_eq!((words.as_str(), operation), ("Countdown to 12", countdown_operation(12)));
    assert!(!view.model.screen_tools.snap.countdown_field);
    let same = view_of(model_with(|model| model.screen_tools.snap.settings.record.countdown = 12)).apply_countdown_field("12");
    assert!(same.is_none(), "the value that stands changes nothing");
    let top = view.apply_countdown_field("30").expect("applied");
    assert_eq!(change(top.action).1, countdown_operation(30));
}

#[test]
fn the_open_field_survives_a_fresh_model_while_it_holds_the_focus_and_goes_with_esc() {
    let mut view = view_of(test_model::model());
    view.activate(Target::Segment(RowId::Countdown, 4), Instant::now());
    view.set_model(test_model::model());
    assert!(view.model.screen_tools.snap.countdown_field, "the refresh did not close it");
    assert!(view.field.as_ref().is_some_and(|field| field.row == Some(RowId::Countdown)));
    view.cancel_field();
    view.set_model(test_model::model());
    assert!(!view.model.screen_tools.snap.countdown_field, "Esc closed it for good");
}

#[test]
fn a_refused_folder_is_said_as_refused_and_not_as_where_captures_are_saved() {
    let model = model_with(|model| {
        model.screen_tools.snap.save_folder = "relative".to_owned();
        model.screen_tools.snap.save_folder_refused = true;
        model.screen_tools.snap.record_folder = r"C:\Clips".to_owned();
    });
    let catalog = Catalog::english();
    assert_eq!(words(&model, RowId::SaveFolder, catalog).help, "Not usable, so captures go to Screenshots: relative");
    assert_eq!(words(&model, RowId::RecordFolder, catalog).help, r"Recordings are saved here as MP4: C:\Clips", "each row for itself");
}

#[test]
fn the_sound_switches_draw_off_while_they_wait_whatever_the_file_says() {
    let mut model = model_with(|model| {
        model.screen_tools.snap.settings.record.microphone = true;
        model.screen_tools.snap.settings.record.system_sound = true;
    });
    model.screen_tools.snap.sound = SoundOffer { microphone: MicrophoneAccess::Absent, system_sound: false };
    let view = view_of(model.clone());
    assert!(!view.toggled(RowId::Microphone) && !view.toggled(RowId::SystemSound));
    model.screen_tools.snap.sound = SoundOffer::UNREAD;
    let unread = view_of(model.clone());
    assert!(unread.toggled(RowId::Microphone), "before the devices are read: the file, and no claim");
    assert_eq!(words(&model, RowId::Microphone, Catalog::english()).help, "Starts each recording with the microphone on.");
    model.screen_tools.snap.sound = SoundOffer { microphone: MicrophoneAccess::Blocked, system_sound: true };
    let blocked = view_of(model.clone());
    assert!(blocked.toggled(RowId::SystemSound), "once its track can be recorded the file shows");
    assert!(!blocked.toggled(RowId::Microphone), "Windows blocks the microphone");
    model.screen_tools.snap.sound.microphone = MicrophoneAccess::Ready;
    let mut live = view_of(model);
    assert!(live.toggled(RowId::Microphone), "the microphone's track can be recorded");
    let (_, off) = change(live.activate(Target::Toggle(RowId::Microphone), Instant::now()).action);
    assert_eq!(off, HexsnapKey::Microphone.operation("false"));
}

#[test]
fn the_shortcut_row_is_recorded_here_and_reads_hexsnap_s_chord() {
    let chord = HotkeyChord { control: true, alt: false, shift: true, key: crate::config::HotkeyKey::Function(9) };
    let view = view_of(model_with(|model| model.screen_tools.snap.settings.capture.hotkey = HotkeySetting::Chord(chord)));
    assert_eq!(spec_of(RowId::SnapHotkey).map(|spec| spec.control), Some(Control::Hotkey));
    assert_eq!(view.hotkey_target(RowId::SnapHotkey), Some(HotkeyTarget::Snap));
    assert_eq!(view.hotkey_of(RowId::SnapHotkey), HotkeySetting::Chord(chord));
    assert_eq!(view_of(test_model::model()).hotkey_of(RowId::SnapHotkey), HotkeySetting::Off, "none by default");
}

#[test]
fn the_recording_group_opens_with_its_note_and_the_hexsnap_group_with_none() {
    let model = test_model::model();
    let note = super::row_rule::group_condition(&model, Page::ScreenTools, RowId::RecordFolder).expect("a note");
    assert_eq!(note.text, copy::RECORD_GROUP_NOTE);
    for row in [RowId::SnapHotkey, RowId::PrintScreen, RowId::Countdown] {
        assert_eq!(super::row_rule::group_condition(&model, Page::ScreenTools, row), None, "{row:?}");
    }
}
