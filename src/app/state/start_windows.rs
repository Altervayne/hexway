//! Start's half of the window list: the open windows on this desktop, apps in
//! their order, for the Windows section of results with a "New window" row
//! after each app's windows; and a running app's tile or result switching to
//! its most recent window instead of launching it again. Which tiles a window
//! belongs to is decided once, by the same rule the switch uses, so a tile's
//! running mark, its window list and its "Switch" hint always agree with what
//! clicking it does. Windows on another virtual desktop do not count, so a
//! switch never flips desktops.

// -- Crate Imports --
use super::AppState;
use crate::app::windows::bar_place::{initial_of, program_name};
use crate::app::windows::grouping::{ListRules, ListSlot, list_slots};
use crate::app::windows::identity::program_path;
use crate::app::windows::model::WindowEntry;
use crate::config::{StartItem, StartTile, TileTarget, WindowGrouping, resolve_start_layout};
use crate::ui::{IconOf, StartWindow};

impl AppState {
    /// The slots of every listed window, grouped by app, pins aside.
    fn app_slots(&self) -> Vec<ListSlot> {
        let rules = ListRules {
            grouping: WindowGrouping::App,
            pins: &[],
            on_this_bar: &|_| true,
            pin_of: &|_| None,
        };
        list_slots(&self.windows.model, &rules)
    }

    /// The targets of every tile Start holds that can open a window.
    fn tile_targets(&self) -> Vec<TileTarget> {
        let layout = resolve_start_layout(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
        );
        let mut targets: Vec<TileTarget> = Vec::new();
        let mut add = |tile: &StartTile| {
            if let Some(target @ (TileTarget::App(_) | TileTarget::Path(_))) = &tile.target {
                if !targets.contains(target) {
                    targets.push(target.clone());
                }
            }
        };
        for page in &layout.pages {
            for item in &page.items {
                match item {
                    StartItem::Tile(tile) => add(tile),
                    StartItem::Folder { tiles, .. } => tiles.iter().for_each(&mut add),
                }
            }
        }
        targets
    }

    /// The open windows Start lists, grouped by app.
    pub(super) fn start_windows(&self) -> Vec<StartWindow> {
        let lookup = &self.windows.lookup;
        let tiles = self.tile_targets();
        let mut windows = Vec::new();
        for slot in self.app_slots() {
            let launchable = self.can_launch_again(&slot);
            for entry in slot
                .windows
                .iter()
                .filter_map(|bits| self.windows.model.entry(*bits))
            {
                let app = lookup.app_of(entry);
                let path = program_path(entry);
                let app_name =
                    app.map_or_else(|| program_name(path), |app| app.display_name.clone());
                let mut targets: Vec<TileTarget> = tiles
                    .iter()
                    .filter(|target| lookup.opens(target, entry))
                    .cloned()
                    .collect();
                if let Some(app) = app {
                    let own = TileTarget::App(app.parsing_name.clone());
                    if !targets.contains(&own) {
                        targets.push(own);
                    }
                }
                windows.push(StartWindow {
                    id: entry.bits() as u64,
                    title: entry.reading.title.clone(),
                    initial: initial_of(&app_name),
                    app: slot.key,
                    icon: app
                        .map(|app| IconOf::App(app.parsing_name.clone()))
                        .or_else(|| (!path.is_empty()).then(|| IconOf::Path(path.to_owned()))),
                    targets,
                    app_name,
                    launchable,
                    active: self
                        .windows
                        .model
                        .active()
                        .is_some_and(|active| active.bits() == entry.bits()),
                    attention: entry.attention,
                });
            }
        }
        windows
    }

    /// The window a Start target switches to: of the app or program it opens,
    /// on this desktop, the one used most lately.
    pub(super) fn running_window_of(&self, target: &TileTarget) -> Option<isize> {
        self.windows
            .model
            .entries()
            .iter()
            .filter(|entry| entry.is_listed() && self.windows.lookup.opens(target, entry))
            .max_by_key(|entry| entry.last_active)
            .map(WindowEntry::bits)
    }

    /// Launch an app Start lists again, by its group.
    pub(super) fn launch_start_app_again(&mut self, app: u64) {
        if let Some(slot) = self.app_slots().into_iter().find(|slot| slot.key == app) {
            self.launch_from_slot(&slot, false);
        }
    }
}
