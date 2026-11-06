//! The settings app's commits to the side files, on scratch files: a ruler
//! key lands in Hexspan's store and through Hexspan's writer in its file, a
//! picker key in Hexpick's, a change of both is split between them, and the
//! tools read the ruler from Hexspan's store, never Hexpick's old `[ruler]`.
//! A ruler change made while the start's copy failed holds unsaved, and the
//! copy is tried again before Hexspan's file is first written, so the old
//! keys are never lost.

// -- Crate Imports --
use super::SettingsFile;
use super::side_commit::SidePart;
use crate::app::state::settings_window::SettingsApp;
use crate::config::scratch::ScratchDirectory;
use crate::config::{CopyFormat, HexpickKey, RulerCopy, RulerMode, RulerUnit, SettingsPaths, StoreOperation, operations_by_file};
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

/// Both sides read from scratch files, as the app reads them at startup.
fn sides(hexpick: &SettingsPaths, hexspan: &SettingsPaths) -> SettingsApp {
    let mut app = SettingsApp::default();
    app.load_sides([Some(hexpick.clone()), Some(hexspan.clone())]);
    app
}

/// Commit `operations` as the settings window does.
fn commit(app: &mut SettingsApp, operations: Vec<StoreOperation>) -> Vec<SidePart> {
    let label = Phrase::new(copy::MEASURE_HOTKEY_STEP);
    app.commit_parts(&label, operations_by_file(operations), None, &|| {})
}

/// Stop both writers, which save what they hold, and read both files.
fn saved(app: &mut SettingsApp, (hexpick, hexspan): (&SettingsPaths, &SettingsPaths)) -> [String; 2] {
    (app.hexpick.writer, app.hexspan.writer) = (None, None);
    [hexpick, hexspan].map(|paths| std::fs::read_to_string(&paths.settings_file).unwrap_or_default())
}

#[test]
fn each_key_is_committed_to_its_own_file_and_the_ruler_is_read_from_hexspan_s() {
    let scratch = ScratchDirectory::new("side_commit_routing");
    let (hexpick, hexspan) = (paths(&scratch, "Hexpick"), paths(&scratch, "Hexspan"));
    write(&hexpick, b"[hexpick]\r\nschema = 1\r\n[picker]\r\nzoom = 12\r\n[ruler]\r\nmode = line\r\nunit = px\r\n");
    write(&hexspan, b"[hexspan]\r\nschema = 1\r\n[ruler]\r\nmode = box\r\n");
    let mut app = sides(&hexpick, &hexspan);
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
    let mut app = sides(&hexpick, &hexspan);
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
