//! Closing Start. A close Start asks for (Esc, a run) fades out and hides when
//! the fade ends; losing activation, a press on a bar, or a display change
//! hides it at once, since a fading window over another app would catch its
//! clicks.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::hive_rebuild_ask::AskEnd;
use super::timers::{START_CLOSE_TIMER, START_DEADLINE_TIMER};
use crate::app::settings_writer::WriterCommand;
use crate::config::OpenTabs;
use crate::platform::{WindowHandle, forget_hotkey_chord};
use crate::render::{Easing, MotionScale, Presence, Timing};
use crate::ui::StartAction;

/// The close motion.
const CLOSE_TIMING: Timing = Timing::new(120, Easing::Accelerate);

impl AppState {
    /// Close Start: with the fade when Start itself asked, at once otherwise.
    pub(super) fn close_start(&mut self, fade: bool) {
        if !self.start.visible || self.start.closing || self.runs.dialog_open.get() {
            return;
        }
        let motion = self.motion_scale;
        let instant = motion == MotionScale::Off;
        if !fade || instant {
            self.hide_start_now();
            return;
        }
        let instance = &mut self.start;
        instance.closing = true;
        instance.start.begin_closing();
        let faded = instance
            .surface
            .set_presence(Presence::FadeOut(CLOSE_TIMING), motion)
            .and_then(|()| {
                instance
                    .shadow_surface
                    .set_presence(Presence::FadeOut(CLOSE_TIMING), motion)
            })
            .and_then(|()| instance.surface.commit());
        let armed = self
            .host
            .handle()
            .start_interval_timer(START_CLOSE_TIMER, CLOSE_TIMING.duration);
        if faded.is_err() || armed.is_err() {
            self.hide_start_now();
        }
    }

    /// Hide Start at once. Its layers are released and its next appearance
    /// shows nothing until a new frame commits.
    pub(super) fn hide_start_now(&mut self) {
        // Hiding the Open dialog's owner would strand the dialog.
        if self.runs.dialog_open.get() {
            return;
        }
        let kept = self.start.start.on_hide();
        self.keep_open_tabs();
        forget_hotkey_chord();
        self.host.handle().stop_timer(START_CLOSE_TIMER);
        self.host.handle().stop_timer(START_DEADLINE_TIMER);
        let instance = &mut self.start;
        instance.window.hide();
        instance.shadow_window.hide();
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
        self.start.closing = false;
        if let Some(window) = self.start.opened_from.take() {
            self.mark_start_open_on(window, false);
        }
        self.release_pop_holds();
        self.sync_drag_window();
        self.trim_icons();
        self.refresh_window_lists();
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
            self.hide_start_now();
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
