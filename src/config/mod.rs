//! The configuration model and its loaders. Two files share one key space:
//! `config.ini`, the person's own file, read and never written, and
//! `settings.ini`, the file Hexway writes. The resolver layers them over the
//! presets into the effective settings the app runs on. Loading never fails: a
//! missing or undecodable file runs on defaults, and a faulty section is set
//! aside and reported on stderr while the rest of the file still applies. A
//! leaf module: pure std, no `unsafe`, and it names no `ui`/`app`/`render` type.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

// Submodules.
mod config_file;
mod decode;
mod diagnostic;
mod diagnostic_message;
mod docking;
mod ini;
mod line_kind;
mod look;
mod mapping;
mod record_span;
mod resolve;
#[cfg(test)]
mod scratch;
mod section_class;
mod settings;
mod values;

pub use config_file::ConfigFile;
#[cfg(test)]
pub use config_file::ScreenSection;
pub use diagnostic::AccentRefusal;
pub use docking::DockEdge;
pub use look::{AccentSeed, BarForm, BarStyle, BarWidth, CuratedAccent, LookKey, LookPreset};
#[cfg(test)]
pub use look::LookLayer;
pub use resolve::{EffectiveBar, EffectiveSettings, ScreenFacts, kept_bar_message, resolve};
pub use settings::{
    Committed, DiskChange, Edit, SaveFailed, SaveOutcome, SaveSnapshot, SettingsPaths,
    SettingsSession, SettingsStore, StoreSource, read_settings_bytes, save_snapshot,
};

// -- Crate Imports --
use diagnostic::{FilePolicy, report_lines};

// #########
// # Paths #
// #########

const CONFIG_FILE_NAME: &str = "config.ini";
const SETTINGS_FILE_NAME: &str = "settings.ini";

/// The roaming per-user config path, `%APPDATA%\Hexway\config.ini`.
///
/// `%APPDATA%` (Roaming) is the conventional store for hand-editable per-user
/// application config on Windows, and reading it from the environment keeps
/// `config` free of any FFI or `windows` dependency. An interactive desktop
/// session always sets it; if it is somehow absent there is no path to resolve
/// and the caller has nothing to load, so it falls back to defaults.
pub fn default_config_path() -> Option<PathBuf> {
    Some(hexway_folder("APPDATA")?.join(CONFIG_FILE_NAME))
}

/// Where settings are saved: `%APPDATA%\Hexway\settings.ini`, with its save
/// points in `%LOCALAPPDATA%\Hexway\backups`, which never roams. `None` when
/// `%APPDATA%` is unset; a missing `%LOCALAPPDATA%` leaves no backup folder,
/// and nothing is then saved.
pub fn default_settings_paths() -> Option<SettingsPaths> {
    Some(SettingsPaths {
        settings_file: hexway_folder("APPDATA")?.join(SETTINGS_FILE_NAME),
        backup_directory: hexway_folder("LOCALAPPDATA").map(|folder| folder.join("backups")),
    })
}

/// The `Hexway` folder under the folder an environment variable names.
fn hexway_folder(variable: &str) -> Option<PathBuf> {
    let base = std::env::var_os(variable).filter(|value| !value.is_empty())?;
    Some(PathBuf::from(base).join("Hexway"))
}

// ##############
// # config.ini #
// ##############

/// Load `config.ini`, degrading to defaults on every failure, and return the
/// bytes it was read from so a later reload can tell whether it changed.
///
/// Infallible to its caller by design: a missing file is a silent first-run
/// default (with a friendly hint), an unreadable or undecodable file logs
/// house-style and still returns a running config, and every faulty line is
/// reported while the rest of the file applies. It never opens the file for
/// writing, so it can never clobber the user's file.
pub fn load(path: &Path) -> (ConfigFile, Option<Vec<u8>>) {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(read_error) if read_error.kind() == ErrorKind::NotFound => {
            eprintln!(
                "hexway: no config at {}; using defaults (create it to customise)",
                path.display()
            );
            return (ConfigFile::default(), None);
        }
        Err(read_error) => {
            eprintln!(
                "hexway: could not read config at {}: {read_error}; using defaults",
                path.display()
            );
            return (ConfigFile::default(), None);
        }
    };
    let config_file = match decode::decode(&bytes) {
        Ok(text) => {
            let mut diagnostics = Vec::new();
            let document = ini::parse(&text, &mut diagnostics);
            let config_file = mapping::map_document(&document, &mut diagnostics);
            print_report(CONFIG_FILE_NAME, FilePolicy::ConfigFile, diagnostics);
            config_file
        }
        Err(undecodable) => {
            eprintln!(
                "hexway: config at {} {undecodable}. Using defaults",
                path.display()
            );
            ConfigFile::default()
        }
    };
    (config_file, Some(bytes))
}

