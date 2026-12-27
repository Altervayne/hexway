//! The settings app's commits to the side files, on scratch files: a ruler
//! key lands in Hexspan's store and through Hexspan's writer in its file, a
//! picker key in Hexpick's, a change of both is split between them, and the
//! tools read the ruler from Hexspan's store, never Hexpick's old `[ruler]`.
//! A ruler change made while the start's copy failed holds unsaved, and the
//! copy is tried again before Hexspan's file is first written, so the old
//! keys are never lost. A Hexsnap key lands in Hexsnap's file alone, and Undo
//! takes the newest step of any file. A Hexboard key and an exclusion land in
//! Hexboard's file alone, and its rules are read back from it.

// Submodules.
mod answer_tests;

// -- Crate Imports --
use super::{SettingsFile, SideSaved};
use super::order::Held;
use super::side_commit::SidePart;
use super::sides::SIDES;
use crate::app::request_worker::take_outcomes;
use crate::app::state::settings_window::SettingsApp;
use crate::config::scratch::ScratchDirectory;
use crate::config::{
    CopyFormat, HexboardKey, HexpickKey, HexpickSave, HexsnapKey, RulerCopy, RulerMode, RulerUnit, SettingsPaths, SnipOpens,
    StoreOperation, countdown_operation, exclusion_operations, exclusion_record, folder_operation, operations_by_file,
};
use crate::ui::copy::Phrase;
use crate::ui::settings_copy as copy;

fn paths(scratch: &ScratchDirectory, folder: &str) -> SettingsPaths {
    SettingsPaths {
        settings_file: scratch.path.join("Roaming").join(folder).join("settings.ini"),
        backup_directory: Some(scratch.path.join("Local").join(folder).join("backups")),
    }
}

fn write(paths: &SettingsPaths, bytes: &[u8]) {
    std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
    std::fs::write(&paths.settings_file, bytes).unwrap();
}

/// Every side read from scratch files, as the app reads them at startup;
/// Hexsnap's and Hexboard's files are scratch ones of their own, absent unless a
/// test writes them.
fn sides(scratch: &ScratchDirectory, hexpick: &SettingsPaths, hexspan: &SettingsPaths) -> SettingsApp {
    let mut app = SettingsApp::default();
    app.load_sides([hexpick.clone(), hexspan.clone(), paths(scratch, "Hexsnap"), paths(scratch, "Hexboard")].map(Some));
    app
}

/// Commit `operations` as the settings window does.
fn commit(app: &mut SettingsApp, operations: Vec<StoreOperation>) -> Vec<SidePart> {
    let label = Phrase::new(copy::MEASURE_HOTKEY_STEP);
    app.commit_parts(&label, operations_by_file(operations), None, &|| {})
}

/// Stop both writers, which save what they hold, and read both files.
fn saved(app: &mut SettingsApp, (hexpick, hexspan): (&SettingsPaths, &SettingsPaths)) -> [String; 2] {
    (app.hexpick.writer, app.hexspan.writer, app.hexsnap.writer) = (None, None, None);
    [hexpick, hexspan].map(|paths| std::fs::read_to_string(&paths.settings_file).unwrap_or_default())
}

