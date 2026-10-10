//! The editors' safety through every change: a record that asks before
//! every run, for "Ask first" or for a step that cannot be undone, still
//! asks after any change that keeps what it runs; removals take only what
//! they name, renumber what stays and leave nothing pointing at a gone step.

use super::{RecordEdit, editor_records, record_operations};
use crate::config::start::IdSource;
use crate::config::{SettingsStore, TileTarget, store_from_text};

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

const FILE: &str = "\
[command.ask]
kind = run
name = Wipe
program = C:\\Tools\\wipe.exe
ask_first = true
[command.down]
kind = action
name = Off
action = shut_down
[command.plain]
kind = run
name = Build
program = cargo.exe
[routine.r1]
name = Close up
finish_on = s3
[routine_step.r1.s1]
order = 1
kind = run
program = C:\\Tools\\wipe.exe
ask_first = true
[routine_step.r1.s2]
order = 2
kind = action
action = restart
[routine_step.r1.s3]
order = 3
kind = wait
milliseconds = 500
[routine.r2]
name = Careful
[routine_step.r2.only]
order = 1
kind = run
program = C:\\Tools\\wipe.exe
ask_first = true
";

fn applied(store: &SettingsStore, edit: &RecordEdit) -> (SettingsStore, Option<String>) {
    let step = record_operations(store, edit, &mut Counting(0x500), &[]).expect("a change");
    let after = store
        .with_operations(&step.operations)
        .expect("it applies")
        .0;
    (after, step.created)
}

fn routine(id: &str) -> TileTarget {
    TileTarget::Routine(id.to_owned())
}

/// How many steps of routine `id` ask first, and how many cannot be undone.
fn step_rules(store: &SettingsStore, id: &str) -> (usize, usize) {
    let records = store.start();
    let found = records.routines().iter().find(|held| held.id == id);
    let steps = found.map(|held| held.steps.as_slice()).unwrap_or_default();
    let asking = steps.iter().filter(|step| step.ask_first).count();
    let lasting = steps
        .iter()
        .filter(|step| match &step.run {
            crate::config::StepRun::Do(run) => run.is_destructive(),
            _ => false,
        })
        .count();
    (asking, lasting)
}

#[test]
fn a_command_made_a_routine_asks_exactly_as_the_command_did() {
    let store = store_from_text(FILE);
    for command in ["ask", "down", "plain"] {
        let asked = store
            .start()
            .asks_anyway(&TileTarget::Command(command.to_owned()));
        let edit = RecordEdit::CommandToRoutine {
            command: format!("command.{command}"),
        };
        let (after, created) = applied(&store, &edit);
        let id = created.expect("a routine").replace("routine.", "");
        assert!(
            after
                .start()
                .routines()
                .iter()
                .any(|held| held.id == id && held.usable)
        );
        assert_eq!(after.start().asks_anyway(&routine(&id)), asked, "{command}");
    }
}

#[test]
fn moving_copying_adding_and_removing_steps_keep_every_ask() {
    let store = store_from_text(FILE);
    let section = |step: &str| format!("routine_step.r1.{step}");
    let edits = [
        RecordEdit::MoveStep {
            routine: "routine.r1".to_owned(),
            step: section("s1"),
            down: true,
        },
        RecordEdit::MoveStep {
            routine: "routine.r1".to_owned(),
            step: section("s2"),
            down: false,
        },
        RecordEdit::DuplicateStep {
            routine: "routine.r1".to_owned(),
            step: section("s1"),
        },
        RecordEdit::DuplicateStep {
            routine: "routine.r1".to_owned(),
            step: section("s2"),
        },
        RecordEdit::AddStep {
            routine: "routine.r1".to_owned(),
            after: Some(section("s1")),
            keys: vec![
                ("kind".to_owned(), "wait".to_owned()),
                ("milliseconds".to_owned(), "1".to_owned()),
            ],
        },
        RecordEdit::RemoveStep {
            routine: "routine.r1".to_owned(),
            step: section("s3"),
        },
    ];
    let before = step_rules(&store, "r1");
    for edit in &edits {
        let (after, _) = applied(&store, edit);
        assert!(after.start().asks_anyway(&routine("r1")), "{edit:?}");
        let (asking, lasting) = step_rules(&after, "r1");
        assert!(asking >= before.0 && lasting >= before.1, "{edit:?}");
        if let RecordEdit::DuplicateStep { .. } = edit {
            assert_eq!(asking + lasting, before.0 + before.1 + 1, "{edit:?}");
        }
    }
}

#[test]
fn a_copied_ask_first_step_asks_once_its_original_is_gone() {
    let store = store_from_text(FILE);
    let (copied, _) = applied(
        &store,
        &RecordEdit::DuplicateStep {
            routine: "routine.r2".to_owned(),
            step: "routine_step.r2.only".to_owned(),
        },
    );
    let (after, _) = applied(
        &copied,
        &RecordEdit::RemoveStep {
            routine: "routine.r2".to_owned(),
            step: "routine_step.r2.only".to_owned(),
        },
    );
    assert_eq!(step_rules(&after, "r2"), (1, 0));
    assert!(after.start().asks_anyway(&routine("r2")));
}

#[test]
fn removing_a_step_renumbers_the_rest_and_forgets_it_as_the_finish() {
    let store = store_from_text(FILE);
    let (first_gone, _) = applied(
        &store,
        &RecordEdit::RemoveStep {
            routine: "routine.r1".to_owned(),
            step: "routine_step.r1.s1".to_owned(),
        },
    );
    let records = editor_records(&first_gone);
    let orders: Vec<Option<&str>> = records.routines[0]
        .steps
        .iter()
        .map(|step| step.keys.value("order"))
        .collect();
    assert_eq!(orders, [Some("1"), Some("2")]);
    let (finish_gone, _) = applied(
        &store,
        &RecordEdit::RemoveStep {
            routine: "routine.r1".to_owned(),
            step: "routine_step.r1.s3".to_owned(),
        },
    );
    let records = editor_records(&finish_gone);
    assert_eq!(records.routines[0].keys.value("finish_on"), None);
}

#[test]
fn deleting_a_usable_record_is_the_persons_choice() {
    let store = store_from_text(FILE);
    let (after, _) = applied(
        &store,
        &RecordEdit::DeleteRoutine {
            routine: "routine.r2".to_owned(),
        },
    );
    assert!(after.start().routines().iter().all(|held| held.id != "r2"));
    let (after, _) = applied(
        &store,
        &RecordEdit::DeleteCommand {
            command: "command.plain".to_owned(),
        },
    );
    assert!(
        after
            .start()
            .commands()
            .iter()
            .all(|held| held.id != "plain")
    );
}