/// Read `config.ini` again after it changed while Hexway runs. A file that sets
/// a section aside, or does not decode at all, is half-saved as often as it is
/// meant, so the last good one stays: `None`, with the problems reported.
/// Anything else applies exactly as it would at startup: a repeated section or
/// key keeps its first copy, a line outside any section is skipped, and a bad
/// value falls back, each reported. A deleted file applies as defaults.
pub fn reload_config_file(bytes: Option<&[u8]>) -> Option<ConfigFile> {
    let Some(bytes) = bytes else {
        return Some(ConfigFile::default());
    };
    let text = match decode::decode(bytes) {
        Ok(text) => text,
        Err(undecodable) => {
            eprintln!("hexway: config.ini {undecodable}; keeping the last good config.ini");
            return None;
        }
    };
    let mut diagnostics = Vec::new();
    let document = ini::parse(&text, &mut diagnostics);
    let sets_a_section_aside = diagnostics
        .iter()
        .any(|diagnostic| diagnostic.kind.sets_a_section_aside());
    if sets_a_section_aside {
        print_report(CONFIG_FILE_NAME, FilePolicy::ConfigFile, diagnostics);
        eprintln!(
            "hexway: config.ini sets a section aside (above); keeping the last good config.ini \
             until the whole file reads"
        );
        return None;
    }
    let config_file = mapping::map_document(&document, &mut diagnostics);
    print_report(CONFIG_FILE_NAME, FilePolicy::ConfigFile, diagnostics);
    Some(config_file)
}

// ################
// # settings.ini #
// ################

/// Load `settings.ini` into a session. A temporary file a save left behind is
/// deleted unread. Nothing is ever written here: a missing file stays missing
/// until the first in-app change, and a file that could not be read is never
/// saved over for the rest of the session.
pub fn load_settings(paths: Option<&SettingsPaths>) -> SettingsSession {
    let Some(paths) = paths else {
        eprintln!("hexway: %APPDATA% is unset; settings are not read or saved");
        return SettingsSession::new(SettingsStore::empty(StoreSource::Unavailable), None, false);
    };
    let backups_available = paths.backup_directory.is_some();
    let _ = std::fs::remove_file(paths.temporary_file());

    let failed_to_load = |reason: &dyn std::fmt::Display| {
        eprintln!(
            "hexway: could not read settings at {}: {reason}; using config.ini and the presets",
            paths.settings_file.display()
        );
        SettingsSession::new(
            SettingsStore::empty(StoreSource::FailedToLoad),
            None,
            backups_available,
        )
    };
    let bytes = match read_settings_bytes(&paths.settings_file) {
        Ok(bytes) => bytes,
        Err(error) => return failed_to_load(&error),
    };
    let mut diagnostics = Vec::new();
    match SettingsStore::from_bytes(bytes.as_deref(), &mut diagnostics) {
        Ok(store) => {
            print_report(SETTINGS_FILE_NAME, FilePolicy::SettingsFile, diagnostics);
            SettingsSession::new(store, bytes, backups_available)
        }
        Err(undecodable) => failed_to_load(&undecodable),
    }
}

/// Bring the session up to date with `settings.ini` as it is on disk now,
/// reporting the problems of a file that reloads.
pub fn settings_changed_on_disk(
    session: &mut SettingsSession,
    bytes: Option<Vec<u8>>,
) -> DiskChange {
    let mut diagnostics = Vec::new();
    let change = session.changed_on_disk(bytes, &mut diagnostics);
    if let DiskChange::Unreadable { reason } = &change {
        eprintln!(
            "hexway: settings.ini changed outside Hexway and now {reason}; it cannot be read, \
             so Hexway keeps the settings it read before and does not save over it"
        );
    }
    if let DiskChange::Reloaded {
        committed,
        dropped_edits,
    } = &change
    {
        let replay = if committed.snapshot.is_some() {
            ", then saved your change on top"
        } else {
            ""
        };
        eprintln!("hexway: settings.ini changed outside Hexway; reloaded it{replay}");
        print_report(SETTINGS_FILE_NAME, FilePolicy::SettingsFile, diagnostics);
        for (edit, refused) in dropped_edits {
            eprintln!(
                "hexway: the change to {} was not kept: {refused}",
                edit.key().name()
            );
        }
    }
    change
}

