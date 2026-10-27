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
use super::surface_exit::{ClosePlan, ReturnTarget, SurfaceId, close_plan};
use super::timers::START_DEADLINE_TIMER;
use crate::app::settings_writer::WriterCommand;
use crate::config::OpenTabs;
use crate::platform::{WindowHandle, foreground_covers_any_screen, forget_hotkey_chord};
use crate::render::Presence;
use crate::ui::StartAction;
use crate::ui::motion::PANEL;

/// A step of Start's exit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ExitStep {
    Begin,
    /// Opened again mid-exit.
    Reverse,
    /// Hidden, at the exit's end or at once.
    Finish,
}

/// Start's window as a step of its exit leaves it: leaving, letting clicks
/// through, taking activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct StartExitFlags {
    pub(super) closing: bool,
    pub(super) click_through: bool,
    pub(super) activatable: bool,
}

impl StartExitFlags {
    /// Dead to input from the exit's first frame; live again on a reopen,
    /// and ready to open once hidden.
    pub(super) fn after(step: ExitStep) -> StartExitFlags {
        let leaving = step == ExitStep::Begin;
        StartExitFlags { closing: leaving, click_through: leaving, activatable: !leaving }
    }
}

/// Whether a key or a click on Start's window is Start's: only while it
/// shows and is not leaving.
pub(super) fn start_takes_input(visible: bool, closing: bool) -> bool {
    visible && !closing
}

/// Where the foreground goes as Start closes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum StartClose {
    /// Back to the window Start opened over: Esc, the hotkey, a bar press.
    GiveBack,
    /// To what the close opens: a run, a launch, another of Hexway's windows.
    HandOver,
}

impl AppState {
    /// Close Start with its exit, the focus going as `close` says.
    pub(super) fn close_start(&mut self, close: StartClose) {
        if !self.start.visible || self.start.closing || self.runs.dialog_open.get() {
            return;
        }
        let target = match (close, self.start.return_to) {
            (StartClose::HandOver, _) => ReturnTarget::HandedOver,
            (StartClose::GiveBack, Some(_)) => ReturnTarget::Window,
            (StartClose::GiveBack, None) => ReturnTarget::Nowhere,
        };
        match close_plan(self.motion_scale, self.start.handle.is_foreground(), target) {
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
    }

    /// Set Start's window as `step` of its exit leaves it; its activation
    /// only when it `activates`.
    pub(super) fn step_start_exit(&mut self, step: ExitStep, activates: bool) {
        let flags = StartExitFlags::after(step);
        self.start.closing = flags.closing;
        self.start.handle.set_click_through(flags.click_through);
        if activates {
            self.start.handle.set_activatable(flags.activatable);
        }
    }

    /// Start lost the foreground to another app: it leaves with its exit, or
    /// at once when what came forward fills its screen.
    pub(super) fn on_start_lost_foreground(&mut self) {
        match foreground_covers_any_screen() {
            true => self.hide_start_now(),
            false => self.close_start(StartClose::GiveBack),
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
            .and_then(|()| instance.surface.commit());
        if let Err(error) = hidden {
            self.note_render_failure("Start hide failed", &error);
        }
        self.start.visible = false;
        if let Some(window) = self.start.opened_from.take() {
            self.mark_start_open_on(window, false);
        }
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ExitStep, StartExitFlags, start_takes_input};

    #[test]
    fn start_is_dead_to_input_only_while_it_leaves_and_live_again_on_a_reopen_or_once_hidden() {
        let live = StartExitFlags { closing: false, click_through: false, activatable: true };
        let leaving = StartExitFlags { closing: true, click_through: true, activatable: false };
        for (steps, flags) in [
            (vec![ExitStep::Begin], leaving),
            (vec![ExitStep::Begin, ExitStep::Reverse], live),
            (vec![ExitStep::Begin, ExitStep::Reverse, ExitStep::Begin], leaving),
            (vec![ExitStep::Begin, ExitStep::Finish], live),
            (vec![ExitStep::Finish], live),
        ] {
            let last = steps.last().copied().map(StartExitFlags::after);
            assert_eq!(last, Some(flags), "{steps:?}");
            let shown = steps.last() != Some(&ExitStep::Finish);
            assert_eq!(start_takes_input(shown, flags.closing), shown && !flags.closing, "{steps:?}");
        }
        assert!(start_takes_input(true, false), "open: keys and clicks are Start's");
        assert!(!start_takes_input(true, true), "leaving: dropped");
        assert!(!start_takes_input(false, false), "hidden: dropped");
    }
}
