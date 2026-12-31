//! What a ring item resolves to: gone against not known yet for each kind,
//! the names it takes, and which files are looked at.

// -- Crate Imports --
use super::resolve::{ItemState, Known, paths_to_probe, unnamed_app};
use crate::app::windows::app_lookup::AppLookup;
use crate::app::windows::pin_identity::{shown_identity, stored_shown};
use crate::config::{LauncherEntry, ModuleSet, RingTarget, SettingsStore, TileTarget, store_from_text};
use crate::locale::Catalog;
use crate::platform::{InstalledApp, PathPresence};
use crate::ui::{OffReason, SessionRows};

const TOOL: &str = r"C:\Tools\tool.exe";

const RECORDS: &str = "[page.p]\n[command.c]\nname = Build\nkind = open\ntarget = url:https://example.com\n\
    [routine.r]\nname = Morning\n[routine_step.r.s]\norder = 1\nkind = action\naction = lock\n[hive.h]\nname = Writing\n";

fn app(name: &str, program: &str) -> InstalledApp {
    InstalledApp {
        display_name: name.to_owned(),
        parsing_name: format!("Contoso.{name}"),
        app_user_model_id: None,
        link_target: Some(program.to_owned()),
    }
}

pub(super) fn known<'a>(store: &'a SettingsStore, lookup: &'a AppLookup, probed: &'a [(String, PathPresence)]) -> Known<'a> {
    Known { store, launchers: &[], lookup, apps_known: true, probed, sessions: SessionRows::default(), not_added: ModuleSet::NONE }
}

/// `text` as the settings read it.
fn tile(text: &str) -> RingTarget {
    let store = store_from_text(&format!("[ring_item.a]\nslot = 1\ntarget = {text}\n"));
    let target = store.ring().picks().next().and_then(|(_, pick)| pick.target.clone());
    target.expect("a target")
}

fn why(state: ItemState) -> Option<&'static str> {
    match state {
        ItemState::Off(why) => Some(Catalog::english().text(why)),
        ItemState::Ready | ItemState::NotKnown | ItemState::NotAdded(_) => None,
    }
}

#[test]
fn an_app_is_gone_only_once_a_complete_list_and_its_program_say_so() {
    let store = store_from_text(RECORDS);
    let lookup = AppLookup::new(&[app("Notes", r"C:\Notes\notes.exe")]);
    let gone = tile("app:Contoso.Gone");
    let at = |apps_known: bool, probed: &[(String, PathPresence)], program: Option<&str>| {
        Known { apps_known, ..known(&store, &lookup, probed) }.state_of(Some(&gone), program)
    };
    assert_eq!(at(false, &[], None), ItemState::NotKnown, "no list yet");
    assert_eq!(why(at(true, &[], None)), Some("Not installed"));
    assert_eq!(at(true, &[], Some(TOOL)), ItemState::NotKnown, "its program was not looked at");
    for (presence, expected) in [
        (PathPresence::Present, None),
        (PathPresence::Unknown, None),
        (PathPresence::Missing, Some("Not installed")),
        (PathPresence::DriveUnavailable, Some("Not installed")),
    ] {
        assert_eq!(why(at(true, &[(TOOL.to_owned(), presence)], Some(TOOL))), expected, "{presence:?}");
    }
    assert_eq!(at(true, &[], Some(r"C:\Notes\notes.exe")), ItemState::Ready, "another listed app runs its program");
    let listed = known(&store, &lookup, &[]).state_of(Some(&tile("app:Contoso.Notes")), None);
    assert_eq!(listed, ItemState::Ready);
}

#[test]
fn a_file_is_gone_only_once_a_probe_says_so() {
    let (store, lookup) = (store_from_text(RECORDS), AppLookup::new(&[]));
    let target = tile(&format!("path:{TOOL}"));
    let at = |probed: &[(String, PathPresence)]| known(&store, &lookup, probed).state_of(Some(&target), None);
    assert_eq!(at(&[]), ItemState::NotKnown);
    for (presence, expected) in [
        (PathPresence::Present, None),
        (PathPresence::Folder, None),
        (PathPresence::Unknown, None),
        (PathPresence::Missing, Some("Not found")),
        (PathPresence::DriveUnavailable, Some("Drive not available")),
    ] {
        assert_eq!(why(at(&[(TOOL.to_owned(), presence)])), expected, "{presence:?}");
    }
}

#[test]
fn a_record_is_ready_while_the_settings_hold_it() {
    let (store, lookup) = (store_from_text(RECORDS), AppLookup::new(&[]));
    let known = known(&store, &lookup, &[]);
    let state = |target: &RingTarget| why(known.state_of(Some(target), None));
    for (there, gone) in [("command.c", "command.x"), ("routine.r", "routine.x")] {
        assert_eq!(state(&tile(there)), None, "{there}");
        assert_eq!(state(&tile(gone)), Some("Not found"), "{gone}");
    }
    assert_eq!(state(&RingTarget::Hive("h".to_owned())), None);
    assert_eq!(state(&RingTarget::Hive("x".to_owned())), Some("Not found"));
    assert_eq!(state(&tile("url:https://example.com")), None);
    assert_eq!(why(known.state_of(None, None)), Some("Unavailable"), "a kind this build does not know");
}

