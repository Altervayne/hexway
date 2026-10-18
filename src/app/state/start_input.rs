//! Start's input and what its outcomes do: platform keys and pointer events
//! translated into Start's vocabulary, folded in, and the outcome acted on: a
//! repaint, the next wake, a run, an edit to commit, a step to walk. After
//! each one the drag window follows the lifted tile and the icons the view
//! wants are asked for. Clipboard work and results from the workers arrive
//! here too.

// -- Crate Imports --
use super::AppState;
use super::routines::run::UNUSABLE_STEP;
use crate::app::input_words::{start_key_event, start_pointer_event};
use crate::platform::{KeyEvent, MouseEvent, PathPresence, paste_text};
use crate::ui::{StartAction, StartOutcome, TileStatus};

impl AppState {
    /// A key reached Start.
    pub(super) fn on_start_key(&mut self, event: KeyEvent) {
        let Some(event) = start_key_event(event) else {
            return;
        };
        let outcome = self.start.start.on_key(event);
        self.act_on_start_outcome(outcome);
    }

    /// A pointer event reached Start.
    pub(super) fn on_start_mouse_input(&mut self, event: MouseEvent) {
        let event = start_pointer_event(event, |position| self.start.surface.to_bar_local(position));
        let outcome = self.start.start.on_pointer(event);
        self.act_on_start_outcome(outcome);
    }

    /// Repaint, rearm, and run what an outcome asks.
    pub(super) fn act_on_start_outcome(&mut self, outcome: StartOutcome) {
        if outcome.redraw {
            self.start.handle.invalidate_all();
        }
        self.arm_start_deadline(outcome.deadline);
        match outcome.action {
            StartAction::None => {}
            StartAction::Close => self.close_start(true),
            StartAction::Run(run) => self.run_or_ask(run),
            StartAction::Asked { ask, answer } => self.on_ask_answered(ask, answer),
            StartAction::AskCancelled(run) => self.ask_cancelled(&run),
            StartAction::PickPicture => self.pick_picture(),
            StartAction::HiveIcon { hive, icon } => self.set_hive_icon(&hive, icon),
            StartAction::Paste => self.paste_into_start(),
            StartAction::CannotRun(label) => {
                eprintln!("hexway: {label} did not run: {UNUSABLE_STEP}");
            }
            StartAction::Edit(edit) => self.commit_layout_edit(edit),
            StartAction::Undo => self.walk_start_history(true),
            StartAction::Redo => self.walk_start_history(false),
            StartAction::RetrySave => self.retry_start_save(),
            StartAction::LockLayout(locked) => self.lock_start_layout(locked),
            StartAction::Quickbar(change) => self.change_quickbar(change),
            StartAction::PinPath { kind, page } => {
                self.pick_path_for(super::setup::PathUse::Tile { page }, kind);
            }
            StartAction::Create { what, page } => self.create_from_start(what, page),
            StartAction::AccountName(alias) => self.set_account_name(alias),
            StartAction::AccountPicture { picture, picked } => self.set_account_picture(picture, picked),
            StartAction::AccountPicker(event) => self.on_account_picker(event),
        }
        self.sync_drag_window();
        self.request_wanted_icons();
    }

    /// Read the clipboard outside the handler (its owner may be asked to render
    /// it), then hand the text to Start through the work-results signal.
    fn paste_into_start(&mut self) {
        let owner = self.start.handle;
        let slot = std::rc::Rc::clone(&self.pasted_text);
        let poster = self.host.handle().worker_poster();
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Some(text) = paste_text(owner) {
                *slot.borrow_mut() = Some(text);
                let _ = poster.post_signal(crate::platform::SystemEvent::WorkResultsReady);
            }
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the clipboard could not be read: {error}");
        }
    }

    /// Take everything the workers and the clipboard left for the UI thread.
    pub(super) fn drain_work_results(&mut self) {
        self.drain_launcher_outcomes();
        self.drain_app_lists();
        self.drain_icons();
        self.drain_picked();
        self.drain_picked_path();
        self.drain_setup_io();
        self.drain_window_facts();
        self.drain_arranger();
        self.drain_agenda();
        let pasted = self.pasted_text.borrow_mut().take();
        if let Some(text) = pasted {
            if self.start.visible && !self.start.closing {
                let outcome = self.start.start.paste(&text);
                self.act_on_start_outcome(outcome);
            }
        }
    }

    /// Mark the path tiles whose target is gone.
    pub(super) fn apply_path_probes(&mut self, results: Vec<(String, PathPresence)>) {
        let statuses = results
            .into_iter()
            .filter_map(|(path, presence)| match presence {
                PathPresence::Missing => Some((path, TileStatus::Missing)),
                PathPresence::DriveUnavailable => Some((path, TileStatus::DriveUnavailable)),
                PathPresence::Present | PathPresence::Unknown => None,
            })
            .collect();
        if self.start.start.set_statuses(statuses) && self.start.visible {
            self.start.handle.invalidate_all();
        }
    }

    /// Start asked to be woken, and the moment came.
    pub(super) fn on_start_deadline(&mut self) {
        if !self.start.visible {
            return;
        }
        let outcome = self.start.start.on_deadline();
        self.start.handle.invalidate_all();
        self.act_on_start_outcome(outcome);
    }
}
