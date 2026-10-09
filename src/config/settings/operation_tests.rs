//! The store operations, the undo history and the pinned save points against
//! throwaway text: placement, every copy removed, replay that changes nothing
//! the second time, compare-and-set that skips what changed by hand, and the
//! pins that ride on every snapshot until a save lands.
#[cfg(test)]
mod tests {

    use crate::config::settings::{
        BackupPin, DiskChange, EditRefused, History, SettingsSession, SettingsStore, Step,
        StepDirection, StoreOperation, plan_step,
    };

    fn store(text: &str) -> SettingsStore {
        SettingsStore::from_bytes(Some(text.as_bytes()), &mut Vec::new()).expect("decodes")
    }

    fn lines(store: &SettingsStore) -> Vec<String> {
        store.line_texts()
    }

    fn set(section: &str, key: &str, value: &str) -> StoreOperation {
        StoreOperation::SetKey {
            section: section.to_owned(),
            key: key.to_owned(),
            value: value.to_owned(),
        }
    }

    fn insert(section: &str, record: &[&str]) -> StoreOperation {
        StoreOperation::InsertRecord {
            section: section.to_owned(),
            lines: record.iter().map(|line| (*line).to_owned()).collect(),
            after: None,
        }
    }

    fn remove(section: &str) -> StoreOperation {
        StoreOperation::RemoveRecord {
            section: section.to_owned(),
        }
    }

    fn applied(current: &SettingsStore, operations: &[StoreOperation]) -> SettingsStore {
        current.with_operations(operations).expect("applies").0
    }

    // ##############
    // # Operations #
    // ##############

    #[test]
    fn a_set_on_a_record_the_file_no_longer_holds_is_refused() {
        let current = store("[look]\nform = docked\n");
        assert_eq!(
            current
                .with_operations(&[set("tile.gone", "order", "2")])
                .err(),
            Some(EditRefused::RecordMissing {
                record: "tile.gone".to_owned()
            })
        );
        // A singleton that is missing is appended, as it always was.
        let appended = applied(&current, &[set("start", "lock_layout", "true")]);
        assert!(
            lines(&appended).ends_with(&["[start]".to_owned(), "lock_layout = true".to_owned()])
        );
    }

    #[test]
    fn a_removal_takes_every_copy_with_its_interior_comments_and_keeps_the_one_above() {
        let text = "; about tile a\n[tile.a]\nparent = page.p\n; inside\norder = 1\n\n[tile.b]\n\
                parent = page.p\n\n[TILE.A]\norder = 9\n# after\n";
        let removed = applied(&store(text), &[remove("tile.a")]);
        assert_eq!(
            lines(&removed),
            [
                "; about tile a",
                "",
                "[tile.b]",
                "parent = page.p",
                "",
                "# after"
            ]
        );
    }

    #[test]
    fn an_insert_follows_the_last_record_of_its_class_with_one_blank_line() {
        let text = "[page.p]\norder = 1\n[tile.a]\nparent = page.p\n; introduces the command\n\
                [command.c]\nname = x\n";
        let inserted = applied(
            &store(text),
            &[insert("tile.b", &["[tile.b]", "parent = page.p"])],
        );
        assert_eq!(
            lines(&inserted),
            [
                "[page.p]",
                "order = 1",
                "[tile.a]",
                "parent = page.p",
                "",
                "[tile.b]",
                "parent = page.p",
                "",
                "; introduces the command",
                "[command.c]",
                "name = x"
            ]
        );
        let step = applied(
            &store("[routine.r]\nname = R\n[routine_step.r.s1]\norder = 1\n[page.p]\n"),
            &[insert(
                "routine_step.r.s2",
                &["[routine_step.r.s2]", "order = 2"],
            )],
        );
        assert_eq!(
            lines(&step)[..6],
            [
                "[routine.r]",
                "name = R",
                "[routine_step.r.s1]",
                "order = 1",
                "",
                "[routine_step.r.s2]"
            ]
        );
        let at_end = applied(
            &store("[look]\nform = docked\n"),
            &[insert("page.p", &["[page.p]"])],
        );
        assert_eq!(lines(&at_end), ["[look]", "form = docked", "", "[page.p]"]);
    }

