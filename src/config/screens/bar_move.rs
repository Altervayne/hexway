//! Moving a bar to another screen as store operations: the bar takes the
//! other screen and the edge it was dropped on, keeping what it shows, and
//! the bar that screen had takes the screen the moved bar leaves, so each
//! screen keeps one bar. A bar the file has no record of (a screen's bar by
//! default) is written as it resolves now: the moved one with its content,
//! the one handed back with its edge, content, and whether it shows, so a
//! screen with no bar by default still has none. A screen the file has no
//! record of gets one first, as any first edit makes them.

// -- Crate Imports --
use super::bar_edits::{BarEdit, BarTarget, IdContext, bar_edit_operations};
use super::bar_keys::{BarProfile, KEY_EDGE, KEY_ENABLED, KEY_PROFILE};
use super::bar_record::KEY_SCREEN;
use crate::config::docking::DockEdge;
use crate::config::hives::record_screens;
use crate::config::settings::{SettingsStore, StoreOperation};
use crate::config::start::IdDrawer;
use crate::config::values::edge_name;

/// The two bars of a move as they resolve now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoveBars {
    /// What the moved bar shows.
    pub moving_profile: BarProfile,
    /// The bar the other screen has: its edge, what it shows, and whether
    /// it shows at all.
    pub displaced_edge: DockEdge,
    pub displaced_profile: BarProfile,
    pub displaced_enabled: bool,
}

