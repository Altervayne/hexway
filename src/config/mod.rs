//! The configuration model and its loaders. Two files share one key space:
//! `config.ini`, the person's own file, read and never written, and
//! `settings.ini`, the file Hexway writes. The resolver layers them over the
//! presets into the effective settings the app runs on. Loading never fails: a
//! missing or undecodable file runs on defaults, and a faulty section is set
//! aside and reported on stderr while the rest of the file still applies. A
//! leaf module: pure std, no `unsafe`, and it names no `ui`/`app`/`render` type.

// -- Std Imports --
use std::io::ErrorKind;
use std::path::Path;

// Submodules.
mod account;
mod bundle;
mod config_file;
mod decode;
mod diagnostic;
mod diagnostic_message;
mod docking;
mod environment;
mod file_location;
mod handover;
mod held_images;
mod hexpick;
mod hives;
mod image_users;
mod images;
mod install_record;
#[cfg(test)]
mod image_reference_tests;
mod ini;
mod ini_section;
mod keys;
mod line_kind;
mod lock_lines;
mod look;
mod mapping;
mod paths;
mod record_span;
mod records;
mod resolve;
#[cfg(test)]
mod scratch;
mod screens;
mod section_class;
mod settings;
mod settings_reload;
mod shell_lock;
mod shell_restore;
mod start;
mod state_file;
mod status;
mod tray;
mod trust;
mod values;
mod windows;
mod write_lock;