    #[test]
    fn every_operation_replays_without_changing_anything_the_second_time() {
        let text = "[page.p]\norder = 1\n[tile.a]\nparent = page.p\nlabel = A\n";
        let operations = [
            set("tile.a", "order", "1"),
            StoreOperation::RemoveKey {
                section: "tile.a".to_owned(),
                key: "label".to_owned(),
            },
            insert("tile.b", &["[tile.b]", "parent = page.p"]),
            remove("page.gone"),
        ];
        let once = applied(&store(text), &operations);
        let (twice, changes) = once.with_operations(&operations).unwrap();
        assert_eq!(lines(&twice), lines(&once));
        assert!(changes.is_empty(), "{changes:?}");
    }

    #[test]
    fn an_unterminated_header_and_every_line_outside_an_operation_survive() {
        let text = "; head\n[tile.x\nparent = page.p\n[page.p]\norder = 1\n# tail\n";
        let before: Vec<String> = text.lines().map(str::to_owned).collect();
        for operation in [
            set("page.p", "name", "Work"),
            remove("tile.x"),
            insert("tile.y", &["[tile.y]", "parent = page.p"]),
            remove("page.p"),
        ] {
            let after = lines(&applied(&store(text), std::slice::from_ref(&operation)));
            let mut remaining = after.iter();
            let kept = before
                .iter()
                .filter(|line| !line.starts_with("[page.p]") && !line.starts_with("order"))
                .all(|line| remaining.any(|candidate| candidate == line));
            assert!(kept, "{operation:?}: {after:?}");
            assert!(after.contains(&"[tile.x".to_owned()), "{operation:?}");
        }
    }

    #[test]
    fn a_key_removal_takes_every_entry_of_that_key() {
        let start = store(
            "[tile.a]
parent = page.p
label = One
order = 1
label = Two
",
        );
        let removed = applied(
            &start,
            &[StoreOperation::RemoveKey {
                section: "tile.a".to_owned(),
                key: "label".to_owned(),
            }],
        );
        assert_eq!(
            lines(&removed),
            ["[tile.a]", "parent = page.p", "order = 1"]
        );
    }

    // ###########
    // # History #
    // ###########

    /// Commit `operations` as a step and record it.
    fn commit(
        current: &SettingsStore,
        operations: &[StoreOperation],
        history: &mut History,
    ) -> SettingsStore {
        let (next, changes) = current.with_operations(operations).unwrap();
        history.record(Step {
            label: "step".to_owned(),
            changes,
        });
        next
    }

    fn walk(
        current: &SettingsStore,
        history: &mut History,
        direction: StepDirection,
    ) -> (SettingsStore, usize) {
        let step = match direction {
            StepDirection::Undo => history.take_undo(),
            StepDirection::Redo => history.take_redo(),
        }
        .expect("a step to walk");
        let plan = plan_step(&step, current, direction);
        match direction {
            StepDirection::Undo => history.undone(step),
            StepDirection::Redo => history.redone(step),
        }
        (applied(current, &plan.operations), plan.skipped)
    }

    #[test]
    fn every_kind_of_change_walks_back_and_forward_to_the_same_lines() {
        let text = "[hexway]\nschema = 1\n[page.p]\norder = 1\n; mine\n[tile.a]\nparent = page.p\n\
                order = 1\nlabel = A\n";
        let start = store(text);
        let mut history = History::new();
        let edited = commit(
            &start,
            &[
                set("tile.a", "order", "2"),
                StoreOperation::RemoveKey {
                    section: "tile.a".to_owned(),
                    key: "label".to_owned(),
                },
                insert("tile.b", &["[tile.b]", "parent = page.p", "order = 1"]),
                remove("page.p"),
            ],
            &mut history,
        );
        let text_lines = |store: &SettingsStore| -> Vec<String> {
            lines(store)
                .into_iter()
                .filter(|line| !line.is_empty())
                .collect()
        };
        let (undone, skipped) = walk(&edited, &mut history, StepDirection::Undo);
        assert_eq!(skipped, 0);
        assert_eq!(text_lines(&undone), text_lines(&start));
        let (redone, skipped) = walk(&undone, &mut history, StepDirection::Redo);
        assert_eq!(skipped, 0);
        assert_eq!(text_lines(&redone), text_lines(&edited));
    }

    #[test]
    fn a_change_made_since_by_hand_is_skipped_and_counted() {
        let start = store("[page.p]\norder = 1\n[tile.a]\nparent = page.p\norder = 1\n");
        let mut history = History::new();
        let edited = commit(
            &start,
            &[
                set("tile.a", "order", "2"),
                insert("tile.b", &["[tile.b]", "parent = page.p"]),
            ],
            &mut history,
        );
        let by_hand = applied(
            &edited,
            &[set("tile.a", "order", "7"), set("tile.b", "label", "Mine")],
        );
        let (undone, skipped) = walk(&by_hand, &mut history, StepDirection::Undo);
        assert_eq!(skipped, 2);
        assert_eq!(lines(&undone), lines(&by_hand));
    }

