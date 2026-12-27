//! Picks without a window: the path each kind of item takes, what is gone or
//! changed since the ring opened, and the ring off the screen before anything
//! runs.

// -- Crate Imports --
use super::resolve::Known;
use super::run::{Picked, RingRun, RunDesk, picked, run_in_order};
use super::screen_use::ScreenTools;
use crate::app::state::run_ask_rules::untrusted_of;
use crate::app::windows::app_lookup::AppLookup;
use crate::config::{LauncherEntry, ModuleSet, SettingsStore, TileTarget, store_from_text};
use crate::locale::Catalog;
use crate::platform::{InstalledApp, PathPresence};
use crate::ring::Choice;
use crate::ui::copy::Phrase;
use crate::ui::{QuickAction, SessionRows, StartRun};

const RECORDS: &str = "[page.p]\n[command.c]\nname = Build\nkind = open\ntarget = url:https://example.com\n\
    [command.find]\nname = Find\nkind = search\nquery = notes\n\
    [command.shot]\nname = Shot\nkind = action\naction = snip_region\n\
    [routine.r]\nname = Morning\n[routine_step.r.a]\norder = 1\nkind = action\naction = lock\n\
    [routine.s]\nname = Shots\n[routine_step.s.a]\norder = 1\nkind = action\naction = lock\n\
    [routine_step.s.b]\norder = 2\nkind = command\ntarget = command.shot\n[hive.h]\nname = Writing\n";

const NOTES: &str = r"C:\Notes\notes.exe";

pub(super) fn ring_of(target: &str) -> String {
    format!("{RECORDS}[ring_item.a]\nslot = 1\ntarget = {target}\n")
}

fn notes() -> AppLookup {
    AppLookup::new(&[InstalledApp {
        display_name: "Notes".to_owned(),
        parsing_name: "Contoso.Notes".to_owned(),
        app_user_model_id: None,
        link_target: Some(NOTES.to_owned()),
    }])
}

pub(super) fn pick(shown: &SettingsStore, now: &SettingsStore, slot: usize, probed: &[(String, PathPresence)]) -> Picked {
    pick_in(shown, now, Choice { slot, inner: None }, probed)
}

fn pick_in(shown: &SettingsStore, now: &SettingsStore, choice: Choice, probed: &[(String, PathPresence)]) -> Picked {
    let lookup = notes();
    let known =
        Known { store: now, launchers: &[], lookup: &lookup, apps_known: true, probed, sessions: SessionRows::default(), not_added: ModuleSet::NONE };
    picked(&known, shown.ring(), choice, &|_| "Item".to_owned())
}

/// What the one item opening `target` runs.
fn run(target: &str) -> Picked {
    let store = store_from_text(&ring_of(target));
    pick(&store, &store, 0, &[])
}

fn open(target: TileTarget) -> Picked {
    let run = StartRun::Open { target, label: "Item".to_owned(), record: Some("ring_item.a".to_owned()) };
    Picked::Run(RingRun::Start(run))
}

fn refusal(picked: Picked) -> Option<String> {
    match picked {
        Picked::Refused { why, .. } => Some(why.render(Catalog::english())),
        Picked::Close | Picked::ChooseItems | Picked::Run(_) => None,
    }
}

#[test]
fn each_kind_of_item_takes_the_path_that_runs_it_elsewhere() {
    let tool = r"C:\Tools\tool.exe";
    for (target, expected) in [
        ("builtin:lock", Picked::Run(RingRun::Start(StartRun::Quick(QuickAction::Lock)))),
        ("command.c", Picked::Run(RingRun::Record(TileTarget::Command("c".to_owned())))),
        ("command.find", Picked::Run(RingRun::Search(TileTarget::Command("find".to_owned())))),
        ("routine.r", Picked::Run(RingRun::Record(TileTarget::Routine("r".to_owned())))),
        ("hive.h", Picked::Run(RingRun::Hive("h".to_owned()))),
        ("app:Contoso.Notes", open(TileTarget::App("Contoso.Notes".to_owned()))),
        ("url:https://example.com", open(TileTarget::Url("https://example.com".to_owned()))),
        (r"path:C:\Tools\tool.exe", open(TileTarget::Path(tool.to_owned()))),
        (
            "app:Contoso.Gone\ntarget_path = C:\\Tools\\tool.exe",
            open(TileTarget::Path(tool.to_owned())),
        ),
    ] {
        assert_eq!(run(target), expected, "{target}");
    }
}

#[test]
fn an_item_whose_target_or_record_went_since_the_ring_opened_runs_nothing() {
    let shown = store_from_text(&ring_of("command.c"));
    let changed = "It changed while the ring was open; nothing ran.";
    let without_command = store_from_text(&ring_of("command.c").replace("[command.c]", "[command.other]"));
    assert_eq!(refusal(pick(&shown, &without_command, 0, &[])).as_deref(), Some("Not found"));
    assert_eq!(refusal(pick(&shown, &store_from_text(RECORDS), 0, &[])).as_deref(), Some(changed), "removed");
    let other = store_from_text(&ring_of("command.shot"));
    assert_eq!(refusal(pick(&shown, &other, 0, &[])).as_deref(), Some(changed), "edited to open something else");
    let moved = store_from_text(&ring_of("command.c").replace("slot = 1", "slot = 4\nlabel = Mine"));
    assert!(matches!(pick(&shown, &moved, 0, &[]), Picked::Run(_)), "moved or renamed, it is the same item");
}

