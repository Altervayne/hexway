//! The editors' invariants: records read as written and in run order, a
//! change touches only the keys it owns, steps renumber 1 to n, a deletion
//! takes along what points at it, and no change leaves a usable record
//! unusable.

use super::{RecordEdit, RecordRefusal, editor_records, record_operations};
use crate::config::start::IdSource;
use crate::config::{SettingsStore, StoreOperation, store_from_text};

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

const FILE: &str = "\
[command.c1]
kind = open
name = Repo
target = path:F:\\Dev\\hexway
[routine.r1]
name = Start work
finish_on = s2
[routine_step.r1.s2]
order = 2
kind = wait
milliseconds = 500
[routine_step.r1.s1]
order = 1
kind = command
target = command.c1
custom = kept
[page.p1]
order = 1
[tile.t1]
parent = page.p1
order = 1
target = routine.r1
[tile.t2]
parent = page.p1
order = 2
target = command.c1
[start]
band = builtin:lock, routine.r1, command.c1
";

fn applied(store: &SettingsStore, edit: RecordEdit) -> SettingsStore {
    let step = record_operations(store, &edit, &mut Counting(0), &[]).expect("a change");
    store
        .with_operations(&step.operations)
        .expect("it applies")
        .0
}

#[test]
fn records_read_as_written_with_steps_in_run_order() {
    let records = editor_records(&store_from_text(FILE));
    assert_eq!(records.commands.len(), 1);
    let routine = &records.routines[0];
    let order: Vec<&str> = routine
        .steps
        .iter()
        .map(|step| step.keys.id.as_str())
        .collect();
    assert_eq!(order, ["s1", "s2"]);
    assert_eq!(routine.steps[0].keys.value("custom"), Some("kept"));
}

#[test]
fn a_step_with_unreadable_lines_is_listed_not_hidden() {
    let text = format!("{FILE}[routine_step.r1.bad]\norder = 3\nthis line has no equals\n");
    let records = editor_records(&store_from_text(&text));
    let step = records.routines[0].steps.last().expect("a step");
    assert_eq!((step.keys.id.as_str(), step.readable), ("bad", false));
}

#[test]
fn a_change_sets_only_the_keys_that_change() {
    let store = store_from_text(FILE);
    let edit = RecordEdit::SetKeys {
        record: "command.c1".to_owned(),
        keys: vec![
            ("name".to_owned(), Some("Repo".to_owned())),
            ("kind".to_owned(), Some("open".to_owned())),
        ],
    };
    assert_eq!(
        record_operations(&store, &edit, &mut Counting(0), &[]),
        Err(RecordRefusal::NothingChanged)
    );
}

#[test]
fn an_added_step_lands_after_the_one_asked_and_the_steps_renumber() {
    let store = store_from_text(FILE);
    let after = applied(
        &store,
        RecordEdit::AddStep {
            routine: "routine.r1".to_owned(),
            after: Some("routine_step.r1.s1".to_owned()),
            keys: vec![
                ("kind".to_owned(), "wait".to_owned()),
                ("milliseconds".to_owned(), "1000".to_owned()),
            ],
        },
    );
    let records = editor_records(&after);
    let steps = &records.routines[0].steps;
    let orders: Vec<(&str, Option<&str>)> = steps
        .iter()
        .map(|step| (step.keys.id.as_str(), step.keys.value("order")))
        .collect();
    assert_eq!(
        orders,
        [
            ("s1", Some("1")),
            ("00000001", Some("2")),
            ("s2", Some("3"))
        ]
    );
    assert!(after.start().routines()[0].usable);
}

#[test]
fn moving_a_step_changes_the_fingerprint_and_renumbering_alone_does_not() {
    let store = store_from_text(FILE);
    let before = store.start().routines()[0].fingerprint.clone();
    let moved = applied(
        &store,
        RecordEdit::MoveStep {
            routine: "routine.r1".to_owned(),
            step: "routine_step.r1.s1".to_owned(),
            down: true,
        },
    );
    assert_ne!(moved.start().routines()[0].fingerprint, before);
    let renumbered = store
        .with_operations(&[StoreOperation::SetKey {
            section: "routine_step.r1.s2".to_owned(),
            key: "order".to_owned(),
            value: "20".to_owned(),
        }])
        .expect("it applies")
        .0;
    assert_eq!(renumbered.start().routines()[0].fingerprint, before);
}

#[test]
fn removing_the_finish_on_step_takes_finish_on_along() {
    let after = applied(
        &store_from_text(FILE),
        RecordEdit::RemoveStep {
            routine: "routine.r1".to_owned(),
            step: "routine_step.r1.s2".to_owned(),
        },
    );
    let routine = &after.start().routines()[0];
    assert_eq!(routine.finish_on, None);
    assert_eq!(routine.step_count, 1);
}

