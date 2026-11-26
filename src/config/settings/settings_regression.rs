#[cfg(test)]
mod tests {
    //! Regression tests for `settings.ini` end to end, through real files in
    //! scratch folders: fidelity of a save, edits made while a save is in
    //! flight, crashes mid-save, files held or pinned, the size cap, and the
    //! problems a file found on disk can have.

    use super::super::backup::{backup_name, take_rolling_backup};
    use super::super::typed_edit::Edit;
    use super::super::save::{
        CrashPoint, SIMULATED_CRASH, SaveFailed, SaveOutcome, SaveRefused, SaveSnapshot, SaveStep,
        SettingsPaths, save_snapshot,
    };
    use super::super::session::{DiskChange, SettingsSession};
    use super::super::store::{SettingsStore, StoreSource};
    use crate::config::decode::decode;
    use crate::config::look::{BarForm, BarStyle, LookPreset};
    use crate::config::scratch::ScratchDirectory;
    use std::time::{Duration, UNIX_EPOCH};

    // 2026-10-06T12:00:00Z.
    const NOON: u64 = 1_791_288_000;

    fn paths(scratch: &ScratchDirectory) -> SettingsPaths {
        SettingsPaths {
            settings_file: scratch.path.join("Roaming").join("Hexway").join("settings.ini"),
            backup_directory: Some(scratch.path.join("Local").join("Hexway").join("backups")),
        }
    }

    fn lines_of(bytes: &[u8]) -> Vec<String> {
        decode(bytes)
            .unwrap()
            .lines
            .into_iter()
            .map(|line| line.text)
            .collect()
    }

    fn put(paths: &SettingsPaths, bytes: &[u8]) {
        std::fs::create_dir_all(paths.folder().unwrap()).unwrap();
        std::fs::write(&paths.settings_file, bytes).unwrap();
    }

    fn session_from_disk(paths: &SettingsPaths) -> SettingsSession {
        crate::config::load_settings(Some(paths))
    }

    fn save(paths: &SettingsPaths, snapshot: &SaveSnapshot, first: bool) -> SaveOutcome {
        save_snapshot(paths, snapshot, UNIX_EPOCH + Duration::from_secs(NOON), first)
    }

    fn utf16(prefix: [u8; 2], text: &str, to_bytes: fn(u16) -> [u8; 2]) -> Vec<u8> {
        prefix
            .into_iter()
            .chain(text.encode_utf16().flat_map(to_bytes))
            .collect()
    }

    fn set_read_only(path: &std::path::Path, read_only: bool) {
        let mut permissions = std::fs::metadata(path).unwrap().permissions();
        permissions.set_readonly(read_only);
        std::fs::set_permissions(path, permissions).unwrap();
    }