    #[test]
    fn a_key_of_a_record_removed_since_is_skipped_and_never_makes_an_orphan() {
        let start = store("[page.p]\norder = 1\n[tile.a]\nparent = page.p\nlabel = A\n");
        let mut history = History::new();
        let removal = StoreOperation::RemoveKey {
            section: "tile.a".to_owned(),
            key: "label".to_owned(),
        };
        let edited = commit(&start, &[removal], &mut history);
        let by_hand = applied(&edited, &[remove("tile.a")]);
        let (undone, skipped) = walk(&by_hand, &mut history, StepDirection::Undo);
        assert_eq!(skipped, 1);
        assert_eq!(lines(&undone), lines(&by_hand));
    }

    #[test]
    fn a_removed_record_comes_back_verbatim_with_its_id_after_the_record_before_it() {
        let start = store(
            "[page.p]\norder = 1\n[tile.a]\nparent = page.p\n; keep me\norder = 1\n[tile.z]\nparent = page.p\n",
        );
        let mut history = History::new();
        let edited = commit(&start, &[remove("tile.a")], &mut history);
        let (undone, _) = walk(&edited, &mut history, StepDirection::Undo);
        let restored = lines(&undone);
        let at = restored.iter().position(|line| line == "[tile.a]").unwrap();
        assert_eq!(
            restored[at + 1..at + 4],
            ["parent = page.p", "; keep me", "order = 1"]
        );
        assert!(restored.iter().position(|line| line == "[page.p]").unwrap() < at);
        assert!(at < restored.iter().position(|line| line == "[tile.z]").unwrap());
    }

    #[test]
    fn the_history_keeps_fifty_steps_and_a_new_step_clears_redo() {
        let mut current = store("[page.p]\norder = 1\n");
        let mut history = History::new();
        for value in 2..60 {
            current = commit(
                &current,
                &[set("page.p", "order", &value.to_string())],
                &mut history,
            );
        }
        let mut undone = 0;
        while history.can_undo() {
            let step = history.take_undo().unwrap();
            history.undone(step);
            undone += 1;
        }
        assert_eq!(undone, 50);
        assert!(history.can_redo());
        commit(&current, &[set("page.p", "name", "Work")], &mut history);
        assert!(!history.can_redo());
    }

    #[test]
    fn two_histories_never_clobber_each_other() {
        let start = store("[page.p]\norder = 1\n[tile.a]\nparent = page.p\norder = 1\n");
        let mut settings_history = History::new();
        let mut start_history = History::new();
        let older = commit(
            &start,
            &[set("tile.a", "order", "5")],
            &mut settings_history,
        );
        let newer = commit(&older, &[set("tile.a", "order", "6")], &mut start_history);
        // The older step no longer holds: the tile moved since.
        let (undone, skipped) = walk(&newer, &mut settings_history, StepDirection::Undo);
        assert_eq!(skipped, 1);
        assert!(lines(&undone).contains(&"order = 6".to_owned()));
    }

    // ########
    // # Pins #
    // ########

    fn session(text: &str) -> SettingsSession {
        SettingsSession::new(store(text), Some(text.as_bytes().to_vec()), true)
    }

    #[test]
    fn a_pin_rides_on_every_snapshot_until_a_save_lands() {
        let mut session = session("[page.p]\norder = 1\n");
        let first = session
            .commit_operations(&[set("page.p", "name", "A")], Some(BackupPin::BeforeReset))
            .unwrap()
            .snapshot
            .unwrap();
        assert_eq!(first.pins, [BackupPin::BeforeReset]);
        let second = session
            .commit_operations(&[set("page.p", "name", "B")], None)
            .unwrap()
            .snapshot
            .unwrap();
        assert_eq!(
            second.pins,
            [BackupPin::BeforeReset],
            "the newer snapshot still carries it"
        );
        session.saved(second.revision, second.bytes);
        let third = session
            .commit_operations(&[set("page.p", "name", "C")], None)
            .unwrap()
            .snapshot
            .unwrap();
        assert!(third.pins.is_empty());
    }

