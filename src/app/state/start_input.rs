//! Start's input and what its outcomes do: platform keys and pointer events
//! translated into Start's vocabulary, folded in, and the outcome acted on: a
//! repaint, the next wake, a run, an edit to commit, a step to walk. After
//! each one the drag window follows the lifted tile and the icons the view
//! wants are asked for. Results from the workers arrive here too, and the
//! clipboard work of Start's, the settings window's and the window list
//! surface's fields: opening the clipboard can send messages to the program
//! that owns it, so copying and reading run outside every handler, and what
//! a paste read comes back through the work-results signal to the surface
//! that asked, if still open.

// -- Crate Imports --
use super::AppState;
use super::routines::run::UNUSABLE_STEP;
use super::start_close::StartClose;
use crate::app::input_words::{start_key_event, start_pointer_event};
use crate::platform::{
    KeyEvent, MouseEvent, PathPresence, SystemEvent, WindowHandle, copy_text, paste_text,
};
use crate::ui::{RecordOpen, RecordRequest, StartAction, StartOutcome, TileStatus};

/// The surface a paste was read for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum PasteTarget {
    Start,
    Settings,
    /// The window list surface's name field.
    Flyout,
}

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
            StartAction::Close => self.close_start(StartClose::GiveBack),
            StartAction::Run(run) => self.run_or_ask(run),
            StartAction::Asked { ask, answer } => self.on_ask_answered(ask, answer),
            StartAction::AskCancelled(run) => self.ask_cancelled(&run),
            StartAction::PickPicture => self.pick_picture(),
            StartAction::HiveIcon { hive, icon } => self.set_hive_icon(&hive, icon),
            StartAction::Paste => self.paste_from_clipboard(self.start.handle, PasteTarget::Start),
            StartAction::CopyText(text) => self.copy_to_clipboard(self.start.handle, text),
            StartAction::CannotRun(label) => eprintln!("hexway: {label} did not run: {UNUSABLE_STEP}"),
            StartAction::Edit(edit) => self.commit_layout_edit(edit),
            StartAction::UpdateTile { record } => self.update_tile(&record),
            StartAction::Undo => self.walk_start_history(true),
            StartAction::Redo => self.walk_start_history(false),
            StartAction::RetrySave => self.retry_start_save(),
            StartAction::LockLayout(locked) => self.lock_start_layout(locked),
            StartAction::Side(change) => self.change_side(change),
            StartAction::SidePanel(action) => self.on_side_action(action),
            StartAction::PinPath { kind, page } => {
                self.pick_path_for(super::setup::PathUse::Tile { page }, kind);
            }
            StartAction::Create { what, page } => self.create_from_start(what, page, false),
            StartAction::AccountName(alias) => self.set_account_name(alias),
            StartAction::AccountPicture { picture, picked } => self.set_account_picture(picture, picked),
            StartAction::AccountPicker(event) => self.on_account_picker(event),
            StartAction::EditRecord(target) => {
                let request = RecordRequest::of(RecordOpen::Record(target.to_text()));
                self.open_record_window(request, super::settings_lifecycle::SettingsOpening::Requested);
            }
            StartAction::StopRoutine => self.answer_run(crate::ui::RunChipAction::Stop),
            StartAction::RenameRecord { target, item, name } => self.rename_record(&target, item, &name),
            StartAction::Jump(ask) => self.on_start_jump_ask(ask),
        }
        self.sync_drag_window();
        self.request_wanted_icons();
    }

    /// Take everything the workers and the clipboard left for the UI thread.
    pub(super) fn drain_work_results(&mut self) {
        // A quit asked while a dialog's own loop ran is asked again once that
        // loop has ended, and nothing the dialog picked is used; a recording
        // finishing its file is heard until it is done.
        if self.runs.quit_asked {
            return self.exit_after_recordings();
        }
        self.drain_launcher_outcomes();
        self.drain_app_lists();
        self.drain_icons();
        self.drain_picked();
        self.drain_picked_path();
        self.drain_setup_workers();
        self.drain_screen_grabs();
        self.drain_window_facts();
        self.drain_jump_lists();
        self.drain_arranger();
        self.drain_agenda();
        self.deliver_pasted_text();
    }

    /// Put `text` on the clipboard, owned by `owner`, outside the handler.
    pub(super) fn copy_to_clipboard(&self, owner: WindowHandle, text: String) {
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Err(error) = copy_text(owner, &text) {
                eprintln!("hexway: the text could not be copied: {error}");
            }
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the text could not be copied: {error}");
        }
    }

    /// Read the clipboard outside the handler for `target`'s field.
    pub(super) fn paste_from_clipboard(&mut self, owner: WindowHandle, target: PasteTarget) {
        let slot = std::rc::Rc::clone(&self.pasted_text);
        let poster = self.host.handle().worker_poster();
        let scheduled = self.host.handle().run_outside_handler(move || {
            if let Some(text) = paste_text(owner) {
                *slot.borrow_mut() = Some((target, text));
                let _ = poster.post_signal(SystemEvent::WorkResultsReady);
            }
        });
        if let Err(error) = scheduled {
            eprintln!("hexway: the clipboard could not be read: {error}");
        }
    }

    /// Hand what a paste read to the surface it was for, if still open.
    fn deliver_pasted_text(&mut self) {
        let pasted = self.pasted_text.borrow_mut().take();
        match pasted {
            Some((PasteTarget::Start, text)) if self.start.visible && !self.start.closing => {
                let outcome = self.start.start.paste(&text);
                self.act_on_start_outcome(outcome);
            }
            Some((PasteTarget::Settings, text)) => self.with_settings_view(|view| view.paste(&text)),
            Some((PasteTarget::Flyout, text)) if self.flyout.visible => {
                if let Some(outcome) = self.flyout.flyout.as_mut().map(|flyout| flyout.paste(&text)) {
                    self.act_on_flyout_outcome(outcome);
                }
            }
            _ => {}
        }
    }

    /// Take what a probe found, over what earlier ones found of the same
    /// paths: mark the path tiles whose target is gone, and the paths that
    /// are folders.
    pub(super) fn apply_path_probes(&mut self, results: Vec<(String, PathPresence)>) {
        merge_probes(&mut self.start.probed, results);
        let statuses = self
            .start
            .probed
            .iter()
            .filter_map(|(path, presence)| match presence {
                PathPresence::Missing => Some((path.clone(), TileStatus::Missing)),
                PathPresence::DriveUnavailable => Some((path.clone(), TileStatus::DriveUnavailable)),
                PathPresence::Present | PathPresence::Folder | PathPresence::Unknown => None,
            })
            .collect();
        let marked = self.start.start.set_statuses(statuses);
        if (self.start.start.set_folders(probed_folders(&self.start.probed)) || marked) && self.start.visible {
            self.start.handle.invalidate_all();
        }
    }

    /// Probe what Start opens at an open: every path, forgetting what
    /// earlier probes found of paths it no longer opens.
    pub(super) fn probe_start_paths(&mut self) {
        let paths = self.start.start.paths_to_probe();
        self.start.probed.retain(|(known, _)| paths.contains(known));
        self.request_probe(paths);
    }

    /// After an edit, probe only the quick commands' paths no probe has
    /// answered yet: the ones the edit added, one file query each, so a
    /// launch queued behind them waits no longer than at an open.
    pub(super) fn probe_new_command_paths(&self) {
        self.request_probe(unprobed(self.start.start.command_paths(), &self.start.probed));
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

/// The paths of `probed` found to be folders.
pub(super) fn probed_folders(probed: &[(String, PathPresence)]) -> Vec<String> {
    probed.iter().filter(|(_, presence)| *presence == PathPresence::Folder).map(|(path, _)| path.clone()).collect()
}

/// `results` over what `probed` held of the same paths; the rest kept.
fn merge_probes(probed: &mut Vec<(String, PathPresence)>, results: Vec<(String, PathPresence)>) {
    for (path, presence) in results {
        match probed.iter_mut().find(|(known, _)| *known == path) {
            Some(known) => known.1 = presence,
            None => probed.push((path, presence)),
        }
    }
}

/// Of `paths`, those no probe has answered yet.
fn unprobed(paths: Vec<String>, probed: &[(String, PathPresence)]) -> Vec<String> {
    paths.into_iter().filter(|path| !probed.iter().any(|(known, _)| known == path)).collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{merge_probes, probed_folders, unprobed};
    use crate::platform::PathPresence;

    #[test]
    fn a_probe_after_an_edit_asks_only_new_paths_and_keeps_what_earlier_ones_found() {
        let mut probed = vec![
            (r"C:\Tools\tool.exe".to_owned(), PathPresence::Missing),
            (r"F:\Projects".to_owned(), PathPresence::Folder),
        ];
        let paths = vec![r"F:\Projects".to_owned(), r"F:\Archive".to_owned()];
        assert_eq!(unprobed(paths, &probed), [r"F:\Archive"], "only the path the edit added");
        merge_probes(&mut probed, vec![(r"F:\Archive".to_owned(), PathPresence::Folder)]);
        assert_eq!(probed[0], (r"C:\Tools\tool.exe".to_owned(), PathPresence::Missing), "a tile's status stays");
        assert_eq!(probed_folders(&probed), [r"F:\Projects", r"F:\Archive"]);
        merge_probes(&mut probed, vec![(r"F:\Projects".to_owned(), PathPresence::Missing)]);
        assert_eq!(probed_folders(&probed), [r"F:\Archive"], "a later answer replaces an earlier one");
        assert_eq!(probed.len(), 3);
    }
}
