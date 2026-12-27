//! `install.ini` on scratch folders: the round trip, unknown lines kept, every
//! name that could leave its folder refused on read and on write, an install
//! in progress, and the Installed apps entry projected from the record.

// -- Std Imports --
use std::path::Path;

// -- Crate Imports --
use super::{
    AppsEntryValue, InstallRecord, InstallRecordRead, MODULE_PROGRAMS, ProgramRecord, apps_entry_values,
    is_bare_file_name, is_bare_shortcut_name, load_install_record, save_install_record,
};
use crate::config::scratch::ScratchDirectory;

// 2026-10-20T09:14:03Z.
const INSTALLED: i64 = 1_792_487_643;

fn record() -> InstallRecord {
    InstallRecord {
        schema: 1,
        folder: Some(r"D:\Apps\Hexway".to_owned()),
        version: "1.0.0".to_owned(),
        installed_at: Some(INSTALLED),
        updated_at: Some(INSTALLED + 60),
        installing: None,
        language: Some("fr".to_owned()),
        look_for_updates: Some(true),
        modules_offered: vec!["hexpick".to_owned()],
        programs: vec![ProgramRecord {
            token: "hexway".to_owned(),
            version: "1.0.0".to_owned(),
            settings_schema: 1,
            files: vec!["hexway.exe".to_owned(), "hexway-setup.exe".to_owned()],
            shortcuts: vec!["Hexway.lnk".to_owned()],
            desktop: Some("Hexway.lnk".to_owned()),
            sha256: "ab".repeat(32),
        }],
    }
}

#[test]
fn a_module_s_two_start_entries_are_one_key_and_hexway_s_one_entry_is_written_as_before() {
    let folder = ScratchDirectory::new("install_record_module");
    let path = folder.path.join("install.ini");
    let mut both = record();
    both.programs.push(ProgramRecord {
        token: "hexpick".to_owned(),
        version: "1.1.0".to_owned(),
        settings_schema: 1,
        files: vec!["hexpick.exe".to_owned()],
        shortcuts: vec!["Hexpick.lnk".to_owned(), "Hexspan.lnk".to_owned()],
        desktop: None,
        sha256: "cd".repeat(32),
    });
    save_install_record(&path, &both).expect("saved");
    let text = std::fs::read_to_string(&path).expect("text");
    assert!(text.contains("shortcut = Hexpick.lnk, Hexspan.lnk"), "{text}");
    assert!(text.contains("shortcut = Hexway.lnk\r\n"), "an older Setup reads Hexway's as it wrote it: {text}");
    assert_eq!(read(&path).0, both);
    // Unticked: the record no longer lists it, and its section goes.
    save_install_record(&path, &record()).expect("saved");
    let text = std::fs::read_to_string(&path).expect("text");
    assert!(!text.contains("[program.hexpick]") && !text.contains("hexpick.exe"), "{text}");
    assert_eq!(read(&path).0, record());
}

fn read(path: &Path) -> (InstallRecord, Vec<String>) {
    match load_install_record(path) {
        InstallRecordRead::Here { record, refused_names } => (record, refused_names),
        other => panic!("not read: {other:?}"),
    }
}

#[test]
fn a_record_written_reads_back_whole_and_an_absent_one_reads_as_absent() {
    let folder = ScratchDirectory::new("install_record_round_trip");
    let path = folder.path.join("install.ini");
    assert_eq!(load_install_record(&path), InstallRecordRead::Absent);
    save_install_record(&path, &record()).expect("saved");
    assert_eq!(read(&path), (record(), Vec::new()));
    let text = std::fs::read_to_string(&path).expect("text");
    assert!(text.starts_with("; Hexway's installer"), "{text}");
    assert!(text.contains("installed_at = 2026-10-20T09:14:03Z"), "{text}");
    assert!(text.contains("files = hexway.exe, hexway-setup.exe"), "{text}");
    assert!(text.contains(r"folder = D:\Apps\Hexway") && text.contains("desktop = Hexway.lnk"), "{text}");
}

#[test]
fn a_record_of_the_first_installs_reads_as_the_start_menu_only_in_the_default_folder() {
    let folder = ScratchDirectory::new("install_record_first");
    let path = folder.write(
        "install.ini",
        b"[install]\r\nschema = 1\r\nversion = 1.0.0\r\n\r\n[program.hexway]\r\nversion = 1.0.0\r\nfiles = hexway.exe\r\nshortcut = Hexway.lnk\r\n",
    );
    let (first, _) = read(&path);
    assert_eq!(first.folder, None, "no folder: the default one");
    assert_eq!(first.programs[0].shortcuts, ["Hexway.lnk"]);
    assert_eq!(first.programs[0].desktop, None);
}

