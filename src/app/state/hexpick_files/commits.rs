//! Changes to a side file made in the settings window, each part routed to the file its keys are in (`side_commit`):
//! each a step of that file's own history, applied live to the store the
//! screen tools read, saved by that file's writer, and followed by a new
//! look at the hotkeys, so a shortcut edited here registers at once. A change
//! to the same row within a moment joins the step before it. A save that
//! cannot be made says so; the change still holds until Hexway ends.

// -- Std Imports --
use std::sync::mpsc::Sender;
use std::time::SystemTime;

// -- Crate Imports --
use super::SettingsFile;
use super::side_commit::SidePart;
use super::sides::{SIDES, lost_header_words, not_saved_words, settings_file_of, unreadable_words};
use crate::app::session_end::SessionEndWork;
use crate::app::settings_writer::{FLUSH_TIMEOUT, WriterCommand, flush_writer};
use crate::app::state::AppState;
use crate::config::{HexpickRefused, RulerCopy, SaveSnapshot, StoreOperation, operations_by_file};
use crate::platform::{SystemEvent, set_session_end_action};
use crate::ui::copy::Phrase;
use crate::ui::{ScreenToolsFacts, StepRow};
use crate::ui::settings_copy as copy;

/// When the writer of `file` saves what it holds as the session ends.
fn session_end_work(file: SettingsFile) -> SessionEndWork {
    match file {
        SettingsFile::Hexspan => SessionEndWork::SaveHexspan,
        SettingsFile::Hexsnap => SessionEndWork::SaveHexsnap,
        SettingsFile::Hexboard => SessionEndWork::SaveHexboard,
        SettingsFile::Hexway | SettingsFile::Hexpick => SessionEndWork::SaveHexpick,
    }
}

impl AppState {
    /// What the modules' pages and the colour history window show.
    pub(in crate::app::state) fn screen_tools_facts(&self) -> ScreenToolsFacts {
        let side = &self.settings_app.hexpick;
        let history = side.colours.colours().to_vec();
        ScreenToolsFacts {
            settings: self.hexpick_settings(),
            history,
            favourites: side.favourites(),
            snap: self.snap_facts(),
            board: self.board_facts(),
        }
    }

    /// Commit a change named `label` to the side files its keys are in, one
    /// step in each, joining the step before it when the `coalesce` row
    /// changed a moment ago. Returns the newest step's serial, or `None` when
    /// it was refused or changed nothing.
    pub(in crate::app::state) fn commit_hexpick_change(
        &mut self,
        label: Phrase,
        operations: Vec<StoreOperation>,
        coalesce: Option<StepRow>,
    ) -> Option<u64> {
        self.settings_app.drop_status_actions();
        let parts = operations_by_file(operations);
        // A file that did not decode, or had lost its header, may have been
        // mended by hand since.
        for file in parts.iter().map(|(file, _)| settings_file_of(*file)) {
            let side = self.settings_app.side(file);
            if side.and_then(|side| side.session.as_ref()).is_some_and(|session| session.is_unreadable() || session.lost_header()) {
                self.refresh_side_from_disk(file);
            }
        }
        let notify = self.side_writer_notify();
        let mut recorded = None;
        for part in self.settings_app.commit_parts(&label, parts, coalesce, &notify) {
            recorded = part.recorded.or(recorded);
            self.say_side_part(part);
        }
        self.follow_hexpick_change();
        recorded
    }

    /// Send `snapshot` to the side `file`'s writer, started with the first
    /// one; say when the file may not be saved.
    pub(in crate::app::state) fn hand_to_side_writer(
        &mut self,
        file: SettingsFile,
        snapshot: Option<SaveSnapshot>,
        refused: Option<HexpickRefused>,
    ) {
        let copy_failed = self.settings_app.settle_ruler_copy(file, SystemTime::now());
        let notify = self.side_writer_notify();
        let started = match (&copy_failed, snapshot) {
            (None, Some(snapshot)) => self.settings_app.side_mut(file).and_then(|side| side.hand_to_writer(snapshot, notify)),
            _ => None,
        };
        self.say_side_part(SidePart { file, recorded: None, refused: None, not_saved: refused, copy_failed, started });
    }

