//! Each bar's window list, made from the model: which windows belong on which
//! bar (its own screen's by default, with windows on a screen that has no bar
//! going to the main bar), the pins shown first, grouping, and what each
//! button shows (icon, title, count, active, attention, a watch, its call).
//! A bar repaints only when what it draws changed; while one of Hexway's own
//! surfaces is in front no button is active. Hives lead every bar.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::bar_parts::window_buttons;
use super::hive_extras::narrowed;
use super::own_window_keys::own_first;
use super::tray::refresh_lists;
use crate::app::windows::app_lookup::pin_holds;
use crate::app::windows::bar_place::{BarPlace, initial_of, pin_icon, pin_name};
use crate::app::windows::calls::unseen_without_button;
use crate::app::windows::grouping::{ListRules, ListSlot, in_dragged_order, list_slots};
use crate::app::windows::identity::program_path;
use crate::app::windows::launch_pending::shows_empty;
use crate::app::windows::model::WindowEntry;
use crate::app::windows::pin_identity::button_app;
use crate::config::{BarModule, PinRecord};
use crate::platform::{Foreground, foreground};
use crate::render::DpiScale;
use crate::ui::{IconOf, SlotFace, WindowListView, WindowSlot, button_face};

impl AppState {
    /// The device name of the main bar's screen: the main screen's when it
    /// has a bar, else the first bar's.
    pub(super) fn main_bar_device(&self) -> Option<String> {
        self.bars
            .iter()
            .find(|bar| bar.spec.is_main)
            .or_else(|| self.bars.first())
            .map(|bar| bar.monitor_device_name.clone())
    }

    /// Make every bar's list again, the calls followed first, and repaint the
    /// bars whose list changed. What opens or closes over a bar ends here too.
    pub(super) fn refresh_window_lists(&mut self) {
        self.follow_magnify();
        refresh_lists(self);
        self.sync_app_names();
    }

    /// Make every bar's list and hand it over, repainting the bars whose list
    /// changed.
    pub(in crate::app::state) fn show_window_lists(&mut self) {
        let now = Instant::now();
        let bar_handles: Vec<_> = self.bars.iter().map(|bar| bar.handle).collect();
        self.windows
            .order
            .retain(|(bar, _)| bar_handles.contains(bar));
        let pins: Vec<PinRecord> = self.settings.session.store().pins().to_vec();
        let effective = self.settings.effective.window_list;
        let main = self.main_bar_device().unwrap_or_default();
        let surface_in_front = matches!(foreground(), Foreground::Hexway);
        // A window on a screen whose bar lists no windows goes to the main
        // bar, as one on a screen with no bar does.
        let bar_screens: Vec<String> = self
            .bars
            .iter()
            .filter(|bar| bar.spec.lineup.contains(BarModule::Windows))
            .map(|bar| bar.monitor_device_name.clone())
            .collect();
        let (hive_views, tabs) = self.hive_slot_views(surface_in_front);
        let own_slots = self.own_slots(&main);
        let mut slots_by_bar = Vec::with_capacity(self.bars.len());
        let mut views = Vec::with_capacity(self.bars.len());
        for bar in &self.bars {
            let place = BarPlace {
                screen: &bar.monitor_device_name,
                main: &main,
                bar_screens: &bar_screens,
                scope: bar.spec.window_scope,
            };
            let (lists_windows, lists_hives) = (
                bar.spec.lineup.contains(BarModule::Windows),
                bar.spec.lineup.contains(BarModule::Hives),
            );
            let pin_ids: Vec<String> = if place.shows_pins(effective.show_pins) {
                pins.iter().map(|pin| pin.id.clone()).collect()
            } else {
                Vec::new()
            };
            let lookup = &self.windows.lookup;
            let on_this_bar = |entry: &WindowEntry| place.lists(entry.reading.screen.as_deref()) && !self.windows.net.hides(entry.window());
            let pin_of =
                |entry: &WindowEntry| pins.iter().position(|pin| pin_holds(pin, entry, lookup));
            let rules = ListRules {
                grouping: effective.grouping,
                pins: &pin_ids,
                on_this_bar: &on_this_bar,
                pin_of: &pin_of,
            };
            let mut slots = if lists_windows {
                list_slots(&self.windows.model, &rules)
            } else {
                Vec::new()
            };
            in_dragged_order(&mut slots, self.dragged_order(bar.handle));
            let spec = bar.spec.ui_spec();
            // What the bar draws decides what can repaint it: a bar of icons
            // never repaints for a title.
            let buttons = window_buttons(&bar.spec, effective.buttons);
            let own = own_slots
                .iter()
                .filter(|(screen, _)| screen.eq_ignore_ascii_case(&bar.monitor_device_name))
                .filter(|_| lists_windows)
                .map(|(_, slot)| slot.clone());
            let hives = hive_views.iter().filter(|_| lists_hives).map(|hive| narrowed(hive, spec.is_wide()));
            let others = hives.chain(slots.iter().map(|slot| {
                WindowSlot {
                    hive_tab: tabs
                        .iter()
                        .find(|(bits, _)| slot.windows.contains(bits))
                        .map(|(_, color)| color.clone()),
                    ..self.slot_view(slot, &pins, spec.is_wide(), surface_in_front)
                }
            }));
            let view = WindowListView {
                slots: own_first(own, others),
                buttons: Some(buttons),
            };
            slots_by_bar.push((bar.handle, slots));
            views.push(view);
        }
        let on_bars = |bits| slots_by_bar.iter().flat_map(|(_, slots)| slots).any(|slot: &ListSlot| slot.windows.contains(&bits));
        let unseen = unseen_without_button(self.windows.model.entries(), on_bars);
        // A launch ends once no bar shows its button empty: a window of its
        // app came, from whatever process.
        let empty = |key| shows_empty(slots_by_bar.iter().flat_map(|(_, slots)| slots), key);
        self.windows.starting.settle(now, |key| !empty(key));
        self.windows.slots_by_bar = slots_by_bar;
        let mut wanted_icons = Vec::new();
        for (bar, view) in self.bars.iter_mut().zip(views) {
            let attention_changed = bar.bar.set_start_attention(unseen);
            if bar.bar.set_window_list(view) || attention_changed {
                bar.handle.invalidate_all();
            }
            wanted_icons.extend(
                bar.bar
                    .wanted_window_icons(DpiScale::from_dots_per_inch(bar.dpi)),
            );
        }
        self.windows.bar_icon_keys = wanted_icons.iter().map(|request| request.key).collect();
        self.request_icons(wanted_icons);
        self.request_overlay_pictures();
        self.refresh_open_flyout();
        self.refresh_start_badges();
        self.after_pop_lists();
        self.hold_escape_while_dragging();
    }