#[test]
fn a_declined_shortcut_is_absent_and_writing_it_off_takes_the_key_away() {
    let folder = ScratchDirectory::new("install_record_declined");
    let path = folder.path.join("install.ini");
    save_install_record(&path, &record()).expect("saved");
    let mut declined = record();
    declined.programs[0].shortcuts.clear();
    declined.programs[0].desktop = None;
    save_install_record(&path, &declined).expect("saved");
    let text = std::fs::read_to_string(&path).expect("text");
    assert!(!text.contains("shortcut") && !text.contains("desktop"), "{text}");
    assert_eq!(read(&path).0, declined);
}

#[test]
fn a_write_keeps_every_section_and_key_it_does_not_know() {
    let folder = ScratchDirectory::new("install_record_unknown");
    let path = folder.write(
        "install.ini",
        b"; mine\r\n[install]\r\nschema = 1\r\nfuture = yes\r\n\r\n[program.hexlens]\r\nversion = 2.0.0\r\nfiles = hexlens.exe\r\n",
    );
    save_install_record(&path, &record()).expect("saved");
    let text = std::fs::read_to_string(&path).expect("text");
    assert!(text.starts_with("; mine\r\n"), "{text}");
    assert!(text.contains("future = yes"), "{text}");
    let (read_back, _) = read(&path);
    let tokens: Vec<&str> = read_back.programs.iter().map(|program| program.token.as_str()).collect();
    assert_eq!(tokens, ["hexlens", "hexway"], "a program another installer added stays listed");
    assert_eq!(read_back.programs[0].files, ["hexlens.exe"]);
}

#[test]
fn every_name_that_could_leave_its_folder_is_refused() {
    for bad in [
        "", ".", "..", "...", r"..\hexway.exe", "../hexway.exe", r"sub\hexway.exe", "C:hexway.exe", r"C:\x.exe",
        "hexway.exe:stream", "hexway.exe.", " hexway.exe", "hexway.exe ", "nul", "NUL.txt", "com1.exe", "a\tb",
        "a*b", "a?b", "COM0", "lpt0.txt", "COM\u{b9}", "lpt\u{b3}.dat", "com\u{b2} .exe", "CONIN$", "conout$.txt",
        "a,b.exe",
    ] {
        assert!(!is_bare_file_name(bad), "{bad:?}");
    }
    for good in [
        "hexway.exe", "hexway-setup.exe", "Hexway Tools.exe", "nullable.exe", "console.exe", "com10.exe", "computer.exe",
        "lpt.exe", "conin.exe",
    ] {
        assert!(is_bare_file_name(good), "{good:?}");
    }
    assert!(is_bare_shortcut_name("Hexway.lnk") && is_bare_shortcut_name("hexway.LNK"));
    assert!(!is_bare_shortcut_name("Hexway.exe") && !is_bare_shortcut_name(".lnk") && !is_bare_shortcut_name(r"..\Hexway.lnk"));
}

#[test]
fn a_hand_edited_record_keeps_only_its_bare_names_and_reports_the_rest() {
    let folder = ScratchDirectory::new("install_record_refused");
    let path = folder.write(
        "install.ini",
        b"[program.hexway]\r\nfiles = hexway.exe, ..\\..\\Windows\\explorer.exe, C:\\x.exe,, settings.ini\r\nshortcut = ..\\Desktop.lnk\r\ndesktop = C:\\Users\\Public\\Desktop\\Hexway.lnk\r\n\r\n[program.Bad Token]\r\nfiles = evil.exe\r\n",
    );
    let (record, refused) = read(&path);
    assert_eq!(record.programs.len(), 1, "a section with no usable token is no program");
    assert_eq!(record.programs[0].files, ["hexway.exe", "settings.ini"]);
    assert!(record.programs[0].shortcuts.is_empty() && record.programs[0].desktop.is_none());
    assert_eq!(
        refused,
        [r"..\..\Windows\explorer.exe", r"C:\x.exe", r"..\Desktop.lnk", r"C:\Users\Public\Desktop\Hexway.lnk"]
    );
}

#[test]
fn a_record_with_a_bad_name_or_a_broken_value_is_never_written() {
    let folder = ScratchDirectory::new("install_record_write_refused");
    let path = folder.path.join("install.ini");
    let mut bad_file = record();
    bad_file.programs[0].files.push(r"..\escape.exe".to_owned());
    assert!(save_install_record(&path, &bad_file).is_err());
    let mut bad_shortcut = record();
    bad_shortcut.programs[0].shortcuts = vec!["Hexway.exe".to_owned()];
    assert!(save_install_record(&path, &bad_shortcut).is_err());
    let mut bad_desktop = record();
    bad_desktop.programs[0].desktop = Some(r"..\Hexway.lnk".to_owned());
    assert!(save_install_record(&path, &bad_desktop).is_err());
    let mut broken_folder = record();
    broken_folder.folder = Some("D:\\Apps\r\n[program.evil]".to_owned());
    assert!(save_install_record(&path, &broken_folder).is_err());
    let mut broken = record();
    broken.version = "1.0.0\r\n[program.evil]".to_owned();
    assert!(save_install_record(&path, &broken).is_err());
    assert!(!path.exists(), "nothing was written");
}

