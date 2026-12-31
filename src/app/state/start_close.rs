//! Closing Start. Every close leaves with the exit (`surface_exit`): the
//! focus goes back first when Start still holds it and gives it back, or
//! stays for what a run or another of Hexway's windows opens; then Start lets
//! clicks through, drops typed keys, and fades back toward its bar while
//! nothing waits on it. It hides at once only where the plan says: animations
//! off, nowhere to give the focus, a fullscreen app forward, a display
//! change, a new scale mid-exit, a lost device, or a session action.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::hive_rebuild_ask::AskEnd;
use super::start_lifecycle::toward_bar;
use super::start_exit_flags::ExitStep;
use super::surface_exit::{ClosePlan, ReturnTarget, SurfaceId, close_plan};
use super::timers::START_DEADLINE_TIMER;
use crate::app::settings_writer::WriterCommand;
use crate::config::OpenTabs;
use crate::platform::{
    BandCause, Foreground, WindowHandle, foreground, foreground_covers_any_screen, forget_hotkey_chord, is_desktop_window,
};
use crate::render::Presence;
use crate::ui::StartAction;
use crate::ui::motion::PANEL;

/// Where the foreground goes as Start closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartClose {
    /// Back to the window Start opened over: a bar or tray press, a chord
    /// panel, Win+number, the foreground lost to another app.
    GiveBack,
    /// Back to the window Start opened over, Start dismissed and nothing else
    /// asked for: Esc, the hotkey or Win again, Alt+F4, and over an app in
    /// exclusive fullscreen a click outside Start onto the desktop.
    Dismiss,
    /// To what the close opens: a run, a launch, another of Hexway's windows.
    HandOver,
}

/// What holds the foreground once Start does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LostTo {
    /// The desktop itself: a click outside Start, over the desktop.
    Desktop,
    /// No window at all.
    Nothing,
    /// An app's window or another of Hexway's: Alt+Tab, a click on it.
    Window,
}

/// How Start closes once it lost the foreground to `lost_to`: a dismissal
/// when it opened over an app in exclusive fullscreen (`over_exclusive`) and
/// the desktop or no window took it, so that app comes back; a give-back
/// otherwise, which leaves the window the person chose in front.
pub(super) fn lost_foreground_close(over_exclusive: bool, lost_to: LostTo) -> StartClose {
    match lost_to {
        LostTo::Desktop | LostTo::Nothing if over_exclusive => StartClose::Dismiss,
        _ => StartClose::GiveBack,
    }
}

/// Whether a close brings back the app in exclusive fullscreen Start opened
/// over (`over_exclusive`), restored when it minimized as Start took the
/// focus: only a dismissal while no other window holds the foreground
/// (`foreground_free`: Start, the desktop or nothing holds it), so an app the
/// person chose since, or anything else the close goes on to, keeps it.
pub(super) fn brings_back(close: StartClose, foreground_free: bool, over_exclusive: bool) -> bool {
    close == StartClose::Dismiss && foreground_free && over_exclusive
}

/// What holds the foreground now, read when Start no longer does.
fn lost_to_now() -> LostTo {
    match foreground() {
        Foreground::Nothing => LostTo::Nothing,
        Foreground::Window(bits) if is_desktop_window(bits) => LostTo::Desktop,
        Foreground::Window(_) | Foreground::Hexway => LostTo::Window,
    }
}

impl AppState {
    /// Close Start with its exit, the focus going as `close` says.
    pub(super) fn close_start(&mut self, close: StartClose) {
        if !self.start.visible || self.start.closing || self.runs.dialog_open.get() {
            return;
        }
        let target = match (close, self.start.return_to) {
            (StartClose::HandOver, _) => ReturnTarget::HandedOver,
            (StartClose::GiveBack | StartClose::Dismiss, Some(_)) => ReturnTarget::Window,
            (StartClose::GiveBack | StartClose::Dismiss, None) => ReturnTarget::Nowhere,
        };
        let still_foreground = self.start.handle.is_foreground();
        // Read only for a dismissal Start no longer holds the foreground for.
        let foreground_free = still_foreground || (close == StartClose::Dismiss && lost_to_now() != LostTo::Window);
        let exclusive_app = self.start.return_to.filter(|_| brings_back(close, foreground_free, self.start.over_exclusive));
        match close_plan(self.motion_scale, still_foreground, target) {
            ClosePlan::HideNow => self.hide_start_now(),
            ClosePlan::ExitAfterFocus { return_focus } => {
                let return_to = self.start.return_to.filter(|_| return_focus);
                let edge = self.start.opened_from.and_then(|bar| self.bar_edge(bar));
                let leave = Presence::LeaveTo { offset: toward_bar(edge, PANEL.exit_distance()), timing: PANEL.exit };
                if !self.begin_exit(SurfaceId::Start, leave, (true, return_to)) {
                    self.hide_start_now();
                }
            }
        }
        exclusive_app.into_iter().for_each(|window| self.activate_window(window.bits(), None));
    }