#[test]
fn a_side_says_whether_its_file_holds_what_was_changed() {
    let record = exclusion_record("vault.exe").expect("a program");
    let scratch = ScratchDirectory::new("side_saved");
    let mut app = sides(&scratch, &paths(&scratch, "Hexpick"), &paths(&scratch, "Hexspan"));
    assert_eq!(app.hexboard.saved(&record, None), SideSaved::Saved);
    commit(&mut app, exclusion_operations(&[], "vault.exe", None).expect("a program"));
    assert_eq!(app.hexboard.saved(&record, None), SideSaved::OnItsWay);
    // Stopped, the writer has saved and reported it.
    app.hexboard.writer = None;
    for outcome in take_outcomes(&app.hexboard.outcomes) {
        let HexpickSave::Saved { revision, bytes } = outcome else { panic!("{outcome:?}") };
        app.hexboard.session.as_mut().expect("read").saved(revision, bytes);
    }
    assert_eq!(app.hexboard.saved(&record, None), SideSaved::Saved);

    let scratch = ScratchDirectory::new("side_newer");
    write(&paths(&scratch, "Hexboard"), b"[hexboard]\r\nschema = 9999\r\n");
    let mut app = sides(&scratch, &paths(&scratch, "Hexpick"), &paths(&scratch, "Hexspan"));
    let part = commit(&mut app, exclusion_operations(&[], "vault.exe", None).expect("a program"));
    assert!(part[0].not_saved.is_some() && app.hexboard.exclusions().len() == 1, "it holds all the same");
    assert_eq!(app.hexboard.saved(&record, None), SideSaved::Unsaved);
}

#[test]
fn a_save_given_up_is_told_only_of_the_changes_it_held() {
    let scratch = ScratchDirectory::new("side_given_up");
    let mut app = sides(&scratch, &paths(&scratch, "Hexpick"), &paths(&scratch, "Hexspan"));
    let vault = exclusion_record("vault.exe").expect("a program");
    let setting = HexboardKey::MaxItems.operation("40");
    // Revision 1 sets another setting, 2 leaves the app out, 3 is another again.
    commit(&mut app, vec![setting.clone()]);
    commit(&mut app, exclusion_operations(&[], "vault.exe", None).expect("a program"));
    let told = |app: &SettingsApp, given_up| (app.hexboard.saved(setting.subject(), given_up), app.hexboard.saved(&vault, given_up));
    assert_eq!(told(&app, Some(1)), (SideSaved::OnItsWay, SideSaved::OnItsWay), "the next save holds both");
    assert_eq!(told(&app, Some(2)), (SideSaved::Unsaved, SideSaved::Unsaved));

    let bytes = app.hexboard.session.as_mut().expect("read").snapshot_unsaved().snapshot.expect("owed").bytes;
    app.hexboard.session.as_mut().expect("read").saved(2, bytes);
    commit(&mut app, vec![HexboardKey::MaxItems.operation("50")]);
    assert_eq!(told(&app, Some(3)), (SideSaved::Unsaved, SideSaved::Saved), "the app was saved before");
}

#[test]
fn each_key_is_committed_to_its_own_file_and_the_ruler_is_read_from_hexspan_s() {
    let scratch = ScratchDirectory::new("side_commit_routing");
    let (hexpick, hexspan) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"));
    write(&hexpick, b"[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 12\r\n[ruler]\r\nmode = line\r\nunit = px\r\n");
    write(&hexspan, b"[hexspan]\r\nschema = 1\r\n[ruler]\r\nmode = box\r\n");
    let mut app = sides(&scratch, &hexpick, &hexspan);
    assert_eq!(app.hexspan.copy_owed, None, "Hexspan's file exists: nothing is owed");
    let read = app.hexpick_settings();
    assert_eq!((read.picker.zoom, read.ruler.mode), (12, RulerMode::Box), "the ruler from Hexspan's, not Hexpick's [ruler]");

    let ruler = commit(&mut app, vec![HexpickKey::RulerUnit.operation("dip")]);
    assert!(matches!(&ruler[..], [SidePart { file: SettingsFile::Hexspan, recorded: Some(_), started: Some(_), .. }]), "{ruler:?}");
    assert!(app.hexpick.writer.is_none(), "Hexpick's writer is not started for a ruler key");
    assert_eq!(app.hexpick_settings().ruler.unit, RulerUnit::Dip, "the tools follow Hexspan's store");
    assert_eq!(app.hexpick.settings().ruler.unit, RulerUnit::Px, "Hexpick's store is untouched");

    let picker = commit(&mut app, vec![HexpickKey::CopyFormat.operation("hsl")]);
    assert!(matches!(&picker[..], [SidePart { file: SettingsFile::Hexpick, recorded: Some(_), started: Some(_), .. }]), "{picker:?}");
    assert_eq!(app.hexpick_settings().picker.copy_format, CopyFormat::Hsl);

    let both = commit(&mut app, vec![HexpickKey::RulerMode.operation("line"), HexpickKey::Zoom.operation("8")]);
    let files: Vec<SettingsFile> = both.iter().map(|part| part.file).collect();
    assert_eq!(files, [SettingsFile::Hexpick, SettingsFile::Hexspan], "split, one step in each");
    assert_eq!((app.hexpick_settings().picker.zoom, app.hexpick_settings().ruler.mode), (8, RulerMode::Line));

    let [hexpick_text, hexspan_text] = saved(&mut app, (&hexpick, &hexspan));
    assert!(hexspan_text.contains("unit = dip") && hexspan_text.contains("mode = line"), "{hexspan_text}");
    assert!(!hexspan_text.contains("copy_format") && !hexspan_text.contains("zoom"), "{hexspan_text}");
    assert!(hexpick_text.contains("copy_format = hsl") && hexpick_text.contains("zoom = 8"), "{hexpick_text}");
    assert!(hexpick_text.contains("[ruler]\r\nmode = line\r\nunit = px\r\n"), "Hexpick's [ruler] is never written: {hexpick_text}");
}

