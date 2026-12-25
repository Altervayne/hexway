//! A setup file's records healed within the import that brings them: one undo
//! takes both back, and the file imported again finds what it brought.

// -- Crate Imports --
use super::app_lookup::AppLookup;
use super::pin_heal::heal_within;
use super::pin_target::program_pin;
use crate::config::{
    History, ImportContext, ImportMode, ImportPlan, LeftOut, SettingsStore, Step, StepDirection, SystemIdSource, import_bundle,
    plan_step, store_from_text,
};
use crate::platform::InstalledApp;

const TOOL: &str = r"C:\Tools\tool.exe";
const TOOL_APP: &str = r"{A77F5D77}\Tool\Tool.lnk";
const THEIRS: &str = "[export]\nschema = 1\nparts = look, bar, start, commands, keyboard\n\
    [page.p]\norder = 1\n[tile.t]\nparent = page.p\ncol = 0\nrow = 0\norder = 1\ntarget = path:C:\\Tools\\tool.exe\n\
    [pin.a]\norder = 1\ntarget = path:C:\\Tools\\tool.exe\n\
    [ring_item.a]\nslot = 1\ntarget = path:C:\\Tools\\tool.exe\nlabel = Mine\n\
    [ring_item.b]\nslot = 2\nname = More\n[ring_inner.b.x]\nslot = 1\ntarget = path:C:\\Tools\\tool.exe\n\
    [ring_item.c]\nslot = 3\ntarget = path:C:\\Other\\other.exe\n";

fn listed() -> AppLookup {
    AppLookup::new(&[InstalledApp {
        display_name: "Tool".to_owned(),
        parsing_name: TOOL_APP.to_owned(),
        app_user_model_id: None,
        link_target: Some(TOOL.to_owned()),
    }])
}

fn imported(store: &SettingsStore, lookup: Option<&AppLookup>) -> ImportPlan {
    let healed = |program: &str| program_pin(program, lookup?).and_then(|app| Some((app.target, app.target_path?)));
    let context = ImportContext {
        source: &mut SystemIdSource::new(),
        held_ids: &[],
        chords: &[],
        mode: ImportMode::AddPages,
        healed: lookup.is_some().then_some(&healed),
    };
    import_bundle(store, THEIRS.as_bytes(), context).expect("a plan")
}

fn heal(store: &SettingsStore, plan: &mut ImportPlan, known: (&AppLookup, bool)) {
    heal_within((store, &mut plan.operations), &[], known, (&mut SystemIdSource::new(), &[]));
}

/// How many records of `store` open the installed app, and how many the
/// program.
fn opening(store: &SettingsStore) -> (usize, usize) {
    let lines = store.line_texts();
    let count = |line: String| lines.iter().filter(|held| **held == line).count();
    (count(format!("target = app:{TOOL_APP}")), count(format!("target = path:{TOOL}")))
}

#[test]
fn one_undo_takes_back_an_import_and_its_healing_and_the_file_imported_again_adds_nothing() {
    let (mine, lookup) = (store_from_text("[page.q]\norder = 1\n"), listed());
    let mut plan = imported(&mine, Some(&lookup));
    assert_eq!((plan.pins, plan.ring_items, plan.tiles), (1, 4, 1));
    heal(&mine, &mut plan, (&lookup, true));
    let (after, changes) = mine.with_operations(&plan.operations).expect("applies");
    assert_eq!(opening(&after), (4, 0), "{:?}", after.line_texts());

    for known in [Some(&lookup), None] {
        let again = imported(&after, known);
        assert_eq!((again.pins, again.ring_items, again.tiles), (0, 0, 0), "{:?}", again.operations);
    }
    let again = imported(&after, Some(&lookup));
    assert!(again.left_out.contains(&LeftOut::AlreadyThere(6)), "{:?}", again.left_out);

    let mut history = History::new();
    history.record(Step { label: String::new(), changes });
    let undo = plan_step(&history.take_undo().expect("one step"), &after, StepDirection::Undo);
    assert_eq!(undo.skipped, 0);
    let back = after.with_operations(&undo.operations).expect("applies").0;
    assert_eq!((back.ring(), back.pins(), back.start()), (mine.ring(), mine.pins(), mine.start()));
}

#[test]
fn nothing_heals_before_the_apps_are_known_and_what_waits_unhealed_is_still_found() {
    let (mine, lookup) = (store_from_text("[page.q]\norder = 1\n"), listed());
    let mut plan = imported(&mine, None);
    heal(&mine, &mut plan, (&lookup, false));
    let after = mine.with_operations(&plan.operations).expect("applies").0;
    assert_eq!(opening(&after), (0, 4));
    for known in [Some(&lookup), None] {
        let again = imported(&after, known);
        assert_eq!((again.pins, again.ring_items, again.tiles), (0, 0, 0));
    }
}

#[test]
fn two_apps_of_one_launcher_program_are_never_taken_for_each_other() {
    let mine = store_from_text("[page.q]\norder = 1\n[pin.m]\norder = 1\ntarget = app:Other.App\ntarget_path = C:\\Tools\\tool.exe\n");
    let theirs = "[export]\nschema = 1\nparts = bar, start\n[pin.a]\norder = 1\ntarget = app:Tool.App\ntarget_path = C:\\Tools\\tool.exe\n";
    assert_eq!(unknown(&mine, theirs).pins, 1);
}

/// What importing `theirs` plans while the installed apps are not known.
fn unknown(mine: &SettingsStore, theirs: &str) -> ImportPlan {
    let context = ImportContext { source: &mut SystemIdSource::new(), held_ids: &[], chords: &[], mode: ImportMode::AddPages, healed: None };
    import_bundle(mine, theirs.as_bytes(), context).expect("a plan")
}

#[test]
fn a_browser_and_its_web_app_both_arrive_beside_a_record_of_the_browser_s_program() {
    let program = r"target_path = C:\Web\web.exe";
    let records = |target: &str, id: &str, slot: u8| {
        format!(
            "[pin.{id}]\norder = {slot}\n{target}\n[tile.{id}]\nparent = page.q\ncol = 0\nrow = {slot}\norder = {slot}\n{target}\n\
             [ring_item.{id}]\nslot = {slot}\n{target}\n"
        )
    };
    let (browser, web_app) = (format!("target = app:Browser\n{program}"), format!("target = app:Browser.Mail\n{program}"));
    let file = |records: &[String]| {
        format!("[export]\nschema = 1\nparts = bar, start, commands\n[page.q]\norder = 1\n{}", records.concat())
    };
    let counts = |mine: &str, theirs: &[String]| {
        let plan = unknown(&store_from_text(&format!("[page.q]\norder = 1\n{mine}")), &file(theirs));
        (plan.pins, plan.tiles, plan.ring_items)
    };
    let mine = records(r"target = path:C:\Web\web.exe", "m", 1);
    let (one, other) = ([records(&browser, "a", 1)], [records(&web_app, "b", 2)]);
    assert_eq!(counts(&mine, &[one[0].clone(), other[0].clone()]), (2, 2, 2), "the program is neither for sure");
    assert_eq!(counts(&mine, &one), (0, 0, 0), "the only app of the program");
    let both = format!("{mine}{}", records(&browser, "n", 2));
    assert_eq!(counts(&both, &other), (1, 1, 1), "an app is compared to the app");
    assert_eq!(counts(&both, &one), (0, 0, 0));
}