#[test]
fn a_launcher_an_action_and_what_a_policy_turns_off_say_why() {
    let (store, lookup) = (store_from_text(RECORDS), AppLookup::new(&[]));
    let entry = |section: &str, label: &str| LauncherEntry {
        section_name: section.to_owned(),
        label: label.to_owned(),
        target: "wt.exe".to_owned(),
    };
    let launchers = [entry("launcher.Terminal", "Shell"), entry("launcher", "")];
    let sessions = SessionRows { lock: Some(OffReason::TurnedOff), ..SessionRows::default() };
    let known = Known { launchers: &launchers, sessions, ..known(&store, &lookup, &[]) };
    let launcher = |section: &str| RingTarget::Tile(TileTarget::Launcher(section.to_owned()));
    let action = |token: &str| RingTarget::Tile(TileTarget::Builtin(token.to_owned()));
    for (target, name, reason) in [
        (launcher("launcher.terminal"), "Shell", None),
        (launcher("launcher"), "Files", None),
        (launcher("launcher.gone"), "Launcher in config.ini", Some("Not found")),
        (action("lock"), "Lock", Some("Turned off")),
        (action("control_panel"), "Control Panel", None),
        (action("teleport"), "Unknown item", Some("Unavailable")),
    ] {
        assert_eq!(why(known.state_of(Some(&target), None)), reason, "{target:?}");
        assert_eq!(known.name_of(Some(&target), Catalog::english()), name, "{target:?}");
    }
}

#[test]
fn a_gone_thing_is_named_by_its_kind_and_never_by_its_id() {
    let (store, lookup) = (store_from_text(RECORDS), AppLookup::new(&[]));
    let known = known(&store, &lookup, &[]);
    let hive = |id: &str| RingTarget::Hive(id.to_owned());
    for (target, name) in [
        (Some(tile("command.c")), "Build"),
        (Some(tile("command.x")), "Quick command"),
        (Some(tile("routine.r")), "Morning"),
        (Some(tile("routine.x")), "Routine"),
        (Some(hive("h")), "Writing"),
        (Some(hive("x")), "Hive"),
        (Some(tile(r"path:C:\Work\Plans\")), "Plans"),
        (Some(tile("path:C:")), "C:"),
        (Some(tile("url:https://example.com/a?b")), "example.com"),
        (None, "Unknown item"),
    ] {
        assert_eq!(known.name_of(target.as_ref(), Catalog::english()), name, "{target:?}");
    }
}

#[test]
fn only_files_and_the_programs_of_apps_are_looked_at_each_once() {
    let (path, app, link) = (tile(&format!("path:{TOOL}")), tile("app:Contoso.Notes"), tile("url:https://example.com"));
    let targets = [
        (Some(&path), None),
        (Some(&app), Some(TOOL)),
        (Some(&app), Some(r"C:\Notes\notes.exe")),
        (Some(&app), None),
        (Some(&link), Some("ignored")),
        (None, None),
    ];
    assert_eq!(paths_to_probe(targets.into_iter()), [TOOL, r"C:\Notes\notes.exe"]);
}

#[test]
fn an_app_with_no_label_is_never_named_by_its_identifier() {
    let calculator = TileTarget::App("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App".to_owned());
    let name = |apps: &[InstalledApp], apps_known: bool, program: Option<&str>, there: bool| {
        let lookup = AppLookup::new(apps);
        let shown = shown_identity(&calculator, program, &lookup, apps_known, &|_| there);
        stored_shown((None, &calculator), &shown, None, false, || unnamed_app(&shown, Catalog::english())).0
    };
    assert_eq!(name(&[], false, None, false), "App", "before the list");
    assert_eq!(name(&[], false, Some(TOOL), true), "App", "before the list, its program known");
    assert_eq!(name(&[], true, None, false), "App", "gone");
    assert_eq!(name(&[], true, Some(TOOL), false), "App", "gone with its program");
    assert_eq!(name(&[], true, Some(TOOL), true), "tool", "its program stands in");
    assert_eq!(name(&[app("Tool", TOOL)], true, Some(TOOL), true), "Tool", "another listed app runs it");
    let (store, lookup) = (store_from_text(RECORDS), AppLookup::new(&[]));
    let target = RingTarget::Tile(calculator.clone());
    assert_eq!(known(&store, &lookup, &[]).name_of(Some(&target), Catalog::english()), "App");
}
