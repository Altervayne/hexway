//! Following other processes' windows: the watch that marks changes, the
//! drain that reads each marked window again into the model, and the full
//! reconcile at startup, after an Explorer restart, when displays settle, when
//! the change set overflows, and at each Start open. A reconcile keeps what
//! survives (attention, recency, facts) and costs well under a frame.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::drag_hover::DwellSpot;
use super::timers::{LABEL_DELAY, LABEL_TIMER};
use crate::app::windows::app_lookup::AppLookup;
use crate::app::windows::click_net::ClickNet;
use crate::app::windows::clicks::PressSample;
use crate::app::windows::grouping::ListSlot;
use crate::app::windows::launch_pending::{PENDING_WAIT, PendingLaunches};
use crate::app::windows::model::{FactsWanted, WindowModel};
use crate::app::windows::request_follow::RequestFollowUp;
use crate::app::windows::switch_rules::{DoubleClickGuard, SwitchAttempt};
use crate::app::windows::tracking_rules::{
    ListChanges, Repaint, foreign_foreground, is_title_only_change, is_uncloaking, note_redraw,
};
use crate::config::History;
use crate::platform::{
    BandCause, ForeignWindow, MouseButton, WindowChange, WindowHandle, WindowWatch, enumerate_windows,
    is_hexway_window, owner_window, process_facts, read_window, take_window_changes, window_hidden_bits, window_process,
};
use crate::ui::WindowButtonHit;
use crate::ui::copy::Phrase;

/// What the UI thread keeps of other processes' windows.
#[derive(Default)]
pub(super) struct WindowTracking {
    pub(super) model: WindowModel,
    /// Windows that refused a request: run as administrator.
    pub(super) refused: Vec<ForeignWindow>,
    /// Minimize and close requests sent and not yet seen answered.
    pub(super) follow: RequestFollowUp,
    /// The button a click last switched or minimized from.
    pub(super) guard: DoubleClickGuard,
    /// The switch Hexway asked for last.
    pub(super) last_attempt: Option<SwitchAttempt>,
    /// Launches in flight from a slot, until a window of its app appears, its
    /// process ends or the wait ends.
    pub(super) starting: PendingLaunches,
    /// Each bar's slots as last shown, for its clicks.
    pub(super) slots_by_bar: Vec<(WindowHandle, Vec<ListSlot>)>,
    /// Windows a person is dragging or sizing now: never placed meanwhile.
    /// Each with when its drag began.
    pub(super) moving: Vec<(isize, Instant)>,
    /// The order each bar's slots were dragged into, by key, kept for the
    /// session.
    pub(super) order: Vec<(WindowHandle, Vec<u64>)>,
    /// The icons the bars want, so an icon arriving repaints them only then;
    /// the open surface's are read from it as they arrive.
    pub(super) bar_icon_keys: Vec<u64>,
    /// Processes Hexway launched lately: a window of one ends the starting
    /// state of the button the launch came from.
    pub(super) launched: Vec<(u32, Instant)>,
    /// What was active at the last press on a window button.
    pub(super) press: Option<PressSample<WindowHandle>>,
    /// The check on pinned clicks whose switch showed nothing (`click_net`).
    pub(super) net: ClickNet<WindowHandle>,
    /// A middle or right press on a window button, until its release.
    pub(super) other_press: Option<(WindowHandle, WindowButtonHit, MouseButton)>,
    /// A right press away from a bar's window buttons, and its menu, until its release.
    pub(super) menu_press: Option<(WindowHandle, super::bar_other_buttons::RightMenu)>,
    /// The bar's own undo history: pins, apart from Start's.
    pub(super) bar_history: History<Phrase>,
    /// The installed apps as the window list finds them, rebuilt with each
    /// new list of apps.
    pub(super) lookup: AppLookup,
    /// The trailing wait for title changes is running.
    pub(super) label_timer_armed: bool,
    /// Where a drag from another app rests, by bar.
    pub(super) drag_dwell: Option<(WindowHandle, DwellSpot)>,
    /// Store frames whose app was not known yet: the try they are on, and
    /// when the next is due (`None` while one is out).
    pub(super) facts_retries: Vec<(FactsWanted, u8, Option<Instant>)>,
}

impl AppState {
    /// Start following windows: the watch, then a first reconcile.
    pub(super) fn start_window_tracking(&mut self) {
        self.window_watch = Some(WindowWatch::start(self.host.handle()));
        self.reconcile_windows();
    }

    /// Explorer restarted: register the shell hook again and reconcile.
    pub(super) fn renew_window_tracking(&mut self) {
        if let Some(watch) = &mut self.window_watch {
            watch.renew();
        }
        self.reconcile_windows();
    }

    /// Read every window afresh into the model.
    pub(super) fn reconcile_windows(&mut self) {
        let readings = enumerate_windows();
        let wanted = self
            .windows
            .model
            .reconcile(readings, &mut |process_id| process_facts(process_id));
        self.request_window_facts(wanted);
        self.refresh_window_lists();
    }

