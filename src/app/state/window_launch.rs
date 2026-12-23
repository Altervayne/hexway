//! Launching from a window button, and committing the bar's edits. "New window"
//! relaunches what is running: the window's installed app by its AppsFolder
//! name, else the running program's own image path with no arguments; both
//! are exempt from trust, since nothing stored steers them. A pinned app with
//! no window launches its pin (`slot_launch` decides): an `app:` pin like a
//! Start app tile, a program through the trust ask (Start opens only to show
//! it), which a pin made from Hexway's own menu answered as it was made. The
//! single-instance apps among them may bring their running window forward, so
//! each of the app's processes is allowed the foreground first, and the owner
//! of each tray icon that runs the pin's program at the click (an app with no
//! window has no other process to grant).

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::bar_parts::{main_or_first, part_showing};
use super::start_lifecycle::StartSource;
use super::timers::STARTING_TIMER;
use crate::app::windows::app_lookup::relaunch_of;
use crate::app::windows::click_trace::launch_line;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::launch_pending::PENDING_WAIT;
use crate::app::windows::slot_launch::{SlotLaunch, slot_launch};
use crate::config::{BarModule, Step, StoreOperation, TileTarget};
use crate::locale::TextKey;
use crate::platform::{LaunchWindow, allow_foreground, trace_click};
use crate::ui::copy::{NEW_WINDOW, Phrase};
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

    /// What launching from a slot runs, as `slot_launch` decides it with the
    /// pins and apps known now.
    pub(super) fn slot_plan(&self, slot: &ListSlot) -> SlotLaunch {
        let pin = slot.pin.and_then(|index| self.settings.session.store().pins().get(index));
        let installed = |name: &str| self.apps.app_name(name).is_some() || !self.apps_known();
        slot_launch(!slot.windows.is_empty(), self.relaunch_target(slot), pin, &installed)
    }

    /// Launch from a slot as a plain click does (`launch_slot`).
    pub(super) fn launch_from_slot(&mut self, slot: &ListSlot, elevated: bool) {
        self.launch_slot(slot, elevated, false);
    }

    /// Launch from a slot: a new window of its app, or its pin. A running app
    /// its window cannot relaunch (a helper process's) opens through its pin;
    /// with `fresh` (a new window asked for, or a fallback) that run never
    /// switches to a window the pin already has.
    pub(super) fn launch_slot(&mut self, slot: &ListSlot, elevated: bool, fresh: bool) {
        let pins = self.settings.session.store().pins().to_vec();
        let pin = slot.pin.and_then(|index| pins.get(index));
        self.windows.net.fresh_run = pin.filter(|_| fresh).map(|pin| pin.record_name());
        let plan = self.slot_plan(slot);
        trace_click(|| launch_line(slot.key, &plan));
        let label = || pin.and_then(|pin| pin.label.clone()).unwrap_or_else(|| self.catalog().text(PINNED_APP).to_owned());
        match plan {
            SlotLaunch::Relaunch { target, packaged } => {
                for bits in &slot.windows {
                    if let Some(entry) = self.windows.model.entry(*bits) {
                        allow_foreground(entry.window().process_id());
                    }
                }
                // A packaged app is never elevated this way; it opens as itself.
                let label = self.catalog().text(NEW_WINDOW);
                self.launch_target(&target, elevated && !packaged, label, None);
            }
            SlotLaunch::PinThroughTrust(target) => {
                self.allow_running_tray_apps(&target, pin);
                let (label, record) = (label(), pin.map(|pin| pin.record_name()));
                let run = if elevated {
                    StartRun::OpenElevated { target, label, record }
                } else {
                    StartRun::Open { target, label, record }
                };
                // Starting shows once the run is under way, after any ask.
                self.run_pin_through_trust(run);
            }
            SlotLaunch::Pin(target) => {
                self.allow_running_tray_apps(&target, pin);
                let label = label();
                let serial = self.note_starting(slot.key);
                self.launch_target(&target, elevated, &label, Some((slot.key, serial)));
            }
            SlotLaunch::Nothing => {}
        }
        // A run left waiting on a trust ask never inherits it.
        self.windows.net.fresh_run = None;
    }

    /// A launch from a slot is under way: the slot shows it as starting until
    /// a window of its app appears, a grace after its process ends, or the
    /// wait runs out. Returns the launch's serial.
    pub(super) fn note_starting(&mut self, key: u64) -> u64 {
        let serial = self.windows.starting.note(key, Instant::now());
        let _ = self
            .host
            .handle()
            .start_interval_timer(STARTING_TIMER, PENDING_WAIT);
        self.refresh_window_lists();
        serial
    }

    /// A launch shown as starting ran out its wait: show what is left.
    pub(super) fn on_starting_timer(&mut self) {
        self.host.handle().stop_timer(STARTING_TIMER);
        self.refresh_window_lists();
        if let Some(next) = self.windows.starting.next_end() {
            let wait = next.saturating_duration_since(Instant::now());
            let _ = self
                .host
                .handle()
                .start_interval_timer(STARTING_TIMER, wait);
        }
    }

    /// A slot's launch failed: the slot stops waiting.
    pub(super) fn on_slot_launch_failed(&mut self, launch: (u64, u64)) {
        if self.windows.starting.failed(launch) {
            self.refresh_window_lists();
        }
    }

    /// The process a slot's launch started ended: the slot waits a grace
    /// more, for a window the process handed the launch to.
    pub(super) fn on_slot_process_ended(&mut self, launch: (u64, u64)) {
        if self.windows.starting.process_ended(launch, Instant::now()) {
            self.on_starting_timer();
        }
    }

    /// Hand a target to the launcher; `pending` names the slot and the launch
    /// serial that wait for it.
    fn launch_target(&mut self, target: &TileTarget, elevated: bool, label: &str, pending: Option<(u64, u64)>) {
        let Some(mut request) = self.request_for(target) else {
            return;
        };
        if elevated {
            request.window = LaunchWindow::Elevated;
        }
        self.request_slot_launch(label, request, pending);
    }

    /// A path pin runs through the trust ask, shown in Start opened from the
    /// main bar, when it is not trusted yet; otherwise it runs at once, with
    /// Start left shut.
    fn run_pin_through_trust(&mut self, run: StartRun) {
        let pins = main_or_first(&self.bars).map(|index| part_showing(&self.bars, index, BarModule::Windows));
        let Some(bar) = pins.map(|index| &self.bars[part_showing(&self.bars, index, BarModule::StartButton)]) else {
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
        let run = self.terminal_command(run);
        let at_once = runs_with_start_shut(self.start.visible, self.ask_before(&run).is_none());
        trace_click(|| format!("pin run: {}", if at_once { "runs at once" } else { "asks in Start" }));
        if at_once {
            // Nothing to ask: Start stays shut, and the chip sits by this bar.
            self.runs.started_from = Some(window);
            self.run_from_start(run);
            return;
        }
        if !self.start.visible {
            self.open_start(StartSource::Bar { window, anchor });
        }
        self.run_or_ask(run);
    }

    /// Commit a bar edit as one step of the bar's own history, and show it.
    /// Returns whether it was made.
    pub(super) fn commit_bar_edit(&mut self, label: TextKey, operations: &[StoreOperation]) -> bool {
        self.commit_bar_step(Phrase::new(label), operations)
    }

    /// Commit a bar edit as one step of the bar's own history named `label`,
    /// and show it. Returns whether it was made.
    pub(super) fn commit_bar_step(&mut self, label: Phrase, operations: &[StoreOperation]) -> bool {
        if !self.leaves_start_alone(operations) {
            return false;
        }
        match self.settings.session.commit_operations(operations, None) {
            Ok(mut committed) => {
                let changes = std::mem::take(&mut committed.changes);
                if !changes.is_empty() {
                    self.windows.bar_history.record(Step { label, changes });
                }
                self.hand_to_writer(committed);
                self.refresh_window_lists();
                true
            }
            Err(refused) => {
                eprintln!("hexway: the bar was not changed: {refused}");
                false
            }
        }
    }

    /// Whether a complete list of the installed apps has arrived.
    fn apps_known(&self) -> bool {
        !self.apps.list().is_empty()
    }
}

/// Whether a pinned run goes ahead with Start left shut: only when Start is
/// not already showing and there is nothing to ask. With Start showing, the
/// run takes the usual path, which hands over and closes it.
fn runs_with_start_shut(start_visible: bool, nothing_to_ask: bool) -> bool {
    !start_visible && nothing_to_ask
}

#[cfg(test)]
mod tests {
    use super::runs_with_start_shut;

    #[test]
    fn a_pinned_run_skips_start_only_when_start_is_shut_and_nothing_is_asked() {
        assert!(runs_with_start_shut(false, true));
        assert!(!runs_with_start_shut(false, false));
        assert!(!runs_with_start_shut(true, true), "Start showing: the usual path closes it");
        assert!(!runs_with_start_shut(true, false));
    }
}