#[test]
fn a_ruler_change_waits_for_the_copy_that_failed_and_the_old_keys_are_never_lost() {
    let scratch = ScratchDirectory::new("side_commit_copy_owed");
    let (hexpick, hexspan) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"));
    write(&hexpick, &[0xFF, 0xFE, 0x00, 0x00]);
    let mut app = sides(&scratch, &hexpick, &hexspan);
    assert!(matches!(app.hexspan.copy_owed, Some(RulerCopy::Unreadable(_))), "the start's copy failed");

    let held = commit(&mut app, vec![HexpickKey::RulerUnit.operation("dip")]);
    assert!(matches!(&held[..], [SidePart { copy_failed: Some(RulerCopy::Unreadable(_)), started: None, .. }]), "{held:?}");
    assert_eq!(app.hexpick_settings().ruler.unit, RulerUnit::Dip, "the change holds in the store");
    assert!(app.hexspan.writer.is_none() && !hexspan.settings_file.exists(), "no Hexspan file without the old keys");

    // The person mends Hexpick's file; the next ruler change copies first.
    write(&hexpick, b"[hexpick]\r\nschema = 1\r\n[ruler]\r\nmode = box\r\nhotkey = alt+shift+m\r\n");
    let landed = commit(&mut app, vec![HexpickKey::Snap.operation("false")]);
    assert!(matches!(&landed[..], [SidePart { copy_failed: None, started: Some(_), .. }]), "{landed:?}");
    assert_eq!(app.hexspan.copy_owed, None, "copied: nothing is owed");
    let settings = app.hexpick_settings().ruler;
    assert_eq!((settings.mode, settings.unit, settings.snap), (RulerMode::Box, RulerUnit::Dip, false), "both kept");

    let [_, hexspan_text] = saved(&mut app, (&hexpick, &hexspan));
    for line in ["[hexspan]", "mode = box", "hotkey = alt+shift+m", "unit = dip", "snap = false"] {
        assert!(hexspan_text.contains(line), "{line}: {hexspan_text}");
    }
}

/// Every file's history as the order reads it: Hexway's own, then each side's.
fn held_of(app: &SettingsApp) -> Vec<Held<'_>> {
    let own = (SettingsFile::Hexway, app.history.counts(), app.history.ids());
    let sides = SIDES.iter().filter_map(|file| app.side(*file).map(|side| (*file, side.history.counts(), side.history.ids())));
    std::iter::once(own).chain(sides).collect()
}