pub use account::{ALIAS_CAP, AccountPicture, EffectiveAccount, Shown, normalize_alias};
pub use config_file::ConfigFile;
#[cfg(test)]
pub use self::{config_file::ScreenSection, look::LookLayer, resolve::resolve, settings::store_from_text, start::IdSource};
pub(crate) use decode::split_text_lines;
pub(crate) use line_kind::{LineKind, classify_line};
pub use diagnostic::AccentRefusal;
pub use self::{docking::DockEdge, environment::expand_environment_variables, file_location::location_of};
pub use hives::{
    ArrangementUnreadable, CaptureContext, CapturedPlace, CapturedWindow, HiveMember, HiveMode, HiveRecord, NewHive,
    LONGEST_HIVE_NAME, PixelBox, SeenScreen, add_all_to_hive, capture_rect, choose_arrangement, create_hive, delete_hive,
    remove_from_hive, save_arrangement, set_hive_lead, set_hive_look, set_hive_mode, set_hive_rebuild, set_member_name,
    utc_stamp,
};
pub use held_images::{
    ImageRestore, ImageSweep, KeepingRename, default_held_images_folder, remove_unused_images, restore_images,
};
pub use image_users::{image_places, used_image_names};
pub use install_record::{
    AppsEntryValue, HEXWAY_PROGRAM, HEXWAY_SHORTCUT, INSTALL_RECORD_FILE_NAME, INSTALL_RECORD_SCHEMA, InstallRecord,
    InstallRecordRead, ProgramRecord, QUIET_ARGUMENT, SETTINGS_SCHEMA, UNINSTALL_ARGUMENT, apps_entry_values,
    load_install_record, save_install_record,
};
pub use keys::parse_leave_win_key_to;
pub use images::{
    default_images_folder, image_file, image_names_in, image_reference, image_reference_text,
    store_image,
};
use paths::{CONFIG_FILE_NAME, SETTINGS_FILE_NAME, hexway_folder};
pub use paths::{default_config_path, default_settings_paths};
pub use settings_reload::settings_changed_on_disk;
pub use look::{
    AccentSeed, BandEntry, BarForm, BarStyle, BarWidth, CuratedAccent, Detail, Details, ICON_ROW_CAP, LookPreset,
    LanguageSetting, MotionSetting, PanelSide, SettingKey, SideItem, StartButtonLook, StartButtonMode, StartButtonSearch,
    HexColour, SurfaceFamilyToken, SurfaceSetting, UserPreset, delete_preset, preset_entries,
    rename_preset, save_preset, with_object_colour,
};
pub use resolve::{
    BarContext, EffectiveBar, EffectiveLook, EffectiveSettings, NetFacts, Resolved, ScreenFacts,
    StartNet, StartReach, kept_bar_message, profile_lineup, resolve_with, start_reach, status_reachable,
};
pub use resolve::{ClampedSeed, ThemeGround, ThemeRules};
#[cfg(test)]
pub use resolve::RefusedAccent;
pub use screens::{
    BarEdit, BarKey, BarKeys, BarLineup, BarModule, BarModules, BarProfile, BarRecord, BarTarget,
    BarVisibility, BarZone, HiddenLook, IslandsReveal, PopOutSettings,
    ConnectedScreen, HotkeyScreen, IdContext, NewScreens, ScreenBox, ScreenPosition, ScreenRecord,
    MoveBars, bar_edit_operations, forget_screen, match_screens, move_bar_operations,
};
pub use screens::{nearest_open_edge, nearest_toward, position_of, touching_screen};
#[cfg(test)]
pub use screens::{BarZones, ZoneEntry, zone_text};
pub use settings::{
    Amended, Applied, Committed, DiskChange, Edit, EditRefused, History, KeptContent, SaveFailed,
    SaveOutcome, SaveRefused, SaveSnapshot, SettingsPaths, SettingsSession, SettingsStore, Step,
    SettingsEffect, StepDirection, StepLabel, effect_of,
    StoreOperation, StoreSource, keep_copy, plan_step, read_settings_bytes, reset_operation, reset_operations,
    save_snapshot, BackupPin, VersionChange, pin_before_version_change,
};
pub use start::{
    EditorRecords, RecordEdit, RecordKeys, RecordRefusal, RoutineEntries, StepEntries, carried_trust,
    editor_records, empty_start_page, join_arguments, made_routine_trust, record_operations,
    split_arguments, trust_fingerprints, apply_side_edit, shown_entry, written_side_items, SideSpot, copy_to_side,
};
pub use start::{Anchor, Footprint, GridBounds, LayoutNotice, PAGE_GRID, PANEL_FOOTPRINTS, cell_at, first_free};
pub use start::{AppIcon, AppIconTarget, StartPanel, StartTab, TAB_NAME_CAP, TabAddress, TabSpot, app_icon_for};
pub use start::{
    ArrangeRefusal, CellPlacement, ChordConcern, CommandLine, CommandRecord, DefaultName, Direction, SideEntryChange,
    EditLabel, EditSaid, Frame, GRID_COLUMNS, GRID_ROWS, ItemName, FootprintBounds, GROUP_FOOTPRINTS, SideDone,
    PlacementRect, WHOLE, ZONES, ZonePlace, LABEL_FOOTPRINTS, LABEL_TEXT_CAP, LabelAlign, StartLabel, cut_to_rows,
    HotkeyChord, HotkeyKey, HotkeySetting, IconMode, IconShape, IfOpen, ItemAddress, LayoutEdit, arrange_shown,
    OnFailure, PageAddress, RoutineRecord, RoutineStep, RunWindow, Runnable, ScreenChoice, VisitHome, fit_layout,
    StartItem, StartLayout, StartPage, StartRecords, StartTile, StepRun, SystemIdSource, shown_grid, ends_session,
    TerminalChoice, TileAppearance, TileIcon, TileSize, TileTarget, TitleRule, WindowMatcher, WindowPlace, SideEdit,
    WindowState, add_path_to_side, side_entry_change, SideRefusal, flow_cells, launcher_named, make_room,
    path_name, resolve_start_layout, untrusted_records, quoted_if_spaced, untrusted_tile,
};
pub use bundle::{BUNDLE_CAP, BundlePart, ChordHolder, ExportPlan, HeldChord, ImportContext};
pub use bundle::{BundleSaveFailed, ImportMode, ImportPlan, ImportRefusal, LeftOut, PICTURE_CAP};
pub use bundle::{Personal, RECORD_LIMITS, came_from_import};
pub use bundle::{export_bundle, image_record, import_bundle, save_bundle};
pub use handover::{BEFORE_HANDOVER, HandoverRefusal, dated_name, numbered_name};
pub use handover::{left_behind, plan_handover, same_settings, same_start};
pub use state_file::{
    FOCUS_LENGTHS, NOTICE_NEW_SCREEN, OpenTabs, QuietRecord, QuietUntil, ShellChoice, ShellWinKeys, StateFile,
    WinKeyOwner, default_state_path, installation_of, load_state, save_dismissed, save_open_tabs, save_quiet,
    save_shell_kept, save_shell_keys_off, save_shell_off, save_shell_win_keys,
};
pub use shell_restore::{Hold, LastEnd, RecordRead, RecordWriteError, RestoreFile, RestoreRecord, SetAside, default_restore_path};
pub use status::{
    CALENDAR_FILE_SLOTS, CalendarPath, CentredMediaPlace, MOST_HIDDEN_PLAYERS, MediaLinger, MediaPlace, StatusIcon,
    StatusIcons, WORLD_CLOCK_SLOTS, WorldClock, calendar_file_name, calendar_paths, hexway_folders,
};
pub use tray::{TrayIconRecord, TrayIdentity, TrayPlace, TraySlot, parse_guid, tray_default_operations, tray_move_operations, tray_record_for};
pub use trust::{TrustFile, default_trust_path, load_trust, save_trust};
pub(crate) use trust::sha256_hex;
pub use windows::{BarAlignment, PinRecord, PinStep, WindowButtons, WindowExpand, WindowGrouping, WindowScope};
pub use windows::{made_pin_trust, pin_from_menu, pinned_id, retarget_record, same_target_text, unpin_from_bar, untrusted_pin};
#[cfg(test)]
pub use windows::pin_to_bar;