/// The operations that move the bar of `from` to `to`'s screen, on `edge`,
/// the two bars resolving as `bars` says. Empty when they cannot be drawn
/// against the file.
pub fn move_bar_operations(
    store: &SettingsStore,
    from: &BarTarget,
    to: &BarTarget,
    edge: DockEdge,
    bars: MoveBars,
    ids: IdContext<'_>,
) -> Vec<StoreOperation> {
    let IdContext { source, held_ids } = ids;
    let mut operations = bar_edit_operations(
        store,
        from,
        BarEdit::Edge(edge),
        IdContext {
            source: &mut *source,
            held_ids,
        },
    );
    let Ok((recorded, _)) = store.with_operations(&operations) else {
        return Vec::new();
    };
    let left = match &from.screen.record {
        Some(record) => record.clone(),
        None => match recorded
            .screens()
            .iter()
            .find(|screen| !store.screens().iter().any(|old| old.id == screen.id))
        {
            Some(screen) => screen.id.clone(),
            None => return Vec::new(),
        },
    };
    let Some(moving) = recorded.bars().iter().find(|bar| bar.screen == left) else {
        return Vec::new();
    };
    let mut drawer = IdDrawer::new(source, recorded.start().span_names(), held_ids);
    let taken = record_screens(
        std::slice::from_ref(&to.screen),
        &mut drawer,
        &mut operations,
    )
    .remove(0);
    let set = |bar: &str, key: &str, value: String| StoreOperation::SetKey {
        section: format!("bar.{bar}"),
        key: key.to_owned(),
        value,
    };
    if moving.keys.profile.is_none() {
        let profile = bars.moving_profile.token().to_owned();
        operations.push(set(&moving.id, KEY_PROFILE, profile));
    }
    match recorded.bars().iter().find(|bar| bar.screen == taken) {
        Some(displaced) => {
            operations.push(set(&displaced.id, KEY_SCREEN, format!("screen.{left}")));
            if displaced.keys.profile.is_none() {
                let profile = bars.displaced_profile.token().to_owned();
                operations.push(set(&displaced.id, KEY_PROFILE, profile));
            }
        }
        None => {
            let id = drawer.draw();
            let mut lines = vec![
                format!("[bar.{id}]"),
                format!("{KEY_SCREEN} = screen.{left}"),
                format!("{KEY_EDGE} = {}", edge_name(bars.displaced_edge)),
                format!("{KEY_PROFILE} = {}", bars.displaced_profile.token()),
            ];
            if !bars.displaced_enabled {
                lines.push(format!("{KEY_ENABLED} = false"));
            }
            operations.push(StoreOperation::InsertRecord {
                section: format!("bar.{id}"),
                lines,
                after: None,
            });
        }
    }
    operations.push(set(&moving.id, KEY_SCREEN, format!("screen.{taken}")));
    operations
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MoveBars, move_bar_operations};
    use crate::config::docking::DockEdge;
    use crate::config::hives::SeenScreen;
    use crate::config::resolve::{EffectiveBar, ScreenFacts, resolve};
    use crate::config::screens::{
        BarModule, BarModules, BarProfile, BarTarget, ConnectedScreen, IdContext, match_screens,
    };
    use crate::config::settings::SettingsStore;
    use crate::config::start::IdSource;
    use crate::config::{ConfigFile, store_from_text};

    struct Counting(u64);

    impl IdSource for Counting {
        fn next_value(&mut self) -> u64 {
            self.0 += 1;
            self.0
        }
    }

    fn clues(path: &str) -> ConnectedScreen {
        ConnectedScreen {
            device_path: Some(path.to_owned()),
            ..ConnectedScreen::default()
        }
    }

    fn target(record: Option<&str>, path: &str, edge: DockEdge) -> BarTarget {
        BarTarget {
            screen: SeenScreen {
                record: record.map(str::to_owned),
                clues: clues(path),
                name: None,
            },
            edge,
            lineup: crate::config::BarLineup::home(BarModules::of(&[BarModule::StartButton])),
        }
    }

    /// Both screens' bars as `store` resolves them, the first screen primary.
    fn bars(store: &SettingsStore) -> Vec<EffectiveBar> {
        let connected = [clues("pathA"), clues("pathB")];
        let pairs = match_screens(store.screens(), &connected);
        let record = |index: usize| {
            pairs
                .iter()
                .find(|(_, screen)| *screen == index)
                .map(|(record, _)| store.screens()[*record].id.clone())
        };
        let records = [record(0), record(1)];
        let facts: Vec<ScreenFacts> = (0..2)
            .map(|index| ScreenFacts {
                device_name: [r"\\.\DISPLAY1", r"\\.\DISPLAY2"][index],
                is_main: index == 0,
                is_primary: index == 0,
                bar: records[index]
                    .as_ref()
                    .and_then(|record| store.bars().iter().find(|bar| bar.screen == *record)),
            })
            .collect();
        resolve(store.look(), &ConfigFile::default(), &facts, crate::config::ThemeRules::UNCHECKED)
        .settings
        .screen_bars
    }

    fn moved(store: &SettingsStore, from: &BarTarget, to: &BarTarget) -> SettingsStore {
        let now = bars(store);
        let operations = move_bar_operations(
            store,
            from,
            to,
            DockEdge::Top,
            MoveBars {
                moving_profile: now[0].profile,
                displaced_edge: now[1].edge,
                displaced_profile: now[1].profile,
                displaced_enabled: now[1].enabled,
            },
            IdContext {
                source: &mut Counting(0),
                held_ids: &[],
            },
        );
        assert!(!operations.is_empty());
        store.with_operations(&operations).expect("it applies").0
    }

    #[test]
    fn a_move_onto_a_screen_with_a_bar_swaps_the_two_screens_and_their_content() {
        let store = store_from_text(
            "[screen.aa]\ndevice_path = pathA\n[screen.bb]\ndevice_path = pathB\n\
             [bar.b1]\nscreen = screen.aa\nprofile = main\n[bar.b2]\nscreen = screen.bb\n\
             edge = left\n",
        );
        let edited = moved(
            &store,
            &target(Some("aa"), "pathA", DockEdge::Bottom),
            &target(Some("bb"), "pathB", DockEdge::Left),
        );
        let bar = |id: &str| {
            edited
                .bars()
                .iter()
                .find(|bar| bar.id == id)
                .cloned()
                .expect("bar")
        };
        assert_eq!(bar("b1").screen, "bb");
        assert_eq!(bar("b1").keys.edge, Some(DockEdge::Top));
        assert_eq!(bar("b2").screen, "aa");
        assert_eq!(bar("b2").keys.edge, Some(DockEdge::Left));
        assert_eq!(
            bar("b2").keys.profile,
            Some(BarProfile::Secondary),
            "it keeps what it showed"
        );
        let after = bars(&edited);
        assert_eq!(after[1].profile, BarProfile::Main);
        assert_eq!(after[0].edge, DockEdge::Left);
    }

    #[test]
    fn a_move_onto_a_screen_with_a_default_bar_hands_that_bar_back_as_it_was() {
        let store = store_from_text(
            "[screen.aa]\ndevice_path = pathA\n[bar.b1]\nscreen = screen.aa\nedge = left\n",
        );
        let before = bars(&store);
        assert_eq!(
            before[1].edge,
            DockEdge::Left,
            "the default bar takes the main edge"
        );
        let edited = moved(
            &store,
            &target(Some("aa"), "pathA", DockEdge::Left),
            &target(None, "pathB", DockEdge::Left),
        );
        let after = bars(&edited);
        assert_eq!(
            (after[1].edge, after[1].profile),
            (DockEdge::Top, BarProfile::Main)
        );
        assert_eq!(
            (after[0].edge, after[0].profile),
            (DockEdge::Left, BarProfile::Secondary)
        );
        assert!(after[0].enabled && after[1].enabled);
    }

    #[test]
    fn with_no_bar_for_new_screens_a_move_never_leaves_two_bars() {
        let store = store_from_text("[screens]\nnew_screens = none\n");
        let before = bars(&store);
        assert_eq!(before.iter().filter(|bar| bar.enabled).count(), 1);
        let edited = moved(
            &store,
            &target(None, "pathA", DockEdge::Bottom),
            &target(None, "pathB", DockEdge::Bottom),
        );
        assert_eq!(edited.screens().len(), 2);
        let after = bars(&edited);
        assert_eq!(after.iter().filter(|bar| bar.enabled).count(), 1);
        assert!(after[1].enabled && after[1].profile == BarProfile::Main);
        assert_eq!(after[1].edge, DockEdge::Top);
    }
}