#[test]
fn a_hexsnap_change_lands_in_hexsnap_s_scratch_file_alone_and_keeps_the_lines_it_does_not_edit() {
    let scratch = ScratchDirectory::new("side_commit_hexsnap");
    let (hexpick, hexspan, hexsnap) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"), paths(&scratch, "Hexsnap"));
    let (pick_text, span_text) = (b"[hexpick]\r\nschema = 1\r\n", b"[hexspan]\r\nschema = 1\r\n");
    write(&hexpick, pick_text);
    write(&hexspan, span_text);
    write(&hexsnap, b"; mine\r\n[hexsnap]\r\nschema = 1\r\n[capture]\r\nsave = true\r\nmystery = 1\r\n");
    let mut app = sides(&scratch, &hexpick, &hexspan);

    let operations = vec![
        HexsnapKey::Save.operation("false"),
        HexsnapKey::PrintScreen.operation("true"),
        HexsnapKey::SnipOpens.operation("windows"),
        countdown_operation(12),
        folder_operation(Some(r"D:\Shots")),
    ];
    let parts = commit(&mut app, operations);
    assert!(matches!(&parts[..], [SidePart { file: SettingsFile::Hexsnap, recorded: Some(_), started: Some(_), .. }]), "{parts:?}");
    assert!(app.hexpick.writer.is_none() && app.hexspan.writer.is_none(), "the other writers never start");
    let read = app.hexsnap_settings();
    assert!(!read.capture.save && read.capture.print_screen && read.capture.snip_opens == SnipOpens::Windows);
    assert_eq!((read.record.countdown, read.save_folder.as_deref()), (12, Some(r"D:\Shots")));
    assert_eq!(app.hexpick_settings(), crate::config::HexpickSettings::default(), "no key of Hexpick's or Hexspan's moved");

    app.hexsnap.writer = None;
    let text = std::fs::read_to_string(&hexsnap.settings_file).unwrap();
    for line in ["; mine", "mystery = 1", "save = false", "print_screen = true", "snip_opens = windows", "countdown = 12", r"folder = D:\Shots"] {
        assert!(text.contains(line), "{line}: {text}");
    }
    assert!(!text.contains("[hexpick]") && !text.contains("[hexway]"), "{text}");
    assert_eq!(std::fs::read(&hexpick.settings_file).unwrap(), pick_text, "Hexpick's file is untouched");
    assert_eq!(std::fs::read(&hexspan.settings_file).unwrap(), span_text, "Hexspan's file is untouched");

    let cleared = commit(&mut app, vec![HexsnapKey::Hotkey.removal(), folder_operation(None)]);
    assert!(matches!(&cleared[..], [SidePart { file: SettingsFile::Hexsnap, .. }]));
    assert_eq!(app.hexsnap_settings().save_folder, None, "the folder is taken away, not blanked");
}

#[test]
fn a_magnet_flip_is_remembered_in_its_own_tool_s_file_and_both_tools_read_it_back_on_a_new_start() {
    let scratch = ScratchDirectory::new("side_commit_magnet");
    let (hexpick, hexspan, hexsnap) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"), paths(&scratch, "Hexsnap"));
    write(&hexpick, b"[hexpick]\r\nschema = 1\r\n");
    write(&hexspan, b"[hexspan]\r\nschema = 1\r\n");
    write(&hexsnap, b"[hexsnap]\r\nschema = 1\r\n");
    let mut app = sides(&scratch, &hexpick, &hexspan);
    assert!(app.hexpick_settings().ruler.snap && app.hexsnap_settings().capture.snap, "both open on");

    let span = commit(&mut app, vec![HexpickKey::Snap.operation("false")]);
    assert!(matches!(&span[..], [SidePart { file: SettingsFile::Hexspan, recorded: Some(_), .. }]), "{span:?}");
    assert!(!app.hexpick_settings().ruler.snap && app.hexsnap_settings().capture.snap, "Hexspan's mode alone moved");
    let snap = commit(&mut app, vec![HexsnapKey::Snap.operation("false")]);
    assert!(matches!(&snap[..], [SidePart { file: SettingsFile::Hexsnap, recorded: Some(_), .. }]), "{snap:?}");
    assert!(!app.hexsnap_settings().capture.snap, "the row reads what the button wrote");

    (app.hexpick.writer, app.hexspan.writer, app.hexsnap.writer) = (None, None, None);
    let started = sides(&scratch, &hexpick, &hexspan);
    assert!(!started.hexpick_settings().ruler.snap, "a new start reads Hexspan's file");
    assert!(!started.hexsnap_settings().capture.snap, "and Hexsnap's");
    let text = std::fs::read_to_string(&hexsnap.settings_file).unwrap();
    assert!(text.contains("[capture]") && text.contains("snap = false"), "{text}");
}