    #[test]
    fn a_save_changes_exactly_one_line_of_a_hostile_file_and_backs_up_its_bytes() {
        // `[colors] mode` and the light keys stand beside a key no build
        // reads, as a newer file looks to an older Hexway: every one stays.
        let text = "; c1 \r\nstray=before\n\n[Look]\r\n\tFORM   =   docked   \rmystery = keep me\r\n\
                    thickness = 300\r\nform = islands\r\n[look]\r\nform = docked\r\n\
                    [unknown.thing]\r\nx = 1\n[colors]\r\nbroken line here\r\naccent = #3CC4D8\r\n\
                    mode = light\r\nlight_surfaces = fog\r\nlight_text = #1F1B16\r\nfuture_glow = on\r\n\
                    [hexway]\r\nschema = 1\r\n  ; tail with no newline\t";
        let fixtures: Vec<(&str, Vec<u8>)> = vec![
            ("utf8", text.as_bytes().to_vec()),
            ("bom", [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat()),
            ("utf16le", utf16([0xFF, 0xFE], text, u16::to_le_bytes)),
            ("utf16be", utf16([0xFE, 0xFF], text, u16::to_be_bytes)),
        ];
        for (name, bytes) in fixtures {
            let scratch = ScratchDirectory::new(&format!("regression_fidelity_{name}"));
            let paths = paths(&scratch);
            put(&paths, &bytes);
            let before = lines_of(&bytes);
            let mut session = session_from_disk(&paths);
            assert_eq!(session.store().source(), StoreSource::Loaded);
            let committed = session.commit(&[Edit::Form(BarForm::Islands)]).unwrap();
            let snapshot = committed.snapshot.expect(name);
            let outcome = save(&paths, &snapshot, true);
            assert!(matches!(outcome, SaveOutcome::Saved { .. }), "{name}: {outcome:?}");
            let written = std::fs::read(&paths.settings_file).unwrap();
            let after = lines_of(&written);
            assert_eq!(after.len(), before.len(), "{name}");
            let changed: Vec<_> = before
                .iter()
                .zip(&after)
                .filter(|(old, new)| old != new)
                .collect();
            assert_eq!(changed.len(), 1, "{name}: {changed:?}");
            assert_eq!(changed[0].1, "\tFORM = islands", "{name}");
            assert!(!written.starts_with(&[0xEF, 0xBB, 0xBF]), "{name}");
            assert!(written.ends_with(b"\t\r\n"), "{name}");
            let backups: Vec<_> = std::fs::read_dir(paths.backup_directory.as_ref().unwrap())
                .unwrap()
                .collect();
            assert_eq!(backups.len(), 1);
            let backup = std::fs::read(backups[0].as_ref().unwrap().path()).unwrap();
            assert_eq!(backup, bytes, "{name}");
        }
    }

    #[test]
    fn a_second_click_during_an_in_flight_save_is_persisted() {
        let scratch = ScratchDirectory::new("regression_in_flight");
        let paths = paths(&scratch);
        put(&paths, b"[look]\r\nform = docked\r\n");
        let mut session = session_from_disk(&paths);
        let first = session
            .commit(&[Edit::Form(BarForm::Islands)])
            .unwrap()
            .snapshot
            .unwrap();
        // The writer is saving `first` when the second click lands.
        let second = session
            .commit(&[Edit::BarStyle(BarStyle::Console)])
            .unwrap()
            .snapshot
            .unwrap();
        let outcomes = [save(&paths, &first, true), save(&paths, &second, false)];
        // The UI thread takes the outcomes in order, as the app does: a change on
        // disk that reloads nothing hands the unsaved edits to the writer again.
        let mut follow_up = None;
        for outcome in outcomes {
            match outcome {
                SaveOutcome::Saved { revision, bytes } => session.saved(revision, bytes),
                SaveOutcome::ChangedOnDisk { bytes } => {
                    follow_up = match session.changed_on_disk(bytes, &mut Vec::new()) {
                        DiskChange::Reloaded { committed, .. } => committed.snapshot,
                        _ => session.snapshot_unsaved().snapshot,
                    };
                }
                other => panic!("{other:?}"),
            }
        }
        let follow_up = follow_up.expect("the second click is handed to the writer again");
        assert!(matches!(save(&paths, &follow_up, false), SaveOutcome::Saved { .. }));
        let on_disk = lines_of(&std::fs::read(&paths.settings_file).unwrap());
        assert_eq!(on_disk, ["[look]", "form = islands", "bar_style = console"]);
    }

    #[test]
    fn a_doubled_byte_order_mark_refuses_saving_with_its_own_reason() {
        let scratch = ScratchDirectory::new("regression_double_bom");
        let paths = paths(&scratch);
        let bytes = [
            &[0xEF, 0xBB, 0xBF, 0xEF, 0xBB, 0xBF][..],
            b"[look]\r\nform = docked\r\n",
        ]
        .concat();
        put(&paths, &bytes);
        let mut session = session_from_disk(&paths);
        let committed = session.commit(&[Edit::Form(BarForm::Islands)]).unwrap();
        assert!(committed.snapshot.is_none());
        let refused = committed.refused.expect("the refusal is reported");
        assert_eq!(refused, SaveRefused::ExtraByteOrderMark);
        assert!(refused.to_string().contains("extra byte-order mark"));
        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), bytes);
    }

    #[test]
    fn a_crash_mid_save_never_touches_settings_ini() {
        for point in [CrashPoint::DuringTemporaryWrite, CrashPoint::BeforeReplace] {
            let scratch = ScratchDirectory::new(&format!("regression_crash_{point:?}"));
            let paths = paths(&scratch);
            let old = b"; mine\r\n[look]\r\nform = docked\r\n".to_vec();
            put(&paths, &old);
            let mut session = session_from_disk(&paths);
            let snapshot = session
                .commit(&[Edit::Form(BarForm::Islands)])
                .unwrap()
                .snapshot
                .unwrap();
            SIMULATED_CRASH.set(Some(point));
            let crashed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                save(&paths, &snapshot, true)
            }));
            SIMULATED_CRASH.set(None);
            assert!(crashed.is_err());
            assert_eq!(std::fs::read(&paths.settings_file).unwrap(), old, "{point:?}");
            assert!(paths.temporary_file().exists(), "{point:?}");
            // The next start deletes the temporary file unread.
            let restarted = session_from_disk(&paths);
            assert!(!paths.temporary_file().exists());
            assert_eq!(restarted.store().look().form, Some(BarForm::Docked));
            assert_eq!(std::fs::read(&paths.settings_file).unwrap(), old);
        }
    }

    #[test]
    fn a_held_file_fails_the_replace_and_stays_intact() {
        use std::os::windows::fs::OpenOptionsExt;
        let scratch = ScratchDirectory::new("regression_held");
        let paths = paths(&scratch);
        let old = b"[look]\r\nform = docked\r\n".to_vec();
        put(&paths, &old);
        let mut session = session_from_disk(&paths);
        let snapshot = session
            .commit(&[Edit::Form(BarForm::Islands)])
            .unwrap()
            .snapshot
            .unwrap();
        // Shared for reading only: no rename over it.
        let holder = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(1)
            .open(&paths.settings_file)
            .unwrap();
        let outcome = save(&paths, &snapshot, true);
        assert!(matches!(
            outcome,
            SaveOutcome::Failed(SaveFailed::Io {
                step: SaveStep::Replace,
                ..
            })
        ));
        drop(holder);
        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), old);
        assert!(!paths.temporary_file().exists());
    }

    #[test]
    fn a_read_only_save_point_is_pinned_neither_counted_nor_deleted() {
        let scratch = ScratchDirectory::new("regression_pinned_backup");
        let current = scratch.write("settings.ini", b"[look]\r\n");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        let pinned = backups.join(backup_name(NOON - 86_400));
        std::fs::write(&pinned, b"pinned").unwrap();
        set_read_only(&pinned, true);
        let mut now = NOON;
        for _ in 0..12 {
            now += 600;
            take_rolling_backup(&current, &backups, now, false).unwrap();
        }
        assert_eq!(std::fs::read(&pinned).unwrap(), b"pinned");
        assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 10 + 1);
        set_read_only(&pinned, false);
    }

    #[test]
    fn a_folder_named_like_a_save_point_is_skipped() {
        let scratch = ScratchDirectory::new("regression_folder_backup");
        let current = scratch.write("settings.ini", b"[look]\r\n");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(backups.join(backup_name(0))).unwrap();
        let mut now = NOON;
        for _ in 0..12 {
            now += 600;
            take_rolling_backup(&current, &backups, now, false).unwrap();
        }
        assert!(backups.join(backup_name(0)).is_dir());
    }

    #[test]
    fn a_clock_moved_back_keeps_the_save_point_it_just_wrote() {
        let scratch = ScratchDirectory::new("regression_clock_back_full");
        let current = scratch.write("settings.ini", b"[look]\r\nnew\r\n");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        for index in 0..10u64 {
            let future = NOON + 365 * 86_400 + index * 600;
            std::fs::write(backups.join(backup_name(future)), b"old").unwrap();
        }
        take_rolling_backup(&current, &backups, NOON, false).unwrap();
        assert_eq!(
            std::fs::read(backups.join(backup_name(NOON))).unwrap(),
            b"[look]\r\nnew\r\n"
        );
        assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 10);
    }

    #[test]
    fn pruning_never_touches_near_miss_names() {
        let scratch = ScratchDirectory::new("regression_prune_near");
        let current = scratch.write("settings.ini", b"[look]\r\n");
        let backups = scratch.path.join("backups");
        std::fs::create_dir_all(&backups).unwrap();
        let keep = [
            "settings-19700101T000000Z.ini.txt",
            "settings-19700101T000000Z.INI",
            "mine.ini",
            "settings-1970010T1000000Z.ini",
            "settings-19700102T000000z.ini",
        ];
        for name in keep {
            std::fs::write(backups.join(name), b"mine").unwrap();
        }
        let mut now = NOON;
        for _ in 0..15 {
            now += 600;
            take_rolling_backup(&current, &backups, now, false).unwrap();
        }
        for name in keep {
            assert!(backups.join(name).exists(), "{name}");
        }
        assert_eq!(std::fs::read_dir(&backups).unwrap().count(), 10 + keep.len());
    }

    #[test]
    fn the_size_cap_reads_at_8_mb_and_refuses_one_byte_more() {
        let scratch = ScratchDirectory::new("regression_cap");
        let paths = paths(&scratch);
        let mut at_cap = b"[look]\r\nform = islands\r\n".to_vec();
        at_cap.resize(8 * 1024 * 1024 - 2, b';');
        at_cap.extend_from_slice(b"\r\n");
        put(&paths, &at_cap);
        let session = session_from_disk(&paths);
        assert_eq!(session.store().source(), StoreSource::Loaded);
        assert_eq!(session.store().look().form, Some(BarForm::Islands));
        at_cap.push(b';');
        put(&paths, &at_cap);
        let mut over = session_from_disk(&paths);
        assert_eq!(over.store().source(), StoreSource::FailedToLoad);
        let committed = over.commit(&[Edit::Form(BarForm::Docked)]).unwrap();
        assert!(committed.snapshot.is_none());
        assert_eq!(committed.refused, Some(SaveRefused::FailedToLoad));
        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), at_cap);
    }

    #[test]
    fn a_read_only_file_is_refused_and_keeps_its_attribute() {
        let scratch = ScratchDirectory::new("regression_read_only");
        let paths = paths(&scratch);
        let old = b"[look]\r\nform = docked\r\n".to_vec();
        put(&paths, &old);
        set_read_only(&paths.settings_file, true);
        let mut session = session_from_disk(&paths);
        let snapshot = session
            .commit(&[Edit::Form(BarForm::Islands)])
            .unwrap()
            .snapshot
            .unwrap();
        let outcome = save(&paths, &snapshot, true);
        assert!(matches!(outcome, SaveOutcome::Refused(SaveRefused::ReadOnly)));
        assert!(std::fs::metadata(&paths.settings_file).unwrap().permissions().readonly());
        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), old);
        assert!(!paths.temporary_file().exists());
        assert!(!paths.backup_directory.as_ref().unwrap().exists());
        set_read_only(&paths.settings_file, false);
    }

    #[test]
    fn no_backup_location_refuses_and_writes_nothing() {
        let scratch = ScratchDirectory::new("regression_no_local");
        let paths = SettingsPaths {
            backup_directory: None,
            ..paths(&scratch)
        };
        let mut session = session_from_disk(&paths);
        assert_eq!(session.store().source(), StoreSource::Absent);
        let committed = session.commit(&[Edit::Preset(LookPreset::Mono)]).unwrap();
        assert!(committed.snapshot.is_none());
        assert_eq!(committed.refused, Some(SaveRefused::NoBackupLocation));
        assert!(!paths.settings_file.exists());
        assert!(!paths.folder().unwrap().exists());
    }

    #[test]
    fn a_hand_edit_between_click_and_save_survives_and_the_click_replays() {
        let scratch = ScratchDirectory::new("regression_clobber");
        let paths = paths(&scratch);
        put(&paths, b"[look]\r\nform = docked\r\n");
        let mut session = session_from_disk(&paths);
        let snapshot = session
            .commit(&[Edit::Preset(LookPreset::Bridge)])
            .unwrap()
            .snapshot
            .unwrap();
        let hand = b"; notepad\r\n[look]\r\nform = docked\r\n[colors]\r\naccent = ion\r\n".to_vec();
        std::fs::write(&paths.settings_file, &hand).unwrap();
        let SaveOutcome::ChangedOnDisk { bytes } = save(&paths, &snapshot, true) else {
            panic!("the clobber check let the save through");
        };
        assert_eq!(std::fs::read(&paths.settings_file).unwrap(), hand);
        let DiskChange::Reloaded { committed, .. } = session.changed_on_disk(bytes, &mut Vec::new())
        else {
            panic!("no reload");
        };
        let replay = committed.snapshot.unwrap();
        assert!(matches!(save(&paths, &replay, false), SaveOutcome::Saved { .. }));
        let lines = lines_of(&std::fs::read(&paths.settings_file).unwrap());
        assert_eq!(
            lines,
            [
                "; notepad",
                "[look]",
                "form = docked",
                "preset = bridge",
                "[colors]",
                "accent = ion"
            ]
        );
    }

    #[test]
    fn an_undecodable_reload_keeps_the_last_good_look_and_refuses_saving() {
        let loaded = b"[look]\r\nform = islands\r\n";
        let mut session = SettingsSession::new(
            SettingsStore::from_bytes(Some(loaded), &mut Vec::new()).unwrap(),
            Some(loaded.to_vec()),
            true,
        );
        let utf32 = vec![0xFF, 0xFE, 0, 0, b'x', 0, 0, 0];
        let change = session.changed_on_disk(Some(utf32.clone()), &mut Vec::new());
        let DiskChange::Unreadable { reason } = change else {
            panic!("expected an unreadable file, got {change:?}");
        };
        assert!(reason.contains("UTF-32"));
        assert_eq!(session.store().look().form, Some(BarForm::Islands));
        let committed = session.commit(&[Edit::BarStyle(BarStyle::Console)]).unwrap();
        assert_eq!(committed.refused, Some(SaveRefused::FailedToLoad));
        assert!(!SaveRefused::FailedToLoad.to_string().contains("startup"));
        assert!(matches!(
            session.changed_on_disk(Some(utf32), &mut Vec::new()),
            DiskChange::Unchanged
        ));
        // Once it reads again, it reloads, the unsaved edit replays, and saving
        // resumes.
        let fixed = session.changed_on_disk(Some(b"[look]\r\n".to_vec()), &mut Vec::new());
        let DiskChange::Reloaded { committed, .. } = fixed else {
            panic!("expected a reload, got {fixed:?}");
        };
        assert!(committed.snapshot.is_some());
        assert_eq!(session.store().look().bar_style, Some(BarStyle::Console));
    }

    #[test]
    fn a_utf16_file_is_rewritten_as_utf8() {
        let scratch = ScratchDirectory::new("regression_utf16");
        let paths = paths(&scratch);
        put(&paths, &utf16([0xFF, 0xFE], "[look]\r\nform = docked\r\n", u16::to_le_bytes));
        let mut session = session_from_disk(&paths);
        let snapshot = session
            .commit(&[Edit::Form(BarForm::Islands)])
            .unwrap()
            .snapshot
            .unwrap();
        assert!(matches!(save(&paths, &snapshot, true), SaveOutcome::Saved { .. }));
        assert_eq!(
            std::fs::read(&paths.settings_file).unwrap(),
            b"[look]\r\nform = islands\r\n"
        );
    }
}
