//! Launching from a window button, and pinning to the bar. "New window"
//! relaunches what is running: the window's installed app by its AppsFolder
//! name, else the running program's own image path with no arguments; both
//! are exempt from trust, since nothing stored steers them. A pinned app with
//! no window launches its pin: an `app:` pin like a Start app tile, a `path:`
//! pin through the trust ask on its first launch (shown in Start). The
//! single-instance apps among them may bring their running window forward, so
//! each of the app's processes is allowed the foreground first.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::start_lifecycle::StartSource;
use super::timers::STARTING_TIMER;
use super::window_view::STARTING_WAIT;
use crate::app::windows::app_lookup::relaunch_of;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::identity::program_path;
use crate::config::{Step, StoreOperation, TileTarget, pin_to_bar, unpin_from_bar};
use crate::locale::TextKey;
use crate::platform::{LaunchWindow, allow_foreground};
use crate::ui::copy::{NEW_WINDOW, PIN_TO_BAR, Phrase, UNPIN_FROM_BAR};
use crate::ui::{StartAnchor, StartRun};

/// What the ask calls a pin with no label of its own.
const PINNED_APP: TextKey = TextKey::new("window_list.pinned_app");

impl AppState {
    /// What launching the slot's app again runs, if Hexway can launch it.
    pub(super) fn relaunch_target(&self, slot: &ListSlot) -> Option<(TileTarget, bool)> {
        let entry = slot
            .windows
            .first()
            .and_then(|bits| self.windows.model.entry(*bits))?;
        relaunch_of(entry, &self.windows.lookup)
    }

    /// Whether the slot's app can be launched again from here.
    pub(super) fn can_launch_again(&self, slot: &ListSlot) -> bool {
        slot.pin.is_some() || self.relaunch_target(slot).is_some()
    }

    /// Launch from a slot: a new window of its app, or its pin.
    pub(super) fn launch_from_slot(&mut self, slot: &ListSlot, elevated: bool) {
        if !slot.windows.is_empty() {
            let Some((target, packaged)) = self.relaunch_target(slot) else {
                return;
            };
            for bits in &slot.windows {
                if let Some(entry) = self.windows.model.entry(*bits) {
                    allow_foreground(entry.window().process_id());
                }
            }
            // A packaged app is never elevated this way; it opens as itself.
            let label = self.catalog().text(NEW_WINDOW);
            self.launch_target(&target, elevated && !packaged, label);
            return;
        }
        let pins = self.settings.session.store().pins().to_vec();
        let Some(pin) = slot.pin.and_then(|index| pins.get(index)) else {
            return;
        };
        let installed = match &pin.target {
            TileTarget::App(name) => self.apps.app_name(name).is_some() || !self.apps_known(),
            _ => false,
        };
        let running = match (&pin.target, &pin.target_path) {
            (TileTarget::App(_), _) if installed => pin.target.clone(),
            (TileTarget::App(_), Some(path)) => TileTarget::Path(path.clone()),
            (TileTarget::App(name), None) => TileTarget::App(name.clone()),
            (target, _) => target.clone(),
        };
        let label = pin
            .label
            .clone()
            .unwrap_or_else(|| self.catalog().text(PINNED_APP).to_owned());
        if let TileTarget::Path(_) = running {
            let run = if elevated {
                StartRun::OpenElevated {
                    target: running,
                    label,
                    record: Some(pin.record_name()),
                }
            } else {
                StartRun::Open {
                    target: running,
                    label,
                    record: Some(pin.record_name()),
                }
            };
            // Starting shows once the run is under way, after its ask.
            self.run_pin_through_trust(run);
            return;
        }
        self.note_starting(slot.key);
        self.launch_target(&running, elevated, &label);
    }

    /// A launch from a slot is under way: the slot shows it as starting until
    /// a window of its app appears or the wait runs out.
    pub(super) fn note_starting(&mut self, key: u64) {
        self.windows
            .starting
            .retain(|(starting, _)| *starting != key);
        self.windows.starting.push((key, Instant::now()));
        let _ = self
            .host
            .handle()
            .start_interval_timer(STARTING_TIMER, STARTING_WAIT);
        self.refresh_window_lists();
    }