#[test]
fn a_hexboard_change_lands_in_hexboard_s_scratch_file_alone() {
    let scratch = ScratchDirectory::new("side_commit_hexboard");
    let (hexpick, hexspan, hexboard) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"), paths(&scratch, "Hexboard"));
    let mut app = sides(&scratch, &hexpick, &hexspan);
    assert!(!app.hexboard.board_settings().capture && app.hexboard.exclusions().is_empty(), "off until turned on");

    let mut operations = exclusion_operations(&[], "keys.exe", None).unwrap();
    operations.push(HexboardKey::Capture.operation("true"));
    let parts = commit(&mut app, operations);
    assert!(matches!(&parts[..], [SidePart { file: SettingsFile::Hexboard, recorded: Some(_), started: Some(_), .. }]), "{parts:?}");
    assert!(app.hexpick.writer.is_none() && app.hexspan.writer.is_none() && app.hexsnap.writer.is_none());
    assert!(app.hexboard.board_settings().capture);
    assert_eq!(app.hexboard.exclusions()[0].process, "keys.exe");

    app.hexboard.writer = None;
    let text = std::fs::read_to_string(&hexboard.settings_file).unwrap();
    assert!(text.contains("[hexboard]") && text.contains("capture = true") && text.contains("process = keys.exe"), "{text}");
    assert!(!hexpick.settings_file.exists() && !hexspan.settings_file.exists(), "no other file is made");
}

#[test]
fn undo_takes_the_newest_step_of_any_of_the_four_files_in_the_order_they_were_made() {
    let scratch = ScratchDirectory::new("side_commit_undo_four");
    let (hexpick, hexspan) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"));
    write(&hexpick, b"[hexpick]\r\nschema = 1\r\n");
    write(&hexspan, b"[hexspan]\r\nschema = 1\r\n");
    let mut app = sides(&scratch, &hexpick, &hexspan);
    let made = [
        (SettingsFile::Hexsnap, HexsnapKey::Save.operation("false")),
        (SettingsFile::Hexpick, HexpickKey::Zoom.operation("12")),
        (SettingsFile::Hexspan, HexpickKey::RulerUnit.operation("dip")),
        (SettingsFile::Hexsnap, HexsnapKey::Pointer.operation("false")),
    ];
    for (file, operation) in made.clone() {
        let parts = commit(&mut app, vec![operation]);
        assert!(matches!(&parts[..], [part] if part.file == file && part.recorded.is_some()), "{parts:?}");
    }
    let mut walked = Vec::new();
    loop {
        let next = app.hexpick.order.next_trimmed(true, &held_of(&app));
        let Some(file) = next else { break };
        let side = app.side_mut(file).expect("a side file");
        let step = side.history.take_undo().expect("a step to take");
        side.history.undone(step);
        app.hexpick.order.walked(file, true);
        walked.push(file);
    }
    let expected: Vec<SettingsFile> = made.iter().rev().map(|(file, _)| *file).collect();
    assert_eq!(walked, expected, "newest first across the files, Hexsnap's two apart");
    app.hexpick.writer = None;
    app.hexspan.writer = None;
    app.hexsnap.writer = None;
}