    /// What a side file's writer announces each save through: a signal to
    /// the UI thread.
    fn side_writer_notify(&self) -> impl Fn() + Clone + Send + 'static {
        let poster = self.host.handle().worker_poster();
        move || {
            if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                eprintln!("hexway: a screen tool's settings writer could not be heard: {error}");
            }
        }
    }

    /// Say what one part of a change came to, and have a writer it started
    /// save what it holds as the session ends.
    fn say_side_part(&mut self, part: SidePart) {
        if let Some(commands) = part.started {
            save_at_session_end(part.file, commands);
        }
        let name = self.settings_app.side(part.file).map_or("", |side| side.file.reported);
        if let Some(refused) = part.refused {
            let line = Phrase::new(copy::NOT_CHANGED).with_phrase("reason", copy::edit_refusal_reason(&refused));
            self.announce_in_settings(line, None);
        } else if let Some(failed) = part.copy_failed {
            eprintln!("hexway: {name} is not saved until the ruler's keys are copied into it; the change holds until Hexway ends");
            // The copy reads Hexpick's file into Hexspan's: the line names
            // the file that failed.
            let unreadable = matches!(failed, RulerCopy::Unreadable(_));
            let words = if unreadable { unreadable_words(SettingsFile::Hexpick) } else { not_saved_words(part.file) };
            self.announce_in_settings(Phrase::new(words), None);
        } else if let Some(refused) = part.not_saved {
            eprintln!("hexway: {name} is not saved ({refused}); the change holds until Hexway ends");
            let lost = matches!(refused, HexpickRefused::MissingHeader);
            let words = if lost { lost_header_words(part.file) } else { not_saved_words(part.file) };
            self.announce_in_settings(Phrase::new(words), None);
        }
    }

    /// The store changed: the screen tools follow it, a changed hotkey
    /// registers, and the settings window shows it.
    pub(in crate::app::state) fn follow_hexpick_change(&mut self) {
        self.apply_hexpick_settings();
        self.refresh_snap_start();
        // Use Print Screen, flipped or undone, takes or lets go of the key now.
        self.sync_print_screen_key();
        self.sync_hexboard();
        self.refresh_settings_window();
    }

    /// A hand edit of a side file made while Hexway runs, or one the other
    /// program saved, is read again before a screen tool opens.
    pub(in crate::app::state) fn refresh_hexpick_from_disk(&mut self) {
        for file in SIDES {
            self.refresh_side_from_disk(file);
        }
        self.reread_hexboard_pause();
    }

    /// `refresh_hexpick_from_disk` for the side `file`. Returns whether its
    /// store holds what the file says now.
    pub(in crate::app::state) fn refresh_side_from_disk(&mut self, file: SettingsFile) -> bool {
        let Some(side) = self.settings_app.side_mut(file) else {
            return false;
        };
        let Some(disk) = side.read_again() else {
            return false;
        };
        let holds = side.makes_sense();
        // A reload only changes the store here; the tools read it next.
        self.take_disk_change(file, Some(disk));
        holds
    }
}

/// Windows may end the process soon after the session ends: what the
/// writer of `file` holds is saved then, bounded in time.
fn save_at_session_end(file: SettingsFile, commands: Sender<WriterCommand>) {
    set_session_end_action(session_end_work(file).rank(), move || {
        flush_writer(&commands, FLUSH_TIMEOUT);
    });
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::session_end_work;

    /// Every way a side file's change lands (a commit, an Undo or Redo, a
    /// save that finds the file changed) ends in `follow_hexpick_change`, and
    /// that registers or lets go of Print Screen.
    #[test]
    fn every_change_of_a_side_file_ends_by_syncing_the_print_screen_key() {
        let source = include_str!("commits.rs");
        let start = source.find("fn follow_hexpick_change(").expect("defined");
        let body = &source[start..start + source[start..].find("\n    }\n").expect("closed")];
        assert!(body.contains("self.sync_print_screen_key();"), "{body}");
        for (file, needed) in [(include_str!("commits.rs"), "self.follow_hexpick_change();"), (include_str!("walk.rs"), "self.follow_hexpick_change();"), (include_str!("outcomes.rs"), "self.follow_hexpick_change();")] {
            assert!(file.contains(needed));
        }
    }
    use crate::app::session_end::SessionEndWork;
    use crate::app::state::hexpick_files::SettingsFile;

    #[test]
    fn each_side_file_s_writer_saves_at_the_session_s_end_in_its_own_slot() {
        assert_eq!(session_end_work(SettingsFile::Hexpick), SessionEndWork::SaveHexpick);
        assert_eq!(session_end_work(SettingsFile::Hexspan), SessionEndWork::SaveHexspan);
        assert_eq!(session_end_work(SettingsFile::Hexsnap), SessionEndWork::SaveHexsnap);
        assert_eq!(session_end_work(SettingsFile::Hexboard), SessionEndWork::SaveHexboard);
        assert_ne!(SessionEndWork::SaveHexpick.rank(), SessionEndWork::SaveHexspan.rank());
        assert_ne!(SessionEndWork::SaveHexsnap.rank(), SessionEndWork::SaveHexspan.rank());
    }
}