    /// The name of a slot's app: the installed app's, the pin's, else the
    /// one its window goes by.
    pub(super) fn slot_app_name(&self, slot: &ListSlot) -> String {
        let pins = self.settings.session.store().pins();
        let entry = slot
            .windows
            .first()
            .and_then(|bits| self.windows.model.entry(*bits));
        entry
            .and_then(|entry| self.windows.lookup.app_of(entry))
            .map(|app| app.display_name.clone())
            .or_else(|| slot.pin.and_then(|index| pins.get(index)).map(|pin| self.pin_face(pin).0))
            .or_else(|| entry.map(|entry| self.windows.lookup.window_name(entry)))
            .unwrap_or_default()
    }

    /// What one slot's button shows. `surface_in_front` keeps every button
    /// from showing as active.
    pub(super) fn slot_view(
        &self,
        slot: &ListSlot,
        pins: &[PinRecord],
        wide: bool,
        surface_in_front: bool,
    ) -> WindowSlot {
        let model = &self.windows.model;
        let entries: Vec<&WindowEntry> = slot
            .windows
            .iter()
            .filter_map(|bits| model.entry(*bits))
            .collect();
        let pin = slot.pin.and_then(|index| pins.get(index));
        let window_app = entries.first().and_then(|entry| self.windows.lookup.app_of(entry));
        // A button that holds only its pin shows what the pin's app is now.
        let app = button_app(window_app, !entries.is_empty(), || pin.map(|pin| self.pin_face(pin)));
        let in_front = entries.iter().find(|entry| {
            model
                .active()
                .is_some_and(|active| active.bits() == entry.bits())
        });
        let recent = entries.iter().max_by_key(|entry| entry.last_active);
        let shown = in_front.or(recent).copied();
        let app_name = app
            .as_ref()
            .map(|(name, _)| name.clone())
            .or_else(|| pin.and_then(|pin| pin.label.clone()))
            .or_else(|| self.windows.lookup.listed_name(entries.first()?).map(str::to_owned));
        let label = match shown {
            Some(entry) if wide && entries.len() > 1 => app_name
                .clone()
                .unwrap_or_else(|| entry.reading.title.clone()),
            Some(entry) => entry.reading.title.clone(),
            None => app_name
                .clone()
                .or_else(|| pin.map(pin_name))
                .unwrap_or_default(),
        };
        let icon = app
            .map(|(_, icon)| icon)
            .or_else(|| pin.map(pin_icon))
            .or_else(|| {
                let path = program_path(entries.first()?);
                (!path.is_empty()).then(|| IconOf::Path(path.to_owned()))
            });
        let (icon, face) = button_face(self.settings.session.store().start().app_icons(), icon);
        WindowSlot {
            key: slot.key,
            icon,
            initial: initial_of(&app_name.unwrap_or_else(|| label.clone())),
            label,
            windows: entries.len(),
            active: in_front.is_some() && !surface_in_front,
            front: in_front.is_some(),
            pinned: slot.pin.is_some(),
            attention: entries.iter().any(|entry| entry.attention),
            watched: entries.iter().any(|entry| self.is_watched(entry.bits())),
            hung: entries.len() == 1 && entries[0].reading.flags.hung,
            starting: entries.is_empty() && self.windows.starting.is_pending(slot.key, Instant::now()),
            children: if wide {
                self.wide_children(slot, in_front.is_some())
            } else {
                Vec::new()
            },
            hive: None,
            hive_tab: None,
            own: false,
            own_logo: None,
            face: face.map(SlotFace),
            badge: self.entries_badge(&entries),
        }
    }
}
