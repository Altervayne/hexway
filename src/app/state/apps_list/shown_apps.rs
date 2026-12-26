//! What the pins, Start's tiles and the quick ring's items of installed apps
//! show, and the list as Start shows it. Each is derived from the list and
//! the programs read (`pin_identity`) every time it is drawn, and nothing
//! here writes: a pin, a tile or an item whose stored app left the list shows
//! the app now listed for its program, or the program itself, until the person
//! updates it.

// -- Crate Imports --
use super::super::AppState;
use super::module_apps::{module_of, own_folder};
use crate::app::windows::app_lookup::start_app_jump_list_id;
use crate::app::windows::bar_place::target_name;
use crate::app::windows::pin_identity::{Shown, shown_identity, stored_shown, tile_identity};
use crate::app::windows::program_cache::held;
use crate::config::{AppIconTarget, PinRecord, RingTarget, TileTarget, app_icon_for, resolve_start_layout};
use crate::platform::ProgramStrings;
use crate::ui::{AppList, IconOf, StartApp, TileIdentity};

impl AppState {
    /// What `target`, falling back to `target_path`, shows as now.
    pub(in crate::app::state) fn shown_of(&self, target: &TileTarget, target_path: Option<&str>) -> Shown<'_> {
        let cache = held(&self.apps.programs);
        shown_identity(target, target_path, &self.windows.lookup, self.apps.is_known(), &|path| cache.exists(path))
    }

    /// The names the program a target shows as gives itself, as last read.
    fn strings_of(&self, shown: &Shown<'_>) -> Option<ProgramStrings> {
        match shown {
            Shown::Program(path) => held(&self.apps.programs).strings_of(path).cloned(),
            Shown::App(_) | Shown::Rematched(_) | Shown::AsStored => None,
        }
    }

    /// Whether the person chose an icon for `target`, wherever it shows.
    fn chose_icon_for(&self, target: &TileTarget) -> bool {
        let icons = self.settings.session.store().start().app_icons();
        AppIconTarget::of_tile(target).is_some_and(|target| app_icon_for(icons, &target).is_some())
    }

    /// The name and icon a pin shows on a button with no window.
    pub(in crate::app::state) fn pin_face(&self, pin: &PinRecord) -> (String, IconOf) {
        self.stored_face((pin.label.as_deref(), &pin.target, pin.target_path.as_deref()), |_| match &pin.target {
            TileTarget::Path(path) => self.windows.lookup.program_name(path),
            target => target_name(target),
        })
    }

    /// The name and icon a pin or a quick ring item of an app or a program
    /// shows, its own `label` first; `derived` names what nothing else does,
    /// given what it shows as.
    pub(in crate::app::state) fn stored_face(
        &self,
        (label, target, target_path): (Option<&str>, &TileTarget, Option<&str>),
        derived: impl FnOnce(&Shown<'_>) -> String,
    ) -> (String, IconOf) {
        let shown = self.shown_of(target, target_path);
        let strings = self.strings_of(&shown);
        stored_shown((label, target), &shown, strings.as_ref(), self.chose_icon_for(target), || derived(&shown))
    }

    /// What each Start tile whose app left the list shows in its place, once
    /// per stored app and program.
    fn tile_identities(&self) -> Vec<TileIdentity> {
        let store = self.settings.session.store();
        let layout = resolve_start_layout(store.start(), &self.settings.effective.launcher.entries);
        let mut identities: Vec<TileIdentity> = Vec::new();
        for tile in layout.tiles() {
            let Some(target @ TileTarget::App(parsing_name)) = &tile.target else {
                continue;
            };
            let seen = |identity: &TileIdentity| {
                identity.parsing_name.eq_ignore_ascii_case(parsing_name) && identity.target_path == tile.target_path
            };
            if identities.iter().any(seen) {
                continue;
            }
            let shown = self.shown_of(target, tile.target_path.as_deref());
            let strings = self.strings_of(&shown);
            let stored = (parsing_name.as_str(), tile.target_path.as_deref());
            let face = (strings.as_ref(), self.chose_icon_for(target));
            identities.extend(tile_identity(stored, &shown, face, &layout));
        }
        identities
    }

    /// The programs the pins, Start's tiles and the ring's items show as when
    /// their app left the list and no listed app runs them, so their names
    /// are worth reading.
    pub(in crate::app::state) fn wanted_programs(&self) -> Vec<String> {
        let store = self.settings.session.store();
        let layout = resolve_start_layout(store.start(), &self.settings.effective.launcher.entries);
        let pins = store.pins().iter().map(|pin| (&pin.target, &pin.target_path));
        let tiles = layout.tiles().filter_map(|tile| Some((tile.target.as_ref()?, &tile.target_path)));
        let ring = store.ring().picks().filter_map(|(_, pick)| match &pick.target {
            Some(RingTarget::Tile(target)) => Some((target, &pick.target_path)),
            _ => None,
        });
        let mut wanted: Vec<String> = Vec::new();
        for (target, target_path) in pins.chain(tiles).chain(ring) {
            let lookup = &self.windows.lookup;
            let shown = shown_identity(target, target_path.as_deref(), lookup, self.apps.is_known(), &|_| true);
            if let Shown::Program(path) = shown {
                if !wanted.contains(&path) {
                    wanted.push(path);
                }
            }
        }
        wanted
    }

    /// Give Start the list as it shows it, with what each tile whose app left
    /// it shows instead.
    pub(in crate::app::state) fn hand_apps_to_start(&mut self) {
        let first = self.apps.first.clone().unwrap_or_default();
        let own = own_folder();
        let list = AppList {
            known: self.apps.known,
            apps: self
                .apps
                .apps
                .iter()
                .map(|app| {
                    let name = app.parsing_name.to_lowercase();
                    StartApp {
                        name: app.display_name.clone(),
                        parsing_name: app.parsing_name.clone(),
                        link_target: app.link_target.clone(),
                        module: app.link_target.as_deref().zip(own).and_then(|(target, folder)| module_of(target, folder)),
                        is_new: !first.contains(&name) && !self.apps.opened.contains(&name),
                        jump_id: start_app_jump_list_id(app).0,
                    }
                })
                .collect(),
            identities: self.tile_identities(),
        };
        if self.start.start.set_apps(list) && self.start.visible {
            self.start.handle.invalidate_all();
        }
    }
}