#[test]
fn a_change_that_would_leave_a_usable_record_unusable_is_refused() {
    let store = store_from_text(FILE);
    let emptied = RecordEdit::SetKeys {
        record: "routine_step.r1.s2".to_owned(),
        keys: vec![("milliseconds".to_owned(), None)],
    };
    assert_eq!(
        record_operations(&store, &emptied, &mut Counting(0), &[]),
        Err(RecordRefusal::WouldBreak("routine.r1".to_owned()))
    );
    let bad_target = RecordEdit::SetKeys {
        record: "command.c1".to_owned(),
        keys: vec![("target".to_owned(), Some("nonsense".to_owned()))],
    };
    assert_eq!(
        record_operations(&store, &bad_target, &mut Counting(0), &[]),
        Err(RecordRefusal::WouldBreak("command.c1".to_owned()))
    );
}

#[test]
fn deleting_a_routine_takes_its_steps_tiles_and_side_panel_entry_along() {
    let text = format!("{FILE}[routine_step.r1.bad]\nno equals here\n");
    let after = applied(
        &store_from_text(&text),
        RecordEdit::DeleteRoutine {
            routine: "routine.r1".to_owned(),
        },
    );
    let names = after.start().span_names().join(" ");
    assert!(!names.contains("routine"), "{names}");
    assert!(!names.contains("tile.t1"), "{names}");
    let side = after.setting_text(crate::config::SettingKey::StartSideItems).expect("written");
    assert!(side.starts_with("icons: builtin:lock command.c1, builtin:user_folder, "), "{side}");
    let band = after.line_texts().into_iter().filter(|line| line.starts_with("band")).count();
    assert_eq!(band, 0, "the band goes in the same step");
}

#[test]
fn a_command_a_routine_runs_is_not_deleted() {
    let store = store_from_text(FILE);
    let edit = RecordEdit::DeleteCommand {
        command: "command.c1".to_owned(),
    };
    assert_eq!(
        record_operations(&store, &edit, &mut Counting(0), &[]),
        Err(RecordRefusal::InUse("routine.r1".to_owned()))
    );
}

#[test]
fn a_command_made_a_routine_takes_its_place_on_tiles_and_the_side_panel() {
    let text = FILE.replace(
        "kind = command\ntarget = command.c1",
        "kind = wait\nmilliseconds = 1",
    );
    let store = store_from_text(&text);
    let step = record_operations(
        &store,
        &RecordEdit::CommandToRoutine {
            command: "command.c1".to_owned(),
        },
        &mut Counting(0),
        &[],
    )
    .expect("a change");
    assert_eq!(step.created.as_deref(), Some("routine.00000001"));
    let after = store
        .with_operations(&step.operations)
        .expect("it applies")
        .0;
    assert!(after.start().commands().is_empty());
    let routine = after
        .start()
        .routines()
        .iter()
        .find(|routine| routine.id == "00000001")
        .expect("the routine");
    assert!(routine.usable);
    assert_eq!(routine.name, "Repo");
    let side = after.setting_text(crate::config::SettingKey::StartSideItems).expect("written");
    assert!(side.starts_with("icons: builtin:lock routine.r1 routine.00000001, "), "{side}");
    let tiles = editor_records(&after);
    assert!(tiles.commands.is_empty());
}

#[test]
fn a_new_routine_draws_an_id_no_history_holds() {
    let store = store_from_text(FILE);
    let held = vec!["00000001".to_owned()];
    let step = record_operations(
        &store,
        &RecordEdit::NewRoutine {
            name: "Morning".to_owned(),
        },
        &mut Counting(0),
        &held,
    )
    .expect("a change");
    assert_eq!(step.created.as_deref(), Some("routine.00000002"));
}

#[test]
fn arguments_replace_the_numbered_keys_whole() {
    let text = "[routine.r]\n[routine_step.r.s]\norder = 1\nkind = run\nprogram = x.exe\nargument.1 = a\nargument.3 = c\n";
    let after = applied(
        &store_from_text(text),
        RecordEdit::SetArguments {
            record: "routine_step.r.s".to_owned(),
            arguments: vec!["one".to_owned(), "two".to_owned()],
        },
    );
    let records = editor_records(&after);
    let step = &records.routines[0].steps[0].keys;
    assert_eq!(step.arguments(), ["one".to_owned(), "two".to_owned()]);
    assert_eq!(step.argument_keys(), ["argument.1", "argument.2"]);
}
