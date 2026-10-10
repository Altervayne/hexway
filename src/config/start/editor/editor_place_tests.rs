//! The editors' changes that reach past one record: a step placed on a
//! screen names that screen's record, made when the file holds none and kept
//! by an Undo of the placement, and an imported command made a routine
//! hands its import mark to the routine.

use super::{RecordEdit, editor_records, record_operations};
use crate::config::start::IdSource;
use crate::config::{SettingsStore, store_from_text};

struct Counting(u64);

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0
    }
}

fn applied(store: &SettingsStore, edit: &RecordEdit) -> (SettingsStore, Option<String>) {
    let step = record_operations(store, edit, &mut Counting(0x500), &[]).expect("a change");
    let after = store
        .with_operations(&step.operations)
        .expect("it applies")
        .0;
    (after, step.created)
}

#[test]
fn a_step_placed_on_another_screen_names_its_record_and_makes_one_when_needed() {
    use crate::config::{ConnectedScreen, SeenScreen};
    let file = "[routine.r]\n[routine_step.r.s]\norder = 1\nkind = open\ntarget = path:C:\\x\nscreen = right\n";
    let store = store_from_text(file);
    let seen = |record: Option<&str>| SeenScreen {
        record: record.map(str::to_owned),
        clues: ConnectedScreen::default(),
        name: Some("Far".to_owned()),
    };
    let place = |screen: Option<SeenScreen>| RecordEdit::PlaceStep {
        step: "routine_step.r.s".to_owned(),
        zone: Some("left_half".to_owned()),
        screen,
    };
    let (known, _) = applied(&store, &place(Some(seen(Some("bb")))));
    let records = editor_records(&known);
    assert_eq!(
        records.routines[0].steps[0].keys.value("screen"),
        Some("screen.bb")
    );
    let (fresh, _) = applied(&store, &place(Some(seen(None))));
    let names = fresh.start().span_names().join(" ");
    let records = editor_records(&fresh);
    let named = records.routines[0].steps[0]
        .keys
        .value("screen")
        .expect("a screen");
    assert!(names.contains(named), "{names}");
    let (main, _) = applied(&store, &place(None));
    let records = editor_records(&main);
    assert_eq!(records.routines[0].steps[0].keys.value("screen"), None);
    assert_eq!(
        records.routines[0].steps[0].keys.value("zone"),
        Some("left_half")
    );
}

#[test]
fn an_imported_command_made_a_routine_marks_the_routine_and_reads_clean() {
    let file = "[command.c1]\nkind = run\nname = Tool\nprogram = t.exe\nask_first = true\norigin = import\n";
    let store = store_from_text(file);
    let edit = RecordEdit::CommandToRoutine {
        command: "command.c1".to_owned(),
    };
    let (after, created) = applied(&store, &edit);
    let routine = created.expect("a routine");
    assert!(crate::config::came_from_import(&after, &routine));
    let step = editor_records(&after).routines[0].steps[0].keys.clone();
    assert_eq!(step.value("origin"), None);
    let mut diagnostics = Vec::new();
    let text = after.line_texts().join("\n");
    SettingsStore::from_bytes(Some(text.as_bytes()), &mut diagnostics).expect("it reads");
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
}

#[test]
fn a_screen_record_a_placement_makes_outlives_the_placements_undo() {
    use crate::config::{ConnectedScreen, History, SeenScreen, Step, StepDirection, plan_step};
    let file = "[routine.r]\n[routine_step.r.s]\norder = 1\nkind = open\ntarget = path:C:\\x\n";
    let store = store_from_text(file);
    let edit = RecordEdit::PlaceStep {
        step: "routine_step.r.s".to_owned(),
        zone: Some("left_half".to_owned()),
        screen: Some(SeenScreen {
            record: None,
            clues: ConnectedScreen::default(),
            name: Some("Far".to_owned()),
        }),
    };
    let step = record_operations(&store, &edit, &mut Counting(0x900), &[]).expect("a change");
    let (after, changes) = store.with_operations(&step.operations).expect("it applies");
    let mut history: History<String> = History::new();
    history.record(Step {
        label: String::new(),
        changes,
    });
    let undo = history.take_undo().expect("a step");
    let plan = plan_step(&undo, &after, StepDirection::Undo);
    let (back, _) = after.with_operations(&plan.operations).expect("it applies");
    let names = back.start().span_names().join(" ");
    assert!(
        names.contains("screen."),
        "the screen record stays: {names}"
    );
    assert_eq!(
        editor_records(&back).routines[0].steps[0]
            .keys
            .value("zone"),
        None
    );
}
