//! An item whose action needs a module that is not added: it keeps its name
//! and its slot, is off with the reason that names the module, and a pick
//! runs nothing; the offers and the suggested set leave it out, the ring uses
//! no screen for it, and all of it is back with the module.

// -- Crate Imports --
use super::resolve::{ItemState, Known};
use super::ring_settings::runs_here;
use super::run::{Picked, RingRun, picked};
use super::screen_use::ScreenTools;
use crate::app::windows::app_lookup::AppLookup;
use crate::config::{Module, ModuleSet, RingTarget, SettingsStore, TileTarget, store_from_text};
use crate::locale::Catalog;
use crate::ring::Choice;
use crate::ui::{QuickAction, SessionRows, StartRun};

/// "Pick colour" itself, a quick command that runs it, and Windows' "Snip".
const RING: &str = "[command.pick]\nname = Pick\nkind = action\naction = pick_colour\n\
    [ring_item.a]\nslot = 1\ntarget = builtin:pick_colour\n[ring_item.b]\nslot = 2\ntarget = command.pick\n\
    [ring_item.c]\nslot = 3\ntarget = builtin:snip\n";

const WITHOUT: ModuleSet = ModuleSet::NONE.with(Module::Hexpick);

fn known<'a>(store: &'a SettingsStore, lookup: &'a AppLookup, not_added: ModuleSet) -> Known<'a> {
    Known { store, launchers: &[], lookup, apps_known: true, probed: &[], sessions: SessionRows::default(), not_added }
}

fn pick(store: &SettingsStore, slot: usize, not_added: ModuleSet) -> Picked {
    let lookup = AppLookup::new(&[]);
    picked(&known(store, &lookup, not_added), store.ring(), Choice { slot, inner: None }, &|_| "Item".to_owned())
}

#[test]
fn an_item_without_its_module_names_it_and_a_pick_says_so_and_runs_nothing() {
    let (store, lookup) = (store_from_text(RING), AppLookup::new(&[]));
    let state = |target: &RingTarget, not_added| known(&store, &lookup, not_added).state_of(Some(target), None);
    let action = RingTarget::Tile(TileTarget::Builtin("pick_colour".to_owned()));
    let command = RingTarget::Tile(TileTarget::Command("pick".to_owned()));
    for (slot, target) in [(0, &action), (1, &command)] {
        assert_eq!(state(target, WITHOUT), ItemState::NotAdded(Module::Hexpick));
        assert_eq!(state(target, ModuleSet::NONE), ItemState::Ready, "back with the module");
        match pick(&store, slot, WITHOUT) {
            Picked::Refused { why, .. } => assert_eq!(why.render(Catalog::english()), "Hexpick is not added"),
            other => panic!("{other:?}"),
        }
        assert!(matches!(pick(&store, slot, ModuleSet::NONE), Picked::Run(_)));
    }
    assert_eq!(known(&store, &lookup, WITHOUT).name_of(Some(&action), Catalog::english()), "Pick colour", "its name stays");
}

#[test]
fn windows_own_snip_and_hexway_s_actions_need_no_module() {
    let store = store_from_text(RING);
    assert!(matches!(pick(&store, 2, ModuleSet::ALL), Picked::Run(RingRun::Start(StartRun::Quick(QuickAction::Snip)))));
}

#[test]
fn a_missing_module_s_actions_are_offered_nowhere_and_the_suggested_set_leaves_them_out() {
    let (store, lookup) = (store_from_text(""), AppLookup::new(&[]));
    let runs = |token: &str, not_added| runs_here(&known(&store, &lookup, not_added), token);
    for (token, module) in [("pick_colour", Module::Hexpick), ("measure", Module::Hexspan), ("snip_text", Module::Hexsnap)] {
        assert!(!runs(token, ModuleSet::NONE.with(module)) && runs(token, ModuleSet::ALL.without(module)), "{token}");
    }
    assert!(runs("snip", ModuleSet::ALL) && runs("lock", ModuleSet::ALL));
}

#[test]
fn a_missing_module_s_action_uses_no_screen() {
    let (store, lookup) = (store_from_text(RING), AppLookup::new(&[]));
    let uses = |run: RingRun, not_added| {
        ScreenTools { records: store.start(), launchers: &[], lookup: &lookup, own_folder: None, not_added }.starts_one(&run)
    };
    for run in [RingRun::Start(StartRun::Quick(QuickAction::PickColour)), RingRun::Record(TileTarget::Command("pick".to_owned()))] {
        assert!(!uses(run.clone(), WITHOUT) && uses(run, ModuleSet::NONE));
    }
}
