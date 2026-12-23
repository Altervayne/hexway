//! Weighing changes for Start's reach on two screens side by side: a first
//! edit that makes a screen's records, a content that follows the main bar,
//! the last Start button, the hotkey and new screens, changes made while one
//! waits to be kept, and a change kept through an undo and a redo. The world
//! here is shared with `start_reach_run_tests`.

// -- Crate Imports --
use super::directory::{KnownScreen, MainScreen, rematched};
use super::start_reach::{ReachModel, StartReach, Verdict};
use crate::config::{
    BarEdit, BarModule, BarProfile, BarTarget, ConfigFile, ConnectedScreen, DockEdge, Edit,
    HotkeySetting, IdContext, IdSource, NewScreens, SeenScreen, SettingsStore, StoreOperation,
    bar_edit_operations, store_from_text,
};
use crate::platform::{Monitor, ScreenRectangle};

pub(super) struct Counting(u64);

impl Counting {
    pub(super) fn new() -> Counting {
        Counting(0)
    }
}

impl IdSource for Counting {
    fn next_value(&mut self) -> u64 {
        self.0 += 1;
        self.0 * 0x1111
    }
}

pub(super) fn screens() -> Vec<KnownScreen> {
    (0..2)
        .map(|index| {
            let bounds = ScreenRectangle {
                left: index * 1920,
                top: 0,
                right: (index + 1) * 1920,
                bottom: 1080,
            };
            KnownScreen {
                monitor: Monitor {
                    device_name: format!(r"\\.\DISPLAY{}", index + 1),
                    bounds,
                    work_area: bounds,
                    is_primary: index == 0,
                    dpi: 96,
                },
                clues: ConnectedScreen {
                    device_path: Some(format!("path{index}")),
                    ..ConnectedScreen::default()
                },
                name: None,
                record: None,
            }
        })
        .collect()
}

/// The world a test weighs changes in.
pub(super) struct World {
    config_file: ConfigFile,
    screens: Vec<KnownScreen>,
    main: Option<MainScreen>,
    taskbars: Vec<Vec<DockEdge>>,
    hotkey_held: bool,
    /// Hexway replaces the Windows taskbar.
    pub(super) status_net: bool,
    ids: Counting,
}

impl World {
    pub(super) fn new(hotkey_held: bool) -> World {
        let screens = screens();
        World {
            config_file: ConfigFile::default(),
            main: MainScreen::of(&screens),
            screens,
            taskbars: vec![Vec::new(), Vec::new()],
            hotkey_held,
            status_net: false,
            ids: Counting(0),
        }
    }

    pub(super) fn model(&self) -> ReachModel<'_> {
        ReachModel {
            config_file: &self.config_file,
            screens: &self.screens,
            main: self.main.as_ref(),
            taskbar_edges: &self.taskbars,
            hotkey_held: self.hotkey_held,
            status_net: self.status_net,
        }
    }

    /// The operations making `edit` on screen `index`'s bar in `store`.
    pub(super) fn edit(
        &mut self,
        store: &SettingsStore,
        index: usize,
        edit: BarEdit,
    ) -> Vec<StoreOperation> {
        let effective = self.model().effective(store);
        let screen = &rematched(&self.screens, store.screens())[index];
        let bar = effective.screen_bars[index];
        let target = BarTarget {
            screen: SeenScreen {
                record: screen.record.clone(),
                clues: screen.clues.clone(),
                name: None,
            },
            edge: bar.edge,
            lineup: bar.lineup,
        };
        let ids = IdContext {
            source: &mut self.ids,
            held_ids: &[],
        };
        bar_edit_operations(store, &target, edit, ids)
    }
}

pub(super) fn applied(store: &SettingsStore, operations: &[StoreOperation]) -> SettingsStore {
    store.with_operations(operations).expect("it applies").0
}

#[test]
fn a_first_edit_is_weighed_against_the_records_it_makes() {
    let store = store_from_text(
        "[screen.aa]\ndevice_path = path0\n[bar.b1]\nscreen = screen.aa\nedge = right\n\
         visibility = pop_out\n",
    );
    let mut world = World::new(true);
    assert_eq!(
        world.model().reach(&store),
        StartReach::Button,
        "the second screen's bar"
    );
    let operations = world.edit(&store, 1, BarEdit::Enabled(false));
    assert_eq!(
        world.model().verdict(&store, &operations, None),
        Verdict::Guard
    );
    world.hotkey_held = false;
    assert_eq!(
        world.model().verdict(&store, &operations, None),
        Verdict::RefuseNowhere
    );
}

