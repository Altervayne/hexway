//! The configuration model and its loaders. Two files share one key space:
//! `config.ini`, the person's own file, read and never written, and
//! `settings.ini`, the file Hexway writes. The resolver layers them over the
//! presets into the effective settings the app runs on. Loading never fails: a
//! missing or undecodable file runs on defaults, and a faulty section is set
//! aside and reported on stderr while the rest of the file still applies. A
//! leaf module: pure std, no `unsafe`, and it names no `ui`/`app`/`render` type.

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
mod hexboard;
mod hexpick;
mod hexsnap;
mod history_hotkey;
mod hives;
mod icon_cache;
mod image_users;
mod images;
mod install_record;
#[cfg(test)]
mod image_reference_tests;
mod ini;
mod ini_section;
mod keys;
mod line_kind;
mod loaders;
mod lock_lines;
mod look;
mod mapping;
pub(crate) mod module_history;
mod paths;
mod record_span;
mod records;
mod resolve;
mod ring;
#[cfg(test)]
pub(crate) mod scratch;
mod screens;
mod section_class;
mod settings;
mod settings_reload;
mod shelf;
mod shell_lock;
mod shell_restore;
mod source_address;
mod start;
mod state_file;
mod status;
mod tray;
mod trust;
mod update;
mod values;
mod windows;
mod write_lock;