/// Print one file's report.
fn print_report(file_name: &str, policy: FilePolicy, diagnostics: Vec<diagnostic::Diagnostic>) {
    for line in report_lines(file_name, policy, diagnostics) {
        eprintln!("{line}");
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::scratch::ScratchDirectory;
    use super::{ConfigFile, StoreSource, load, load_settings, reload_config_file, SettingsPaths};
    use std::path::Path;

    // Each file holds one concern of the loader; the cap counts the lines above a
    // file's test module and applies to every `.rs` file under this directory,
    // subfolders included, so a new one is covered without being listed.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    // The test module is an unindented `#[cfg(test)]` on `mod tests`, on one line
    // or two. Any other `#[cfg(test)]` item counts as code.
    const TEST_ATTRIBUTE: &str = "#[cfg(test)]";

    /// The lines above a file's test module, or every line when it has none.
    fn code_line_count(contents: &str) -> usize {
        let lines: Vec<&str> = contents.lines().collect();
        (0..lines.len())
            .find(|&index| starts_test_module(&lines[index..]))
            .unwrap_or(lines.len())
    }

    fn starts_test_module(lines: &[&str]) -> bool {
        match lines {
            [attribute, module, ..] if *attribute == TEST_ATTRIBUTE && is_test_module(module) => {
                true
            }
            [line, ..] => line
                .strip_prefix(TEST_ATTRIBUTE)
                .is_some_and(|rest| is_test_module(rest.trim_start())),
            [] => false,
        }
    }

    fn is_test_module(line: &str) -> bool {
        matches!(line.trim_end(), "mod tests {" | "mod tests;")
    }

    /// Every `.rs` file under `directory`, subfolders included.
    fn rust_files_under(directory: &Path, files: &mut Vec<std::path::PathBuf>) {
        let entries = std::fs::read_dir(directory).expect("config directory is readable");
        for entry in entries {
            let path = entry.expect("config directory entry is readable").path();
            if path.is_dir() {
                rust_files_under(&path, files);
            } else if path.extension().is_some_and(|extension| extension == "rs") {
                files.push(path);
            }
        }
    }

    fn settings_paths(scratch: &ScratchDirectory) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join("backups")),
        }
    }

    #[test]
    fn missing_file_yields_defaults() {
        let scratch = ScratchDirectory::new("missing_file_yields_defaults");
        assert_eq!(
            load(&scratch.path.join("config.ini")),
            (ConfigFile::default(), None)
        );
    }

    #[test]
    fn utf16_file_on_disk_loads() {
        let scratch = ScratchDirectory::new("utf16_file_on_disk_loads");
        let bytes: Vec<u8> = [0xFF, 0xFE]
            .into_iter()
            .chain(
                "[look]\r\nthickness = 72\r\n"
                    .encode_utf16()
                    .flat_map(u16::to_le_bytes),
            )
            .collect();
        let (config, _) = load(&scratch.write("config.ini", &bytes));
        assert_eq!(config.look.thickness_logical_pixels, Some(72.0));
    }

    #[test]
    fn utf32_file_yields_defaults() {
        let scratch = ScratchDirectory::new("utf32_file_yields_defaults");
        let bytes: Vec<u8> = [0xFF, 0xFE, 0x00, 0x00]
            .into_iter()
            .chain(
                "[look]\n"
                    .chars()
                    .flat_map(|character| (character as u32).to_le_bytes()),
            )
            .collect();
        assert_eq!(load(&scratch.write("config.ini", &bytes)).0, ConfigFile::default());
    }

    #[test]
    fn a_reload_with_a_structural_problem_keeps_the_last_good_file() {
        assert_eq!(reload_config_file(Some(b"[look\nform = islands\n")), None);
        assert_eq!(reload_config_file(Some(&[0xFF, 0xFE, 0x00, 0x00])), None);
        let applied = reload_config_file(Some(b"[look]\nform = isles\nwidth = wide\n"))
            .expect("value problems still apply");
        assert_eq!(applied.look.form, None);
        assert_eq!(reload_config_file(None), Some(ConfigFile::default()));
    }

    #[test]
    fn loading_settings_deletes_a_stale_temporary_file_unread_and_writes_nothing() {
        let scratch = ScratchDirectory::new("settings_stale_temporary");
        let paths = settings_paths(&scratch);
        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        std::fs::write(paths.temporary_file(), b"[look]\r\nform = islands\r\n").unwrap();
        let session = load_settings(Some(&paths));
        assert_eq!(session.store().source(), StoreSource::Absent);
        assert_eq!(session.store().look().form, None);
        assert!(!paths.temporary_file().exists());
        assert!(!paths.settings_file.exists());
        assert!(!paths.backup_directory.unwrap().exists());
    }

    #[test]
    fn a_live_reload_applies_what_startup_applies_first_copy_winning() {
        let cases: [(&str, &[u8]); 7] = [
            ("duplicate key", b"[look]\nform = islands\nform = docked\n"),
            ("duplicate section", b"[look]\nform = islands\n[LOOK]\nform = docked\n"),
            ("entry before any header", b"; top\nform = docked\n[look]\nform = islands\n"),
            ("damage in a comment", b"# caf\xE9\n[look]\nform = islands\n"),
            ("unknown key", b"[look]\nform = islands\nfrom = docked\n"),
            ("retired section", b"[bar]\nthickness_logical_pixels = 40\n[look]\nform = islands\n"),
            ("broken line outside any section", b"garbage\n[look]\nform = islands\n"),
        ];
        for (name, bytes) in cases {
            let (startup, _) = {
                let scratch = ScratchDirectory::new(&format!("reload_{}", name.replace(' ', "_")));
                load(&scratch.write("config.ini", bytes))
            };
            let live = reload_config_file(Some(bytes)).unwrap_or_else(|| panic!("{name} refused"));
            assert_eq!(live, startup, "{name}");
            assert_eq!(live.look.form, Some(super::BarForm::Islands), "{name}");
        }
    }

    #[test]
    fn a_live_reload_that_sets_a_section_aside_keeps_the_last_good_file() {
        for bytes in [
            &b"[look]\nform = islands\nbroken line\n"[..],
            b"[look\nform = islands\n",
            b"[look] trailing\nform = islands\n",
            b"[look]\nform = isl\xE9nds\n",
        ] {
            assert_eq!(reload_config_file(Some(bytes)), None, "{bytes:?}");
        }
    }

    #[test]
    fn loading_resolving_and_reloading_never_write_the_settings_file() {
        let scratch = ScratchDirectory::new("settings_never_written");
        let paths = settings_paths(&scratch);
        let bytes = b"; mine\n[look]\nform = islands\nthickness = 300\n".to_vec();
        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, &bytes).unwrap();
        let modified = std::fs::metadata(&paths.settings_file).unwrap().modified().unwrap();

        let mut session = load_settings(Some(&paths));
        let config_file = ConfigFile::default();
        for screens in [
            vec![super::ScreenFacts {
                device_name: r"\\.\DISPLAY1",
                is_main: true,
                is_primary: true,
            }],
            vec![super::ScreenFacts {
                device_name: r"\\.\DISPLAY2",
                is_main: false,
                is_primary: true,
            }],
        ] {
            super::resolve(session.store().look(), &config_file, &screens, |_, _, _| Ok(()));
        }
        assert!(matches!(
            super::settings_changed_on_disk(&mut session, Some(bytes.clone())),
            super::DiskChange::Unchanged
        ));

        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), bytes);
        let still = std::fs::metadata(&paths.settings_file).unwrap().modified().unwrap();
        assert_eq!(still, modified);
        assert!(!paths.backup_directory.unwrap().exists());
    }

    #[test]
    fn settings_that_cannot_be_read_fail_to_load() {
        let scratch = ScratchDirectory::new("settings_failed_load");
        let paths = settings_paths(&scratch);
        std::fs::create_dir_all(paths.settings_file.parent().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, [0xFF, 0xFE, 0x00, 0x00]).unwrap();
        assert_eq!(
            load_settings(Some(&paths)).store().source(),
            StoreSource::FailedToLoad
        );
        assert_eq!(load_settings(None).store().source(), StoreSource::Unavailable);
    }

    #[test]
    fn every_config_file_stays_within_the_line_cap() {
        let config_directory = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/src/config"));
        let mut files = Vec::new();
        rust_files_under(config_directory, &mut files);
        assert!(
            files.iter().any(|path| path.parent() != Some(config_directory)),
            "no .rs file found in a subfolder of {}, so the recursion checked nothing",
            config_directory.display()
        );
        for path in &files {
            let contents = std::fs::read_to_string(path).expect("config file is readable");
            let shown = path.strip_prefix(config_directory).unwrap_or(path).display();
            let code_line_count = code_line_count(&contents);
            assert!(
                code_line_count <= MAXIMUM_CODE_LINES_PER_FILE,
                "src/config/{shown} has {code_line_count} lines above its tests, over the \
                 cap of {MAXIMUM_CODE_LINES_PER_FILE}"
            );
        }
    }

    #[test]
    fn line_cap_counts_past_a_stray_test_attribute() {
        let contents = "//! A module.\n\
                        #[cfg(test)]\n\
                        fn helper() {}\n\
                        fn code() {}\n\
                        \n\
                        #[cfg(test)]\n\
                        mod tests {\n\
                        }\n";
        assert_eq!(code_line_count(contents), 5);
        assert_eq!(
            code_line_count("fn a() {}\n#[cfg(test)]\nfn helper() {}\n"),
            3
        );
        assert_eq!(code_line_count("fn a() {}\n#[cfg(test)]\nmod tests;\n"), 1);
        assert_eq!(
            code_line_count("fn a() {}\n#[cfg(test)] mod tests {\n}\n"),
            1
        );
        assert_eq!(
            code_line_count("fn a() {\n    #[cfg(test)]\n    mod tests {}\n}\n"),
            4
        );
    }
}
