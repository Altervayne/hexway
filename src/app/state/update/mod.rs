//! Hexway's own update on this desk: the state the worker feeds and the
//! person acts on (`UpdateState`), and what follows each change of it: the
//! card at the end of the main bar or the line after an update
//! (`card_window`), the window with the notes, About's rows, and the one
//! timer that wakes them. The state is absent until something looks for
//! updates; while it is, nothing of this shows. When the card may show is
//! `gate`'s to say.

// Submodules.
mod card_spot;
mod card_window;
mod gate;
#[cfg(test)]
mod wiring_tests;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::timers::surface_timers::UPDATE_TIMER;
use crate::app::busy_marks::BusyMarks;
use crate::app::update::{download_page, update_source};
use crate::calendar::CivilDate;
use crate::config::UpdateVersion;
use crate::platform::{LaunchRequest, SystemCommand, WindowHandle, current_local_time, double_click_time};
use crate::ui::{UpdateAct, UpdateCommand, UpdateEvent, UpdateState, UpdatesFacts};
use card_window::CardWindow;

/// The update's part of the application state.
#[derive(Default)]
pub(super) struct UpdateSide {
    pub(super) state: Option<UpdateState>,
    window: Option<CardWindow>,
    /// What About was last given.
    told: Option<UpdatesFacts>,
}

impl AppState {
    /// Look after updates of the `running` version from now on; a copy Setup
    /// did not install (`updates_itself` off) is only told of them.
    pub(super) fn begin_updates(&mut self, running: UpdateVersion, updates_itself: bool) {
        self.update.state = Some(UpdateState::new(running, updates_itself));
        self.follow_update();
    }

    /// Take what the worker tells.
    pub(super) fn hear_update(&mut self, event: UpdateEvent) {
        if let Some(state) = self.update.state.as_mut() {
            state.hear(event, Instant::now());
            self.follow_update();
        }
    }

    /// What this Hexway is busy with, looked at on every clock tick: the
    /// update waits for it, and the card comes or goes with the desk.
    pub(super) fn update_ticked(&mut self, marks: &BusyMarks) {
        let wait = gate::wait_for(marks);
        if let Some(state) = self.update.state.as_mut() {
            state.hear(UpdateEvent::Busy(wait), Instant::now());
            self.follow_update();
        }
    }

    /// The person chose `act` in Settings, or under the notes.
    pub(super) fn act_on_update(&mut self, act: UpdateAct) {
        self.mark_busy_for_setup();
        let command = self.update.state.as_mut().and_then(|state| state.act(act, Instant::now()));
        self.after_update_act(act, command);
    }

    /// The person chose `act` on the card, or on the line.
    fn act_on_update_card(&mut self, act: UpdateAct) {
        self.mark_busy_for_setup();
        let double_click = double_click_time();
        let command = self.update.state.as_mut().and_then(|state| state.act_on_card(act, Instant::now(), double_click));
        self.after_update_act(act, command);
    }

    fn after_update_act(&mut self, act: UpdateAct, command: Option<UpdateCommand>) {
        self.follow_update();
        self.note_update_act(act);
        if matches!(act, UpdateAct::Details | UpdateAct::WhatIsNew) {
            self.raise_update_details();
        }
        if let Some(command) = command {
            self.carry_out_update(command);
        }
    }

    /// Carry out what the state asks for.
    fn carry_out_update(&mut self, command: UpdateCommand) {
        match command {
            UpdateCommand::OpenDownloadPage => {
                let Some(page) = update_source().map(download_page) else {
                    return eprintln!("hexway: this copy knows no page to download from");
                };
                self.request_launch(&page, LaunchRequest::open(&page));
            }
            UpdateCommand::ShowEditor => {
                if let Some(editor) = self.snap_editors.unsaved_window() {
                    editor.request_foreground();
                    if editor.is_minimized() {
                        editor.post_system_command(SystemCommand::Restore);
                    }
                }
            }
            UpdateCommand::Check
            | UpdateCommand::Download
            | UpdateCommand::StopDownload
            | UpdateCommand::StartSetup
            | UpdateCommand::Skip(_) => self.ask_update_worker(command),
        }
    }

    /// The update's timer: the countdown's next second, or the end of what
    /// was said long enough.
    pub(super) fn on_update_timer(&mut self) {
        self.host.handle().stop_timer(UPDATE_TIMER);
        // What began since the last tick holds Setup back.
        self.mark_busy_for_setup();
        let pointed = self.update.window.as_ref().is_some_and(CardWindow::hovered);
        let command = self.update.state.as_mut().and_then(|state| state.tick(Instant::now(), pointed));
        self.follow_update();
        if let Some(command) = command {
            self.carry_out_update(command);
        }
    }

    /// Bring everything that shows the update in line with it.
    pub(super) fn follow_update(&mut self) {
        if self.update.state.is_none() {
            return;
        }
        self.follow_update_card();
        self.follow_update_details();
        let facts = self.update_facts();
        if std::mem::replace(&mut self.update.told, facts) != facts {
            self.refresh_settings_window();
        }
        self.arm_update_timer();
    }

    /// What About says of updates; `None` while nothing looks for them.
    pub(super) fn update_facts(&self) -> Option<UpdatesFacts> {
        let state = self.update.state.as_ref()?;
        Some(UpdatesFacts { about: state.about(), today: today()? })
    }

    fn arm_update_timer(&mut self) {
        let host = self.host.handle();
        let Some(wait) = self.update.state.as_ref().and_then(|state| state.next_wake(Instant::now())) else {
            return host.stop_timer(UPDATE_TIMER);
        };
        if host.start_interval_timer(UPDATE_TIMER, wait.max(Duration::from_millis(1))).is_err() {
            eprintln!("hexway: the update's card has no timer, so it does not count");
        }
    }

    /// Whether `window` is the card's or the line's.
    fn owns_update_card(&self, window: WindowHandle) -> bool {
        self.update.window.as_ref().is_some_and(|card| card.handle == window)
    }
}

/// The day it is here.
fn today() -> Option<CivilDate> {
    let now = current_local_time();
    CivilDate::new(i32::from(now.year), now.month, now.day)
}
