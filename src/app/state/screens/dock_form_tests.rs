//! The Screens page and Move bar on a screen in dock form: what an edit
//! writes there keeps the edge the screen has under its other forms, "This
//! edge on all screens" passes it by, and no bar moves from it or onto it.

// -- Crate Imports --
use super::directory::{KnownScreen, MainScreen, rematched};
use super::move_bar::{can_land, keeps_its_bars, moves};
use super::settings_screens::{edge_takers, screens_edit_operations};
use super::start_reach_tests::{Counting, applied, screens};
use crate::app::state::bar_spec::BarSpec;
use crate::app::state::live_settings::screen_facts;
use crate::config::{
    BarEdit, BarForm, BarModule, ConfigFile, DockEdge, EffectiveBar, EffectiveSettings, IdContext, Module, ModuleSet, SettingsStore, ThemeRules, resolve,
    store_from_text,
};

/// The main screen docked on the right by its own record; the second has no
/// record, so it is in dock form with the main bar's edge.
const DOCK_BESIDE_DOCKED: &str = "[look]\nform = dock\n[screen.aa]\ndevice_path = path0\n\
     [bar.b1]\nscreen = screen.aa\nedge = right\nform = docked\n";

fn settings_of(store: &SettingsStore) -> (Vec<KnownScreen>, EffectiveSettings) {
    let known = rematched(&screens(), store.screens());
    let facts = screen_facts(&known, MainScreen::of(&known).as_ref(), store.bars());
    let settings = resolve(store.look(), &ConfigFile::default(), &facts, ThemeRules::UNCHECKED).settings;
    (known, settings)
}

/// `store` after `edit` on the screens at `indices`.
fn edited(store: &SettingsStore, indices: &[usize], edit: BarEdit) -> SettingsStore {
    let (known, settings) = settings_of(store);
    let ids = IdContext { source: &mut Counting::new(), held_ids: &[] };
    let operations = screens_edit_operations(store, (&known, &settings.screen_bars), indices, edit, ids);
    applied(store, &operations)
}

/// The edge each bar record of `store` holds.
fn saved_edges(store: &SettingsStore) -> Vec<Option<DockEdge>> {
    store.bars().iter().map(|bar| bar.keys.edge).collect()
}

#[test]
fn a_first_edit_on_a_dock_form_screen_writes_the_edge_it_inherits() {
    let store = store_from_text(DOCK_BESIDE_DOCKED);
    for edit in [BarEdit::Form(Some(BarForm::Docked)), BarEdit::Enabled(false), BarEdit::HideDelay(300)] {
        let after = edited(&store, &[1], edit);
        let text = after.line_texts().join("\n");
        assert_eq!(saved_edges(&after), [Some(DockEdge::Right); 2], "{edit:?}\n{text}");
        assert!(!text.contains("bottom"), "{edit:?}\n{text}");
    }
    let docked = edited(&store, &[1], BarEdit::Form(Some(BarForm::Docked)));
    let bar = settings_of(&docked).1.screen_bars[1];
    assert_eq!((bar.form, bar.edge), (BarForm::Docked, DockEdge::Right), "docked again where it was");
}

#[test]
fn this_edge_on_all_screens_leaves_the_edge_saved_for_a_dock_form_screen() {
    let store = store_from_text(DOCK_BESIDE_DOCKED);
    let store = edited(&store, &[1], BarEdit::HideDelay(300));
    let (known, settings) = settings_of(&store);
    let takers = edge_takers((&known, &settings.screen_bars), |_| false);
    assert_eq!(takers, [0], "onto a dock: passed by");
    let after = edited(&store, &takers, BarEdit::Edge(DockEdge::Top));
    assert_eq!(saved_edges(&after), [Some(DockEdge::Top), Some(DockEdge::Right)]);
    let from_the_dock = edited(&store, &takers, BarEdit::Edge(settings.screen_bars[1].edge));
    assert_eq!(saved_edges(&from_the_dock), [Some(DockEdge::Right); 2], "never the dock's own bottom");
    assert!(edge_takers((&known, &settings.screen_bars), |_| true).is_empty(), "nor where config.ini sets it");
    let (known, docked) = settings_of(&store_from_text(""));
    assert_eq!(edge_takers((&known, &docked.screen_bars), |_| false), [0, 1]);
}

#[test]
fn the_history_element_shows_with_any_module_that_keeps_one_and_the_settings_keep_its_place() {
    let (_, settings) = settings_of(&store_from_text(""));
    let bar = &settings.bars[0];
    assert!(bar.lineup.contains(BarModule::History), "on by default");
    let shown = |modules| BarSpec::from_effective(bar, &settings, (false, modules)).lineup;
    for module in [Module::Hexpick, Module::Hexsnap, Module::Hexspan] {
        assert_eq!(shown(ModuleSet::NONE.with(module)), bar.lineup, "{module:?}");
    }
    for without in [ModuleSet::NONE, ModuleSet::NONE.with(Module::Hexboard)] {
        assert_eq!(shown(without), bar.lineup.only(|module| module != BarModule::History));
    }
}

#[test]
fn no_bar_moves_from_or_onto_a_screen_with_a_dock() {
    let (_, settings) = settings_of(&store_from_text(DOCK_BESIDE_DOCKED));
    let bars = &settings.screen_bars;
    assert!(!keeps_its_bars(bars, 0) && keeps_its_bars(bars, 1));
    assert!(!keeps_its_bars(bars, 2), "a screen that is gone");
    assert!(can_land(bars, 0, 0));
    for (from, to) in [(0, 1), (1, 0), (1, 1)] {
        assert!(!can_land(bars, from, to), "{from} to {to}");
    }
    let offered = |bar: &EffectiveBar| (bar.screen_index, moves(&BarSpec::from_effective(bar, &settings, (false, ModuleSet::ALL))));
    let offers: Vec<(usize, bool)> = settings.bars.iter().map(offered).collect();
    assert_eq!(offers, [(0, true), (1, false), (1, false)], "neither the dock nor its top bar");
}