    /// Start lost the foreground to another app: it leaves with its exit, or
    /// at once when what came forward fills its screen. Lost to the desktop
    /// or to no window while it shows over an app in exclusive fullscreen,
    /// it is dismissed, and that app comes back.
    pub(super) fn on_start_lost_foreground(&mut self) {
        let close = lost_foreground_close(self.start.over_exclusive, lost_to_now());
        match foreground_covers_any_screen() {
            true if close == StartClose::GiveBack => self.hide_start_now(),
            _ => self.close_start(close),
        }
    }

    /// Hide Start at once, ending any exit under way. Its layers are
    /// released and its next appearance shows nothing until a new frame
    /// commits; it takes clicks and activation again for its next open.
    pub(super) fn hide_start_now(&mut self) {
        // Hiding the Open dialog's owner would strand the dialog.
        if self.runs.dialog_open.get() {
            return;
        }
        let kept = self.start.start.on_hide();
        self.keep_open_tabs();
        forget_hotkey_chord();
        self.exits.cancel(SurfaceId::Start);
        self.host.handle().stop_timer(START_DEADLINE_TIMER);
        self.start.window.hide();
        self.start.shadow_window.hide();
        self.step_start_exit(ExitStep::Finish, true);
        let instance = &mut self.start;
        let hidden = instance
            .surface
            .set_presence(Presence::Hidden, self.motion_scale)
            .and_then(|()| {
                instance
                    .shadow_surface
                    .set_presence(Presence::Hidden, self.motion_scale)
            })
            .and_then(|()| instance.surface.release_layers())
            .and_then(|()| instance.put_glass_away())
            .and_then(|()| instance.surface.commit());
        if let Err(error) = hidden {
            self.note_render_failure("Start hide failed", &error);
        }
        self.start.visible = false;
        // A message moved clear of Start comes back over the dock.
        self.stand_chips();
        self.start.over_exclusive = false;
        if let Some(window) = self.start.opened_from.take() {
            self.mark_start_open_on(window, false);
        }
        // The bar Start kept up over a fullscreen app goes aside again, now
        // and once the foreground has left Start.
        self.follow_fullscreen(BandCause::StartClosed);
        self.arm_fullscreen_settle();
        self.release_pop_holds();
        self.sync_drag_window();
        self.refresh_window_lists();
        self.trim_icons();
        for action in kept {
            match action {
                StartAction::Edit(edit) => self.commit_layout_edit(edit),
                StartAction::AccountName(alias) => self.set_account_name(alias),
                _ => {}
            }
        }
        self.rebuild_ask_ended(AskEnd::Dismissed);
    }

    /// Keep in `state.ini` the tab each panel shows, when it changed since
    /// Start opened.
    fn keep_open_tabs(&mut self) {
        let Some(entries) = self.start.start.open_tabs_changed() else {
            return;
        };
        self.screens.state.open_tabs = OpenTabs { entries };
        match (&self.workers.settings_writer, &self.screens.state_path) {
            (Some(writer), Some(path)) => {
                let open = self.screens.state.open_tabs.clone();
                let _ = writer.command_sender().send(WriterCommand::OpenTabs(path.clone(), open));
            }
            _ => eprintln!("hexway: state.ini is not saved; each tab panel shows its first tab next time"),
        }
    }

    /// Start lost activation, as noted after the fact: it stays only while it is
    /// still in front or one of our bars holds activation, since that bar's
    /// pointer routing hides, toggles, or moves it.
    pub(super) fn on_start_deactivated(&mut self) {
        if self.runs.dialog_open.get() {
            return;
        }
        let bar_in_front = self
            .bars
            .iter()
            .any(|bar_instance| bar_instance.handle.is_foreground());
        if self.start.visible && !self.start.handle.is_foreground() && !bar_in_front {
            self.on_start_lost_foreground();
        }
    }

    /// Wake Start again when it asked to be: an inline confirm arming.
    pub(super) fn arm_start_deadline(&mut self, deadline: Option<Instant>) {
        let host = self.host.handle();
        match deadline {
            Some(at) => {
                let wait = at.saturating_duration_since(Instant::now()) + Duration::from_millis(16);
                if host
                    .start_interval_timer(START_DEADLINE_TIMER, wait)
                    .is_err()
                {
                    eprintln!("hexway: Start could not schedule its next repaint");
                }
            }
            None => host.stop_timer(START_DEADLINE_TIMER),
        }
    }

    /// Show on a bar's Start button whether Start is open from it.
    pub(super) fn mark_start_open_on(&mut self, bar_window: WindowHandle, open: bool) {
        if let Some(bar_instance) = self.bar_for(bar_window) {
            if bar_instance.bar.set_start_open(open) {
                bar_instance.handle.invalidate_all();
            }
        }
    }
}