    /// Windows changed: read each marked one again.
    pub(super) fn on_windows_changed(&mut self) {
        // The window in front may have come to, or left, a fullscreen screen.
        self.follow_fullscreen(BandCause::WindowsChanged);
        self.ring_saw_foreground();
        // Explorer's hidden taskbar may have taken the keyboard (a Win+T or
        // Win+B that stayed Windows'): give it back (WK-6).
        self.give_back_hidden_taskbar_focus();
        let changes = take_window_changes();
        self.arm_fullscreen_settle_for(&changes.marks, changes.overflowed, !changes.foreground.is_empty());
        if changes.overflowed {
            self.reconcile_windows();
            return;
        }
        let mut lists = ListChanges::default();
        let mut wanted = Vec::new();
        let mut uncloaked = Vec::new();
        let serial_before = self.windows.model.last_serial();
        self.ghosts_saw_marks(&changes.marks);
        for (bits, change) in changes.marks {
            // Always read again, whatever the marks say: a window hidden and
            // shown in one batch carries both marks and is still there.
            match read_window(bits) {
                Some(reading) => {
                    let process_id = reading.window.process_id();
                    let title_only = is_title_only_change(&self.windows.model, &reading);
                    uncloaked.extend(is_uncloaking(&self.windows.model, &reading).then_some(bits));
                    let (shown_changed, asked) = self
                        .windows
                        .model
                        .take_reading(reading, &mut |process_id| process_facts(process_id));
                    lists.read(title_only, shown_changed);
                    wanted.extend(asked);
                    if change.contains(WindowChange::REDRAWN)
                        || change.contains(WindowChange::CLOAKED)
                    {
                        wanted.extend(self.windows.model.unresolved_frame(bits));
                    }
                    if change.contains(WindowChange::REDRAWN) {
                        // An Explorer window's title follows its folder; any window's icon may change.
                        wanted.extend(self.windows.model.explorer_facts(bits));
                        note_redraw(self.shows_window_icon(bits), &mut self.windows.model, &mut lists, bits);
                    }
                    if change.contains(WindowChange::MOVE_SIZE_STARTED) {
                        self.note_moved_by_hand(bits);
                        self.windows.moving.retain(|(moving, _)| *moving != bits);
                        self.windows.moving.push((bits, Instant::now()));
                    }
                    if change.contains(WindowChange::MOVE_SIZE_ENDED) {
                        self.windows.moving.retain(|(moving, _)| *moving != bits);
                    }
                    self.windows.follow.saw(bits, Some(process_id), change, false);
                }
                None => {
                    self.windows.moving.retain(|(moving, _)| *moving != bits);
                    lists.note(self.windows.model.remove(bits));
                    // A window with no button (an owned prompt) still has a
                    // process; one that names no window is gone.
                    let process_id = window_process(bits);
                    let seen = if process_id.is_some() {
                        change
                    } else {
                        WindowChange::DESTROYED
                    };
                    let hidden = process_id.is_some() && window_hidden_bits(bits);
                    // A window that left the list but still has a process and
                    // is not visible was hidden (a close to the tray).
                    self.windows.follow.saw(bits, process_id, seen, hidden);
                }
            }
            if change.contains(WindowChange::FLASHED) {
                self.note_flash(bits);
                let fresh = self.windows.model.flashed(bits);
                if fresh {
                    self.note_wanted(bits);
                }
                lists.note(fresh);
            }
        }
        for (old, new) in changes.replacements {
            self.windows.model.replaced(old, new);
            lists.note(true);
        }
        if !changes.foreground.is_empty() {
            self.follow_input_language();
            // An unfocused preview hears no key: Alt+Tab shows as this.
            self.end_peek();
        }
        let came_forward = foreign_foreground(changes.foreground, is_hexway_window);
        for bits in &came_forward {
            self.windows.model.came_forward_owned(*bits, owner_window);
            lists.note(true);
        }
        self.note_foreground_for_hives(&came_forward);
        self.click_check_saw_foreground(&came_forward);
        self.ask_new_windows_for_badges(serial_before, &uncloaked);
        let launched_window = wanted.iter().any(|wanted| {
            let launched = &self.windows.launched;
            launched.iter().any(|(process_id, _)| *process_id == wanted.window.process_id())
        });
        if launched_window {
            self.windows.starting.clear();
            self.windows.launched.clear();
            lists.note(true);
        }
        self.request_window_facts(wanted);
        self.check_window_wait(&came_forward);
        self.check_watches();
        match lists.repaint() {
            Repaint::Now => self.refresh_window_lists(),
            Repaint::Trailing if !self.windows.label_timer_armed => {
                let armed = self
                    .host
                    .handle()
                    .start_interval_timer(LABEL_TIMER, LABEL_DELAY);
                self.windows.label_timer_armed = armed.is_ok();
                if armed.is_err() {
                    self.refresh_window_lists();
                }
            }
            Repaint::Trailing | Repaint::Nothing => {}
        }
    }

    /// The trailing wait for title changes ended.
    pub(super) fn on_label_timer(&mut self) {
        self.host.handle().stop_timer(LABEL_TIMER);
        self.windows.label_timer_armed = false;
        self.refresh_window_lists();
    }

    /// A launch started a process: its first window ends the starting state.
    pub(super) fn note_launched_process(&mut self, process_id: Option<u32>) {
        self.windows
            .launched
            .retain(|(_, at)| at.elapsed() < PENDING_WAIT);
        if let Some(process_id) = process_id {
            self.windows.launched.push((process_id, Instant::now()));
        }
    }
}
