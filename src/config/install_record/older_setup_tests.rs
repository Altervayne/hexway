//! `install.ini` between Setups of different ages, on scratch folders: a
//! module that is part of Hexway's own program reads back as written, a writer that knows three
//! modules keeps the fourth's section and the modules offered, and a record
//! of an older Setup names none offered.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::module_set::{Module, ModuleSet};
use super::record_write::{record_operations, write_operations};
use super::{
    HEXBOARD_PROGRAM, InstallRecord, InstallRecordRead, KEY_MODULES_OFFERED, MODULE_PROGRAMS, ProgramRecord,
    load_install_record, save_install_record,
};
use crate::config::scratch::ScratchDirectory;
use crate::config::settings::StoreOperation;

fn program(token: &str, version: &str, file: &str) -> ProgramRecord {
    ProgramRecord {
        token: token.to_owned(),
        version: version.to_owned(),
        settings_schema: 1,
        files: vec![file.to_owned()],
        sha256: "ab".repeat(32),
        ..ProgramRecord::default()
    }
}

/// An install of `version` with Hexpick and Hexboard, both offered.
fn with_hexboard(version: &str) -> InstallRecord {
    InstallRecord {
        schema: 1,
        folder: Some(r"D:\Apps\Hexway".to_owned()),
        version: version.to_owned(),
        modules_offered: vec!["hexpick".to_owned(), "hexboard".to_owned()],
        programs: vec![
            program("hexway", version, "hexway.exe"),
            program("hexpick", version, "hexpick.exe"),
            program("hexboard", version, "hexway.exe"),
        ],
        ..InstallRecord::default()
    }
}

fn read(path: &Path) -> InstallRecord {
    match load_install_record(path) {
        InstallRecordRead::Here { record, refused_names } => {
            assert!(refused_names.is_empty(), "{refused_names:?}");
            record
        }
        other => panic!("not read: {other:?}"),
    }
}

/// Save `record` as a Setup that knows Hexpick, Hexsnap and Hexspan does: it
/// never names the modules offered, and it sets a program's version, files and
/// hash even when they are blank.
fn save_as_an_older_setup(path: &Path, record: &InstallRecord) -> Result<(), String> {
    let mut operations = record_operations(record, &MODULE_PROGRAMS[..3]).expect("writable");
    operations.retain(|operation| match operation {
        StoreOperation::SetKey { key, .. } | StoreOperation::RemoveKey { key, .. } => key != KEY_MODULES_OFFERED,
        _ => true,
    });
    for operation in &mut operations {
        if let StoreOperation::RemoveKey { section, key } = operation {
            if section != "install" && ["version", "files", "sha256"].contains(&key.as_str()) {
                *operation = StoreOperation::SetKey { section: section.clone(), key: key.clone(), value: String::new() };
            }
        }
    }
    write_operations(path, &operations)
}

#[test]
fn a_module_of_hexway_s_own_program_is_written_as_its_own_section_and_reads_back_the_same() {
    let folder = ScratchDirectory::new("install_record_no_file");
    let path = folder.path.join("install.ini");
    let record = with_hexboard("1.4.0");
    save_install_record(&path, &record).expect("saved");
    let text = std::fs::read_to_string(&path).expect("text");
    assert!(text.contains("[program.hexboard]") && text.contains("modules_offered = hexpick, hexboard"), "{text}");
    assert_eq!(read(&path), record);
    assert!(read(&path).lists(&HEXBOARD_PROGRAM));
    save_install_record(&path, &read(&path)).expect("saved again");
    assert_eq!(std::fs::read_to_string(&path).expect("text"), text, "written again, not a byte moves");
    assert_eq!(ModuleSet::of(&read(&path)), ModuleSet::NONE.with(Module::Hexpick).with(Module::Hexboard));
}

#[test]
fn taking_hexboard_away_drops_its_section_alone_and_keeps_what_was_offered() {
    let folder = ScratchDirectory::new("install_record_no_file_removed");
    let path = folder.path.join("install.ini");
    save_install_record(&path, &with_hexboard("1.4.0")).expect("saved");
    let mut without = with_hexboard("1.4.0");
    without.programs.retain(|program| program.token != "hexboard");
    save_install_record(&path, &without).expect("saved");
    assert!(!std::fs::read_to_string(&path).expect("text").contains("[program.hexboard]"));
    assert_eq!(read(&path), without);
}

#[test]
fn an_older_setup_keeps_the_section_and_the_offer_it_does_not_know() {
    let folder = ScratchDirectory::new("install_record_older_setup");
    let path = folder.path.join("install.ini");
    save_install_record(&path, &with_hexboard("1.4.0")).expect("saved");
    // Its record holds a program it does not carry as it read it; a module of
    // its own, unticked, still goes.
    let mut older = with_hexboard("1.3.2");
    older.programs.retain(|program| program.token != "hexpick");
    older.programs[1].version = "1.4.0".to_owned();
    save_as_an_older_setup(&path, &older).expect("saved");
    let after = read(&path);
    assert_eq!(after.version, "1.3.2");
    assert!(after.lists(&HEXBOARD_PROGRAM) && after.programs.iter().all(|program| program.token != "hexpick"));
    assert_eq!(after.modules_offered, ["hexpick", "hexboard"], "a key it does not know stays");
    // One that lists only its own programs leaves the section all the same.
    older.programs.truncate(1);
    save_as_an_older_setup(&path, &older).expect("saved");
    assert!(read(&path).lists(&HEXBOARD_PROGRAM), "it never removes a section it cannot name");
}

#[test]
fn a_record_of_an_older_setup_offers_nothing_and_a_word_that_is_no_token_is_left_out() {
    let folder = ScratchDirectory::new("install_record_offered");
    let path = folder.write("install.ini", b"[install]\r\nschema = 1\r\nversion = 1.3.2\r\n");
    assert!(read(&path).modules_offered.is_empty());
    let path = folder.write("install.ini", b"[install]\r\nmodules_offered = Hexpick,, ..\\x, hexboard\r\n");
    assert_eq!(read(&path).modules_offered, ["hexpick", "hexboard"]);
    let whole = with_hexboard("1.4.0");
    let bad = InstallRecord { modules_offered: vec!["a b".to_owned()], ..whole };
    assert!(save_install_record(&path, &bad).is_err(), "never written");
}

#[test]
fn a_blank_key_stops_an_older_setup_and_not_this_one() {
    let folder = ScratchDirectory::new("install_record_blank_key");
    let path = folder.path.join("install.ini");
    let mut blank = with_hexboard("1.4.0");
    blank.programs[2].files.clear();
    blank.programs[2].sha256.clear();
    save_install_record(&path, &blank).expect("left out, not refused");
    assert_eq!(read(&path), blank);
    assert!(save_as_an_older_setup(&path, &read(&path)).is_err(), "so a section names Hexway's program and its hash");
    save_install_record(&path, &with_hexboard("1.4.0")).expect("saved");
    save_as_an_older_setup(&path, &read(&path)).expect("saved");
}