    /// A launch shown as starting ran out its wait: show what is left.
    pub(super) fn on_starting_timer(&mut self) {
        self.host.handle().stop_timer(STARTING_TIMER);
        self.refresh_window_lists();
        let oldest = self.windows.starting.iter().map(|(_, at)| *at).min();
        if let Some(oldest) = oldest {
            let wait = STARTING_WAIT.saturating_sub(oldest.elapsed());
            let _ = self
                .host
                .handle()
                .start_interval_timer(STARTING_TIMER, wait);
        }
    }

    /// Hand a target to the launcher.
    fn launch_target(&mut self, target: &TileTarget, elevated: bool, label: &str) {
        let Some(mut request) = self.request_for(target) else {
            return;
        };
        if elevated {
            request.window = LaunchWindow::Elevated;
        }
        self.request_launch(label, request);
    }

    /// A path pin runs through the trust ask, shown in Start opened from the
    /// main bar, when it is not trusted yet; otherwise it runs at once.
    fn run_pin_through_trust(&mut self, run: StartRun) {
        let bar = self
            .bars
            .iter()
            .find(|bar| Some(&bar.monitor_device_name) == self.main_bar_device().as_ref())
            .or_else(|| self.bars.first());
        let Some(bar) = bar else {
            return;
        };
        let window = bar.handle;
        let anchor = bar.bar.start_button_anchor().unwrap_or(StartAnchor {
            rect: crate::render::LogicalRect {
                left: 0.0,
                top: 0.0,
                right: 0.0,
                bottom: 0.0,
            },
            seam_center: None,
        });
        if !self.start.visible {
            self.open_start(StartSource::Bar { window, anchor });
        }
        self.run_or_ask(run);
    }

    /// Pin the slot's app to the bar.
    pub(super) fn pin_slot(&mut self, slot: &ListSlot) {
        let Some((target, _)) = self.relaunch_target(slot) else {
            return;
        };
        let target_path = slot
            .windows
            .first()
            .and_then(|bits| self.windows.model.entry(*bits))
            .map(|entry| program_path(entry).to_owned())
            .filter(|path| !path.is_empty() && matches!(target, TileTarget::App(_)));
        let held = self.held_ids();
        let operations = pin_to_bar(
            self.settings.session.store(),
            &target,
            target_path.as_deref(),
            &mut self.record_ids,
            &held,
        );
        if let Some(operations) = operations {
            self.commit_bar_edit(PIN_TO_BAR, &operations);
        }
    }

    /// Unpin the slot's pin from the bar.
    pub(super) fn unpin_slot(&mut self, slot: &ListSlot) {
        let pins = self.settings.session.store().pins().to_vec();
        let Some(pin) = slot.pin.and_then(|index| pins.get(index)) else {
            return;
        };
        let operations = unpin_from_bar(self.settings.session.store(), &pin.id);
        self.commit_bar_edit(UNPIN_FROM_BAR, &operations);
    }

    /// Commit a bar edit as one step of the bar's own history, and show it.
    pub(super) fn commit_bar_edit(&mut self, label: TextKey, operations: &[StoreOperation]) {
        if !self.leaves_start_alone(operations) {
            return;
        }
        match self.settings.session.commit_operations(operations, None) {
            Ok(mut committed) => {
                let changes = std::mem::take(&mut committed.changes);
                if !changes.is_empty() {
                    self.windows.bar_history.record(Step {
                        label: Phrase::new(label),
                        changes,
                    });
                }
                self.hand_to_writer(committed);
                self.refresh_window_lists();
            }
            Err(refused) => eprintln!("hexway: the bar was not changed: {refused}"),
        }
    }

    /// Whether a complete list of the installed apps has arrived.
    fn apps_known(&self) -> bool {
        !self.apps.list().is_empty()
    }
}