pub use loaders::{load, load_settings, read_settings_only, reload_config_file};
pub use account::{
    ALIAS_CAP, AccountLayout, AccountPicture, EffectiveAccount, NotchSize, Shown, drawn_layout, normalize_alias,
};
pub use config_file::{ConfigFile, LauncherEntry};
pub use ring::{
    ChordButton, ChordKey, EffectiveRing, INNER_SLOTS, MouseChord, MouseClick, RING_SLOTS, RingContent, RingEdit, RingEditor, RingItem,
    RingPick, RingRecords, RingRefusal, RingSize, RingSpot, RingTarget, SideButton, carried_ring_trust, made_ring_trust, ring_edit,
    ring_record, runs_elevated, suggested_set, untrusted_ring_pick,
};
#[cfg(test)]
pub use self::{config_file::ScreenSection, resolve::resolve, settings::store_from_text, start::IdSource};
pub(crate) use decode::split_text_lines;
pub(crate) use line_kind::{LineKind, classify_line};
pub use diagnostic::AccentRefusal;
pub use self::{docking::DockEdge, environment::expand_environment_variables, file_location::location_of};
pub use hexpick::{
    ColourBook, CopyFormat, HEXPICK_FILE, HEXSNAP_FILE, HEXSPAN_FILE, HexpickDisk, HexpickKey, HexpickRefused, HexpickSave, HexpickSession,
    HexpickSettings, HistoryChange, HistoryNotSaved, Palette, RulerCopy, RulerMode, RulerUnit, SIDE_FILES,
    SideFile, copy_ruler_once, favourite_operations, hexpick_history_path, load_side_settings,
    operations_by_file, save_hexpick_snapshot, save_history, side_settings_paths,
};
#[cfg(test)]
pub(crate) use hexboard::test_store as hexboard_test_store;
#[expect(unused_imports, reason = "nothing lists, clears or pauses the history yet")]
pub use hexboard::{
    Exclusion, ExclusionRefused, HexboardKey, HexboardSettings, HexboardState, HexboardStateChange, HidePreviews,
    HeldConsent, HistoryOpens, PanelFilter, Pause, delete_history, exclusion_operations, exclusion_record, exclusion_removal,
    forget_consent, give_consent_back, hexboard_state_path, hexboard_store_path, history_left, hold_consent, is_answer,
    load_hexboard_state, save_hexboard_state,
};
#[expect(unused_imports, reason = "nothing lists, clears or pauses the history yet")]
pub use hexboard::{
    BlobError, ClearLeft, ClockMarks, ClockMove, Contents, Entry, HistoryStore, KeyKeeper, KeyRefused, MadeKey, SealError, Sealer, StoreCondition,
    StoreError, StoredFile, StoredFormat, WatcherLock,
};
pub use hexpick::HEXBOARD_FILE;
pub use hexsnap::{
    CaptureAfter, CaptureKind, CaptureMode, HexsnapKey, HexsnapSettings, SnapState, SnipOpens, StateChange, configured_folder,
    configured_record_folder, past_record_folder, countdown_operation, folder_operation, hexsnap_state_path, load_state as load_snap_state,
    picked_folder, record_folder_operation, save_state as save_snap_state,
};
pub use hexsnap::{
    EditorChange, EditorDone, EditorInk, EditorState, EditorThickness, EditorTool, FamilyThickness, HighlighterInk,
    load_editor_state, save_editor_state,
};
pub use hives::{
    ArrangementUnreadable, CaptureContext, CapturedPlace, CapturedWindow, HiveMember, HiveMode, HiveRecord, NewHive,
    LONGEST_HIVE_NAME, PixelBox, SeenScreen, add_all_to_hive, capture_rect, choose_arrangement, create_hive, delete_hive,
    remove_from_hive, save_arrangement, set_hive_lead, set_hive_look, set_hive_mode, set_hive_rebuild, set_member_name,
    utc_stamp,
};
pub use held_images::{
    ImageRestore, ImageSweep, KeepingRename, default_held_images_folder, remove_unused_images, restore_images,
};
pub use icon_cache::{
    CachedKind, FULL_CHECK_DAYS, ICON_PACK_CAP, IconPack, NewIcon, PackEnvironment, PackNotSaved, PackSaved, content_hash,
    day_number, icon_pack_path,
};
pub use image_users::{image_places, used_image_names};
pub use install_record::{
    AppsEntryValue, HEXWAY_PROGRAM, HEXWAY_SHORTCUT, INSTALL_RECORD_FILE_NAME, INSTALL_RECORD_SCHEMA, InstallRecord,
    InstallRecordRead, LICENCE_FILE, LICENCE_FILES, MODULE_PROGRAMS, Module, ModuleEntry, ModuleProgram, ModuleSet, ProgramRecord,
    QUIET_ARGUMENT, SETTINGS_SCHEMA, THIRD_PARTY_FILE, UNINSTALL_ARGUMENT, apps_entry_values, load_install_record, product_folder_names, save_install_record,
};
pub use install_record::HEXBOARD_PROGRAM;
#[cfg(test)]
pub use install_record::{HEXPICK_PROGRAM, HEXSPAN_PROGRAM};
pub use keys::parse_leave_win_key_to;
pub use images::{
    default_images_folder, image_file, image_names_in, image_reference, image_reference_text,
    store_image,
};
pub(crate) use images::write_once;
use paths::hexway_folder;
pub use paths::{default_config_path, default_settings_paths};
pub use settings_reload::settings_changed_on_disk;
pub use source_address::source_address;
pub use look::{
    AccentSeed, BandEntry, BarForm, BarStyle, BarWidth, ColourMode, CuratedAccent, Detail, Details, EffectiveGlass, GroundToken,
    ICON_ROW_CAP, LightFamilyToken, LightSurfaceSetting, LookPreset,
    DockRoom, DockStart, EffectiveDock, LanguageSetting, MaterialToken, MotionSetting, PanelSide, SettingKey, SideItem, StartButtonLook, StartButtonMode, StartButtonSearch,
    HexColour, SurfaceFamilyToken, SurfaceSetting, UserPreset, delete_preset, preset_entries,
    rename_preset, save_preset, with_object_colour,
};
pub use resolve::{
    BarContext, BarPart, EffectiveBar, EffectiveLook, EffectiveSettings, NetFacts, Resolved, ScreenFacts,
    StartNet, StartReach, kept_bar_message, profile_lineup, resolve_with, start_reach, status_reachable,
};
pub use resolve::{ClampedSeed, ThemeGround, ThemeRules, preset_looks, set_by_hand};
pub use look::{LookLayer, LookStyle};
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
    save_snapshot, BackupPin, VersionChange, pin_before_version_change, restore_for_schema,
};
pub use start::{SNAP_BUILTINS, direction_marks_shown};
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
    path_name, resolve_start_layout, untrusted_records, quoted_if_spaced, untrusted_tile, untrusted_running,
};
pub use bundle::{BUNDLE_CAP, BundlePart, ChordHolder, ExportPlan, HeldChord, ImportContext};
pub use bundle::{BundleSaveFailed, ImportMode, ImportPlan, ImportRefusal, ImportRun, LeftOut, PICTURE_CAP};
pub use bundle::{Personal, RECORD_LIMITS, RingOpens, came_from_import};
pub use bundle::{export_bundle, image_record, import_bundle, save_bundle};
pub use handover::{BEFORE_HANDOVER, HandoverRefusal, dated_name, numbered_name};
pub use handover::{left_behind, plan_handover, same_settings, same_start};
pub use state_file::{
    FOCUS_LENGTHS, HistorySeen, NOTICE_NEW_SCREEN, OpenTabs, QuietRecord, QuietUntil, ShellChoice, ShellWinKeys, StateFile,
    WinKeyOwner, default_state_path, installation_of, load_state, save_dismissed, save_history_seen, save_modules_fold, save_modules_seen, save_open_tabs,
    save_quiet, save_shell_kept, save_shell_keys_off, save_shell_off, save_shell_win_keys, save_updates_answered,
};
pub use shelf::{
    LeftCopy, MOST_SHELF_FILES, ShelfChange, ShelfCopiesLock, ShelfFile, ShelfRecord, ShelfStore, Taken, TakenOff, default_shelf_copies_folder, default_shelf_path,
    is_shelf_record, name_ending, runs_something, shelf_record, untrusted_shelf_file,
};
pub use shell_restore::{Hold, LastEnd, RecordRead, RecordWriteError, RestoreFile, RestoreRecord, SetAside, default_restore_path};
pub use status::{
    CALENDAR_FILE_SLOTS, CalendarPath, CentredMediaPlace, MOST_HIDDEN_PLAYERS, MediaLinger, MediaPlace, StatusIcon,
    StatusIcons, WORLD_CLOCK_SLOTS, WorldClock, calendar_file_name, calendar_paths, hexway_folders,
};
pub use tray::{TrayIconRecord, TrayIdentity, TrayPlace, TraySlot, parse_guid, tray_default_operations, tray_move_operations, tray_record_for};
pub(crate) use tray::{reads_as_version, versions_apart};
pub use trust::{TrustFile, default_trust_path, load_trust, save_trust};
pub use update::{
    CheckRun, MOST_UPDATE_BYTES, NoteLine, SignedUpdate, Standing, UPDATE_SIGNATURE_BYTES, UpdateNotice, UpdateRecord, UpdateUnderWay,
    UpdateVersion, card_extract, change_update_record, check_due, default_update_folder, default_update_record_path, judge, later_holds,
    load_update_record, note_lines, skip_update_version,
};
#[cfg(test)]
pub use update::signed_update;
pub use windows::{BarAlignment, PinRecord, PinStep, WindowButtons, WindowExpand, WindowGrouping, WindowScope};
pub use windows::{made_pin_trust, pin_from_menu, pinned_id, retarget_record, same_target_text, unpin_from_bar, untrusted_pin};
#[cfg(test)]
pub use windows::pin_to_bar;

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