#[test]
fn a_file_a_probe_found_missing_runs_nothing_and_one_not_looked_at_runs() {
    let store = store_from_text(&ring_of(r"path:C:\Tools\tool.exe"));
    let missing = [(r"C:\Tools\tool.exe".to_owned(), PathPresence::Missing)];
    assert_eq!(refusal(pick(&store, &store, 0, &missing)).as_deref(), Some("Not found"));
    assert!(matches!(pick(&store, &store, 0, &[]), Picked::Run(_)));
}

#[test]
fn an_empty_ring_opens_its_settings_and_an_empty_slot_of_either_ring_only_closes() {
    let empty = store_from_text(RECORDS);
    assert_eq!(pick(&empty, &empty, 0, &[]), Picked::ChooseItems);
    let second = "[ring_item.a]\nslot = 1\nname = More\n[ring_inner.a.b]\nslot = 1\ntarget = builtin:lock\n";
    let store = store_from_text(&format!("{RECORDS}{second}"));
    assert_eq!(pick(&store, &store, 0, &[]), Picked::Close);
    assert_eq!(pick(&store, &store, 5, &[]), Picked::Close);
    assert_eq!(pick_in(&store, &store, Choice { slot: 0, inner: Some(4) }, &[]), Picked::Close);
}

/// A second ring in slot 2, its item opening `target` in slot 3.
fn second_of(target: &str) -> SettingsStore {
    store_from_text(&format!(
        "{RECORDS}[ring_item.m]\nslot = 2\nname = More\n[ring_inner.m.a]\nslot = 3\ntarget = {target}\n"
    ))
}

const INNER: Choice = Choice { slot: 1, inner: Some(2) };

#[test]
fn an_item_of_a_second_ring_runs_as_one_of_the_first_and_is_refused_as_one() {
    let inner = |target: &str| pick_in(&second_of(target), &second_of(target), INNER, &[]);
    for target in ["builtin:lock", "command.c", "command.find", "routine.r", "hive.h"] {
        assert_eq!(inner(target), run(target), "{target}");
    }
    let tool = r"C:\Tools\tool.exe";
    let target = TileTarget::Path(tool.to_owned());
    let expected = StartRun::Open { target, label: "Item".to_owned(), record: Some("ring_inner.m.a".to_owned()) };
    assert_eq!(inner(&format!("path:{tool}")), Picked::Run(RingRun::Start(expected)));

    let shown = second_of(&format!("path:{tool}"));
    let missing = [(tool.to_owned(), PathPresence::Missing)];
    assert_eq!(refusal(pick_in(&shown, &shown, INNER, &missing)).as_deref(), Some("Not found"));
    let changed = Some("It changed while the ring was open; nothing ran.");
    assert_eq!(refusal(pick_in(&shown, &second_of("builtin:lock"), INNER, &[])).as_deref(), changed);
    // The same id in the first ring is another item.
    let elsewhere = store_from_text(&ring_of(&format!("path:{tool}")));
    assert_eq!(refusal(pick_in(&shown, &elsewhere, INNER, &[])).as_deref(), changed);
}

#[test]
fn an_untrusted_item_of_a_second_ring_asks_on_its_own_record() {
    for target in [r"path:C:\Tools\tool.exe", "url:https://example.com", "app:Contoso.Gone\ntarget_path = C:\\Tools\\tool.exe"] {
        let store = second_of(&format!("{target}\norigin = import"));
        let Picked::Run(RingRun::Start(run)) = pick_in(&store, &store, INNER, &[]) else {
            panic!("{target} runs through Start");
        };
        let untrusted = untrusted_of(&store, &run, &|_, _| false);
        assert_eq!(untrusted.len(), 1, "{target}");
        assert_eq!(untrusted[0].0, "ring_inner.m.a");
        assert!(!untrusted[0].1.is_empty(), "it can be trusted");
        // The same thing trusted in the first ring is not trusted here.
        let first = |record: &str, _: &str| record.starts_with("ring_item.");
        assert_eq!(untrusted_of(&store, &run, &first).len(), 1, "{target}");
    }
}

#[test]
fn an_item_of_a_second_ring_healed_while_the_ring_is_open_runs_as_the_app() {
    let shown = second_of(&format!("path:{NOTES}"));
    let healed = second_of(&format!("app:Contoso.Notes\ntarget_path = {NOTES}"));
    let target = TileTarget::App("Contoso.Notes".to_owned());
    let expected = StartRun::Open { target, label: "Item".to_owned(), record: Some("ring_inner.m.a".to_owned()) };
    assert_eq!(pick_in(&shown, &healed, INNER, &[]), Picked::Run(RingRun::Start(expected)));
}