#[test]
fn a_content_that_follows_the_main_bar_is_weighed_as_it_will_be() {
    let store = store_from_text(
        "[screen.aa]\ndevice_path = path0\n[screen.bb]\ndevice_path = path1\n\
         [bar.b1]\nscreen = screen.aa\nprofile = main\n\
         [bar.b2]\nscreen = screen.bb\nprofile = same_as_main\n",
    );
    let mut world = World::new(true);
    let operations = world.edit(&store, 0, BarEdit::Profile(BarProfile::Minimal));
    assert_eq!(
        world.model().verdict(&store, &operations, None),
        Verdict::Guard
    );
    let operations = world.edit(&store, 0, BarEdit::Profile(BarProfile::Secondary));
    assert_eq!(
        world.model().verdict(&store, &operations, None),
        Verdict::Apply
    );
}

#[test]
fn the_last_start_button_is_guarded() {
    let store = store_from_text(
        "[screen.aa]\ndevice_path = path0\n[screen.bb]\ndevice_path = path1\n\
         [bar.b2]\nscreen = screen.bb\nprofile = custom\nend = clock\n",
    );
    let mut world = World::new(true);
    let operations = world.edit(&store, 0, BarEdit::Module(BarModule::StartButton, false));
    assert_eq!(
        world.model().verdict(&store, &operations, None),
        Verdict::Guard
    );
}

#[test]
fn clearing_the_hotkey_or_new_screens_is_weighed_too() {
    let store = store_from_text(
        "[screen.aa]\ndevice_path = path0\n[bar.b1]\nscreen = screen.aa\nedge = right\n\
         visibility = pop_out\n",
    );
    let world = World::new(true);
    let no_bar = [Edit::NewScreens(NewScreens::Nothing).operation()];
    assert_eq!(world.model().verdict(&store, &no_bar, None), Verdict::Guard);
    let kept = applied(&store, &no_bar);
    assert_eq!(world.model().reach(&kept), StartReach::HotkeyOnly);
    let no_hotkey = [Edit::StartHotkey(HotkeySetting::Off).operation()];
    assert_eq!(
        world.model().verdict(&kept, &no_hotkey, None),
        Verdict::RefuseNowhere
    );
    assert_eq!(
        world.model().verdict(&store, &no_hotkey, None),
        Verdict::Apply
    );
}

#[test]
fn a_screen_standing_in_for_an_unplugged_main_keeps_start_reachable() {
    let store = store_from_text(
        "[screen.aa]\ndevice_path = path0\n[screen.bb]\ndevice_path = path1\n\
         [bar.b1]\nscreen = screen.aa\nprofile = minimal\n\
         [bar.b2]\nscreen = screen.bb\nprofile = main\n",
    );
    let mut world = World::new(false);
    assert_eq!(world.model().reach(&store), StartReach::Button);
    world.screens.truncate(1);
    world.taskbars.truncate(1);
    assert_eq!(
        world.model().reach(&store),
        StartReach::Button,
        "it shows main's content"
    );
    let effective = world.model().effective(&store);
    assert_eq!(effective.screen_bars[0].profile, BarProfile::Main);
    assert_eq!(
        store.bars()[0].keys.profile,
        Some(BarProfile::Minimal),
        "nothing written"
    );
}

#[test]
fn the_net_never_approves_a_persons_stranding_change_nor_reaches_the_file() {
    let store = store_from_text(
        "[screen.aa]\ndevice_path = path0\n[bar.b1]\nscreen = screen.aa\nedge = right\n\
         visibility = pop_out\n",
    );
    let mut world = World::new(false);
    let operations = world.edit(&store, 1, BarEdit::Enabled(false));
    assert_eq!(
        world.model().verdict(&store, &operations, None),
        Verdict::RefuseNowhere,
        "weighed with the net off"
    );
    let after = applied(&store, &operations);
    let written = after.line_texts();
    assert_eq!(world.model().reach(&after), StartReach::Nowhere);
    let weighed = world.model().effective(&after);
    assert_eq!(
        weighed.screen_bars[0].pop_out.visibility,
        crate::config::BarVisibility::PopOut,
        "no bar forced out while weighing"
    );
    assert_eq!(after.line_texts(), written, "resolving writes nothing");
}