    #[test]
    fn a_step_that_removes_ten_records_pins_a_large_delete() {
        let mut text = String::from("[page.p]\norder = 1\n");
        for index in 0..10 {
            text.push_str(&format!("[tile.t{index}]\nparent = page.p\n"));
        }
        let mut session = session(&text);
        let operations: Vec<StoreOperation> = (0..10)
            .map(|index| remove(&format!("tile.t{index}")))
            .collect();
        let snapshot = session
            .commit_operations(&operations, None)
            .unwrap()
            .snapshot
            .unwrap();
        assert_eq!(snapshot.pins, [BackupPin::LargeDelete]);
    }

    #[test]
    fn a_file_deleted_or_emptied_under_hexway_hands_back_the_last_bytes_it_held() {
        let text = "[page.p]\norder = 1\n";
        for (bytes, pin) in [
            (None, BackupPin::Removed),
            (Some(Vec::new()), BackupPin::BeforeEmpty),
        ] {
            let mut session = session(text);
            // An unsaved edit: the copy is of what Hexway last loaded or
            // wrote, never of a rolling save point.
            session
                .commit_operations(&[set("page.p", "name", "Work")], None)
                .unwrap();
            match session.changed_on_disk(bytes, &mut Vec::new()) {
                DiskChange::Reloaded {
                    kept_content,
                    emptied,
                    ..
                } => {
                    let kept = kept_content.expect("the file held something");
                    assert_eq!(kept.bytes, text.as_bytes());
                    assert_eq!(kept.pin, pin);
                    assert!(emptied);
                }
                other => panic!("expected a reload, got {other:?}"),
            }
        }
        let mut edited = session(text);
        let changed = edited.changed_on_disk(Some(b"; mine\n".to_vec()), &mut Vec::new());
        assert!(matches!(
            changed,
            DiskChange::Reloaded {
                kept_content: None,
                emptied: false,
                ..
            }
        ));
    }

    #[test]
    fn a_file_that_loaded_empty_pins_the_last_good_save_point_on_the_first_save() {
        let mut session = session("\r\n\r\n");
        let snapshot = session
            .commit_operations(&[set("look", "form", "islands")], None)
            .unwrap()
            .snapshot
            .unwrap();
        assert_eq!(snapshot.pins, [BackupPin::BeforeEmpty]);
    }

    #[test]
    fn a_save_of_an_older_revision_keeps_the_pin_a_newer_step_called_for() {
        let mut session = session("[page.p]\norder = 1\n");
        let first = session
            .commit_operations(&[set("page.p", "name", "A")], Some(BackupPin::BeforeReset))
            .unwrap()
            .snapshot
            .unwrap();
        session
            .commit_operations(&[set("page.p", "name", "B")], Some(BackupPin::LargeDelete))
            .unwrap();
        session.saved(first.revision, first.bytes);
        let later = session
            .snapshot_unsaved()
            .snapshot
            .expect("B is still unsaved");
        assert_eq!(later.pins, [BackupPin::LargeDelete]);
    }

    #[test]
    fn the_history_holds_at_most_four_megabytes_of_text() {
        use crate::config::settings::operation::{Change, RecordLines};
        let mut history = History::new();
        for index in 0..3 {
            history.record(Step {
                label: format!("big {index}"),
                changes: vec![Change::Record {
                    section: format!("tile.big{index}"),
                    before: None,
                    after: Some(RecordLines {
                        lines: vec!["x".repeat(1_500_000)],
                        preceding: None,
                    }),
                }],
            });
        }
        let mut kept = 0;
        while let Some(step) = history.take_undo() {
            history.undone(step);
            kept += 1;
        }
        assert_eq!(kept, 2, "the oldest step went to stay under the bound");
    }

    #[test]
    fn undoing_a_removal_put_back_by_hand_is_skipped_and_counted() {
        let start = store("[page.p]\norder = 1\n[tile.a]\nparent = page.p\norder = 1\n");
        let mut history = History::new();
        let edited = commit(&start, &[remove("tile.a")], &mut history);
        let by_hand = applied(
            &edited,
            &[insert("tile.a", &["[tile.a]", "parent = page.p"])],
        );
        let step = history.take_undo().expect("the removal");
        let plan = plan_step(&step, &by_hand, StepDirection::Undo);
        assert_eq!(plan.skipped, 1);
        assert!(plan.operations.is_empty());
    }

    // ###################
    // # Record registry #
    // ###################