#[test]
fn an_install_in_progress_reads_as_interrupted_until_the_record_is_exact() {
    let folder = ScratchDirectory::new("install_record_installing");
    let path = folder.path.join("install.ini");
    let mut installing = record();
    installing.installing = Some("1.1.0".to_owned());
    save_install_record(&path, &installing).expect("saved");
    assert!(read(&path).0.interrupted());
    save_install_record(&path, &record()).expect("saved");
    let (exact, _) = read(&path);
    assert!(!exact.interrupted());
    assert!(!std::fs::read_to_string(&path).expect("text").contains("installing"));
}

#[test]
fn a_fresh_install_under_way_has_no_version_yet_and_is_written_all_the_same() {
    let folder = ScratchDirectory::new("install_record_fresh");
    let path = folder.path.join("install.ini");
    let under_way = InstallRecord { version: String::new(), installing: Some("1.0.0".to_owned()), ..record() };
    save_install_record(&path, &under_way).expect("saved");
    let (read_back, _) = read(&path);
    assert!(read_back.interrupted() && read_back.version.is_empty(), "{read_back:?}");
    let text = std::fs::read_to_string(&path).expect("text");
    let install = text.split("[program.").next().unwrap_or_default();
    assert!(!install.contains("version"), "{text}");
    save_install_record(&path, &record()).expect("saved");
    assert_eq!(read(&path).0, record(), "the finished record names its version");
}

#[test]
fn the_apps_entry_names_the_installed_program_and_never_reads_back() {
    let folder = Path::new(r"C:\Users\someone\AppData\Local\Programs\Hexway");
    let values = apps_entry_values(folder, &record(), 9_169_920, None);
    assert!(!values.iter().any(|(key, _)| *key == "URLInfoAbout"), "no download page, no link");
    let page = "https://example.org/hexway";
    let linked = apps_entry_values(folder, &record(), 9_169_920, Some(page));
    assert!(linked.contains(&("URLInfoAbout", AppsEntryValue::Text(page.to_owned()))));
    let text = |name: &str| match values.iter().find(|(key, _)| *key == name) {
        Some((_, AppsEntryValue::Text(text))) => text.clone(),
        other => panic!("{name}: {other:?}"),
    };
    let program = r"C:\Users\someone\AppData\Local\Programs\Hexway\hexway.exe";
    assert_eq!(text("DisplayName"), "Hexway");
    assert_eq!(text("DisplayVersion"), "1.0.0");
    assert_eq!(text("Publisher"), "Corridor Corporation");
    assert_eq!(text("DisplayIcon"), format!("{program},0"));
    assert_eq!(text("UninstallString"), format!("\"{program}\" --uninstall"));
    assert_eq!(text("QuietUninstallString"), format!("\"{program}\" --uninstall --quiet"));
    assert_eq!(text("InstallDate"), "20261020");
    assert!(values.contains(&("EstimatedSize", AppsEntryValue::Number(8955))));
    assert!(values.contains(&("NoModify", AppsEntryValue::Number(1))));
    assert!(values.contains(&("NoRepair", AppsEntryValue::Number(1))));
}

#[test]
fn a_comma_never_hides_inside_a_name_so_a_list_reads_back_as_written() {
    let folder = ScratchDirectory::new("install_record_comma");
    let path = folder.path.join("install.ini");
    let mut comma = record();
    comma.programs[0].files = vec!["a,b.exe".to_owned()];
    assert!(save_install_record(&path, &comma).is_err(), "a name holding the separator is never written");
    assert!(!path.exists());
    let mut two = record();
    two.programs[0].files = vec!["a.exe".to_owned(), "b.exe".to_owned()];
    save_install_record(&path, &two).expect("saved");
    assert_eq!(read(&path).0.programs[0].files, ["a.exe", "b.exe"]);
}

#[test]
fn a_module_is_listed_when_the_record_has_its_program() {
    let module = &MODULE_PROGRAMS[0];
    let mut record = InstallRecord::default();
    assert!(!record.lists(module));
    record.programs.push(ProgramRecord { token: "hexway".to_owned(), ..ProgramRecord::default() });
    assert!(!record.lists(module));
    record.programs.push(ProgramRecord { token: "hexpick".to_owned(), ..ProgramRecord::default() });
    assert!(record.lists(module));
}