#[test]
fn what_a_picked_path_or_link_runs_is_checked_on_the_item_s_own_record() {
    for target in [r"path:C:\Tools\tool.exe", "url:https://example.com", "app:Contoso.Gone\ntarget_path = C:\\Tools\\tool.exe"] {
        let store = store_from_text(&format!("{}origin = import\n", ring_of(target)));
        let Picked::Run(RingRun::Start(run)) = pick(&store, &store, 0, &[]) else {
            panic!("{target} runs through Start");
        };
        let untrusted = untrusted_of(&store, &run, &|_, _| false);
        assert_eq!(untrusted.len(), 1, "{target}");
        assert_eq!(untrusted[0].0, "ring_item.a");
        assert!(!untrusted[0].1.is_empty(), "it can be trusted");
    }
}

#[test]
fn every_screen_tool_is_known_as_one_through_a_command_and_a_routine_too() {
    let lookup = AppLookup::new(&[]);
    let own_folder = Some(std::path::Path::new(r"C:\Hexway"));
    let launchers = [LauncherEntry {
        section_name: "launcher.snip".to_owned(),
        label: String::new(),
        target: "ms-screenclip:".to_owned(),
    }];
    let store = store_from_text(RECORDS);
    let tools = ScreenTools { records: store.start(), launchers: &launchers, lookup: &lookup, own_folder, not_added: ModuleSet::NONE };
    let does = |run: Picked| matches!(&run, Picked::Run(run) if tools.starts_one(run));
    for token in [
        "snip", "snip_region", "snip_window", "snip_screen", "snip_all_screens", "snip_text", "snip_video", "measure",
        "pick_colour",
    ] {
        assert!(does(run(&format!("builtin:{token}"))), "{token}");
    }
    assert!(does(run("command.shot")) && does(run("routine.s")));
    for target in ["builtin:lock", "command.c", "command.find", "routine.r", "hive.h", "url:https://example.com"] {
        assert!(!does(run(target)), "{target}");
    }
    let terminal = StartRun::Command { target: TileTarget::Command("shot".to_owned()), label: "Shot".to_owned() };
    assert!(tools.starts_one(&RingRun::Start(terminal)), "the command chosen as the terminal");
    let opens = |target: TileTarget| does(open(target));
    let text = str::to_owned;
    for target in [
        TileTarget::App(text("Microsoft.ScreenSketch_8wekyb3d8bbwe!App")),
        TileTarget::Path(text(r"c:\hexway\hexsnap.exe")),
        TileTarget::Path(text(r"%SystemRoot%\System32\SnippingTool.exe")),
        TileTarget::Url(text("ms-screenclip:")),
        TileTarget::Launcher(text("launcher.snip")),
    ] {
        assert!(opens(target.clone()), "{target:?}");
    }
    assert!(!opens(TileTarget::Path(text(r"C:\Hexway\hexway.exe"))));
}

/// A ring on the screen, and what was done with it.
#[derive(Default)]
struct Desk(Vec<&'static str>);

impl RunDesk for Desk {
    fn fade(&mut self, runs: bool) {
        self.0.push(if runs { "fade, item alone" } else { "fade" });
    }

    fn hide(&mut self) {
        self.0.push("hide");
    }

    fn run(&mut self, _: RingRun) {
        self.0.push("run");
    }

    fn choose_items(&mut self) {
        self.0.push("settings");
    }

    fn say(&mut self, _: String, _: Phrase) {
        self.0.push("say");
    }
}

#[test]
fn the_ring_goes_before_anything_runs_and_is_off_the_screen_before_a_screen_tool() {
    let steps = |picked: Picked, screen: bool| {
        let mut desk = Desk::default();
        run_in_order(&mut desk, picked, screen);
        desk.0
    };
    assert_eq!(steps(run("builtin:snip"), true), ["hide", "run"]);
    assert_eq!(steps(run("builtin:lock"), false), ["fade, item alone", "run"]);
    assert_eq!(steps(run("command.gone"), false), ["fade", "say"]);
    assert_eq!(steps(Picked::Close, false), ["fade"]);
    assert_eq!(steps(Picked::ChooseItems, false), ["fade", "settings"]);
}

#[test]
fn an_item_healed_while_the_ring_is_open_runs_as_the_app_and_another_program_does_not() {
    let shown = store_from_text(&ring_of(&format!("path:{NOTES}")));
    let healed = store_from_text(&ring_of(&format!("app:Contoso.Notes\ntarget_path = {NOTES}")));
    assert_eq!(pick(&shown, &healed, 0, &[]), open(TileTarget::App("Contoso.Notes".to_owned())));
    let changed = Some("It changed while the ring was open; nothing ran.");
    for target in ["app:Contoso.Notes\ntarget_path = C:\\Other\\notes.exe", "app:Contoso.Other", r"path:C:\Other\notes.exe"] {
        let now = store_from_text(&ring_of(target));
        assert_eq!(refusal(pick(&shown, &now, 0, &[])).as_deref(), changed, "{target}");
    }
}