    #[test]
    fn a_set_on_a_missing_record_of_any_class_is_refused_never_a_ghost_header() {
        let current = store("[look]\nform = docked\n");
        for section in ["pin.gone", "hive.gone", "hive_member.gone.x", "screen.gone"] {
            assert_eq!(
                current.with_operations(&[set(section, "order", "2")]).err(),
                Some(EditRefused::RecordMissing {
                    record: section.to_owned()
                }),
                "{section}"
            );
        }
    }

    #[test]
    fn undoing_a_key_change_on_a_deleted_pin_never_recreates_it() {
        let start = store("[pin.a]\norder = 1\ntarget = path:C:\\x.exe\n");
        let mut history = History::new();
        let edited = commit(&start, &[set("pin.a", "order", "2")], &mut history);
        let deleted = applied(&edited, &[remove("pin.a")]);
        let (undone, skipped) = walk(&deleted, &mut history, StepDirection::Undo);
        assert_eq!(skipped, 1);
        assert!(!lines(&undone).iter().any(|line| line.contains("[pin.a]")));
    }

    #[test]
    fn a_child_named_by_its_header_comes_back_only_with_its_parent() {
        let start = store("[hive.w]\nname = W\n[hive_member.w.notes]\norder = 1\n");
        let mut history = History::new();
        let edited = commit(&start, &[remove("hive_member.w.notes")], &mut history);
        let parent_gone = applied(&edited, &[remove("hive.w")]);
        let (undone, skipped) = walk(&parent_gone, &mut history, StepDirection::Undo);
        assert_eq!(skipped, 1);
        assert!(
            !lines(&undone)
                .iter()
                .any(|line| line.contains("hive_member"))
        );
        let mut kept_parent = History::new();
        let removed = commit(&start, &[remove("hive_member.w.notes")], &mut kept_parent);
        let (restored, skipped) = walk(&removed, &mut kept_parent, StepDirection::Undo);
        assert_eq!(skipped, 0);
        assert!(
            lines(&restored)
                .iter()
                .any(|line| line.contains("[hive_member.w.notes]"))
        );
    }

    #[test]
    fn undoing_a_creation_keeps_the_parent_of_a_child_that_changed_since() {
        let start = store("[look]\nform = docked\n");
        let mut history = History::new();
        let created = commit(
            &start,
            &[
                insert("hive.w", &["[hive.w]", "name = W"]),
                insert(
                    "hive_arrangement.w.a",
                    &["[hive_arrangement.w.a]", "saved = 1"],
                ),
            ],
            &mut history,
        );
        let changed = applied(&created, &[set("hive_arrangement.w.a", "saved", "2")]);
        let (undone, skipped) = walk(&changed, &mut history, StepDirection::Undo);
        assert_eq!(skipped, 2);
        let text = lines(&undone);
        assert!(text.iter().any(|line| line.contains("[hive.w]")));
        assert!(
            text.iter()
                .any(|line| line.contains("[hive_arrangement.w.a]"))
        );
    }

    #[test]
    fn a_screen_record_is_never_part_of_a_step() {
        let start = store("[look]\nform = docked\n");
        let mut history = History::new();
        let created = commit(
            &start,
            &[
                insert("screen.s1", &["[screen.s1]", "edid_product = A0B4"]),
                insert("hive.w", &["[hive.w]", "name = W"]),
            ],
            &mut history,
        );
        let (undone, _) = walk(&created, &mut history, StepDirection::Undo);
        let text = lines(&undone);
        assert!(text.iter().any(|line| line.contains("[screen.s1]")));
        assert!(!text.iter().any(|line| line.contains("[hive.w]")));
    }

    #[test]
    fn undo_keeps_every_ancestor_of_a_child_that_changed_since() {
        let start = store("[look]\nform = docked\n");
        let mut history = History::new();
        let created = commit(
            &start,
            &[
                insert("page.p", &["[page.p]", "order = 1"]),
                insert("folder.f", &["[folder.f]", "parent = page.p", "order = 1"]),
                insert(
                    "tile.t",
                    &[
                        "[tile.t]",
                        "parent = folder.f",
                        "order = 1",
                        r"target = path:C:\x.exe",
                    ],
                ),
            ],
            &mut history,
        );
        let changed = applied(&created, &[set("tile.t", "order", "2")]);
        let (undone, skipped) = walk(&changed, &mut history, StepDirection::Undo);
        assert_eq!(skipped, 3);
        let text = lines(&undone);
        assert!(text.iter().any(|line| line.contains("[tile.t]")));
        assert!(text.iter().any(|line| line.contains("[folder.f]")));
        assert!(text.iter().any(|line| line.contains("[page.p]")));
    }
}