// -- Crate Imports --
use diagnostic::{FilePolicy, report_lines};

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
    use super::{ConfigFile, SettingsPaths, StoreSource, load, load_settings, reload_config_file};

    // Each file holds one concern of the loader; the cap counts the lines above a
    // file's test module, for every `.rs` file under this directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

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
        assert_eq!(
            load(&scratch.write("config.ini", &bytes)).0,
            ConfigFile::default()
        );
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
            (
                "duplicate section",
                b"[look]\nform = islands\n[LOOK]\nform = docked\n",
            ),
            (
                "entry before any header",
                b"; top\nform = docked\n[look]\nform = islands\n",
            ),
            (
                "damage in a comment",
                b"# caf\xE9\n[look]\nform = islands\n",
            ),
            ("unknown key", b"[look]\nform = islands\nfrom = docked\n"),
            (
                "retired section",
                b"[bar]\nthickness_logical_pixels = 40\n[look]\nform = islands\n",
            ),
            (
                "broken line outside any section",
                b"garbage\n[look]\nform = islands\n",
            ),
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
        let modified = std::fs::metadata(&paths.settings_file)
            .unwrap()
            .modified()
            .unwrap();

        let mut session = load_settings(Some(&paths));
        let config_file = ConfigFile::default();
        for screens in [
            vec![super::ScreenFacts {
                device_name: r"\\.\DISPLAY1",
                is_main: true,
                is_primary: true,
                bar: None,
            }],
            vec![super::ScreenFacts {
                device_name: r"\\.\DISPLAY2",
                is_main: false,
                is_primary: true,
                bar: None,
            }],
        ] {
            super::resolve(session.store().look(), &config_file, &screens, crate::config::ThemeRules::UNCHECKED);
        }
        assert!(matches!(
            super::settings_changed_on_disk(&mut session, Some(bytes.clone())),
            super::DiskChange::Unchanged
        ));

        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), bytes);
        let still = std::fs::metadata(&paths.settings_file)
            .unwrap()
            .modified()
            .unwrap();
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
        assert_eq!(
            load_settings(None).store().source(),
            StoreSource::Unavailable
        );
    }

    #[test]
    fn every_config_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/config", MAXIMUM_CODE_LINES_PER_FILE);
    }
}
