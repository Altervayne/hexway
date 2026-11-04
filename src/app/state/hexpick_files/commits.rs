//! Changes to Hexpick's `settings.ini` made in the settings window: each a
//! step of Hexpick's own history, applied live to the store the screen tools
//! read, saved by Hexpick's writer, and followed by a new look at the
//! hotkeys, so a shortcut edited here registers at once. A change to the
//! same row within a moment joins the step before it. A save that cannot be
//! made says so; the change still holds until Hexway ends.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsFile;
use crate::app::hexpick_writer::HexpickWriter;
use crate::app::session_end::SessionEndWork;
use crate::app::settings_writer::{FLUSH_TIMEOUT, flush_writer};
use crate::app::state::AppState;
use crate::app::state::settings_window::{LastStep, joins};
use crate::config::{
    Amended, HexpickRefused, HexpickSettings, SaveSnapshot, Step, StoreOperation, read_settings_bytes,
};
use crate::platform::{SystemEvent, set_session_end_action};
use crate::ui::copy::Phrase;
use crate::ui::{ScreenToolsFacts, StepRow};
use crate::ui::settings_copy as copy;

impl AppState {
    /// Read Hexpick's `settings.ini`, once, as the app starts.
    pub(in crate::app::state) fn load_hexpick_session(&mut self) {
        self.settings_app.hexpick.load();
    }

    /// Every setting of Hexpick's file as the store holds them now.
    pub(in crate::app::state) fn hexpick_settings(&self) -> HexpickSettings {
        self.settings_app.hexpick.settings()
    }

    /// What the Screen tools page and the colour history window show.
    pub(in crate::app::state) fn screen_tools_facts(&self) -> ScreenToolsFacts {
        let side = &self.settings_app.hexpick;
        ScreenToolsFacts { settings: side.settings(), history: side.colours.colours().to_vec(), favourites: side.favourites() }
    }

    /// Commit a change named `label` to Hexpick's file as one step, joining
    /// the step before it when the `coalesce` row changed a moment ago.
    /// Returns the step's serial, or `None` when it was refused or changed
    /// nothing.
    pub(in crate::app::state) fn commit_hexpick_change(
        &mut self,
        label: Phrase,
        operations: Vec<StoreOperation>,
        coalesce: Option<StepRow>,
    ) -> Option<u64> {
        let now = Instant::now();
        self.settings_app.drop_status_actions();
        // A file that did not decode may have been mended by hand since.
        if self.settings_app.hexpick.session.as_ref().is_some_and(|session| session.is_unreadable()) {
            self.refresh_hexpick_from_disk();
        }
        let side = &mut self.settings_app.hexpick;
        let joined = coalesce.and_then(|row| joins(side.last_step.as_ref(), row, now, side.history.newest_serial()));
        let committed = side.session.as_mut()?.commit(&operations);
        let committed = match committed {
            Ok(committed) => committed,
            Err(refused) => {
                let line = Phrase::new(copy::NOT_CHANGED)
                    .with_phrase("reason", copy::edit_refusal_reason(&refused));
                self.announce_in_settings(line, None);
                return None;
            }
        };
        let side = &mut self.settings_app.hexpick;
        let step = Step { label, changes: committed.changes };
        let mut recorded = None;
        if !step.changes.is_empty() {
            match joined {
                Some(serial) => match side.history.amend_newest(serial, step) {
                    Amended::Kept(serial) => recorded = Some(serial),
                    Amended::TooLarge | Amended::Emptied => side.order.taken_off(SettingsFile::Hexpick),
                    Amended::NotNewest => {}
                },
                None => {
                    recorded = side.history.record(step);
                    if let (Some(_), Some(id)) = (recorded, side.history.newest_undo_id()) {
                        side.order.recorded(SettingsFile::Hexpick, id);
                    }
                }
            }
            side.last_step = recorded.zip(coalesce).map(|(serial, row)| LastStep { row, at: now, serial });
        }
        self.hand_to_hexpick_writer(committed.snapshot, committed.refused);
        self.follow_hexpick_change();
        recorded
    }

    /// Send `snapshot` to the writer, started with the first one; say when
    /// the file may not be saved.
    pub(in crate::app::state) fn hand_to_hexpick_writer(
        &mut self,
        snapshot: Option<SaveSnapshot>,
        refused: Option<HexpickRefused>,
    ) {
        if let Some(refused) = refused {
            eprintln!("hexway: Hexpick's settings.ini is not saved ({refused}); the change holds until Hexway ends");
            self.announce_in_settings(Phrase::new(copy::SCREEN_TOOLS_NOT_SAVED), None);
        }
        let Some(snapshot) = snapshot else {
            return;
        };
        if self.settings_app.hexpick.writer.is_none() {
            let paths = self.settings_app.hexpick.paths.clone().filter(|paths| paths.backup_directory.is_some());
            let Some(paths) = paths else {
                eprintln!("hexway: Hexpick's settings.ini has nowhere to be saved");
                return;
            };
            let poster = self.host.handle().worker_poster();
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: the Hexpick settings writer could not be heard: {error}");
                }
            };
            let outcomes = self.settings_app.hexpick.outcome_queue();
            match HexpickWriter::spawn(paths, outcomes, notify) {
                Ok(writer) => {
                    // Windows may end the process soon after the session ends:
                    // what the debounce holds is saved then, bounded in time.
                    let commands = writer.command_sender();
                    set_session_end_action(SessionEndWork::SaveHexpick.rank(), move || {
                        flush_writer(&commands, FLUSH_TIMEOUT);
                    });
                    self.settings_app.hexpick.writer = Some(writer);
                }
                Err(error) => return eprintln!("hexway: {error}"),
            }
        }
        if let Some(writer) = &self.settings_app.hexpick.writer {
            writer.save(snapshot);
        }
    }

    /// The store changed: the screen tools follow it, a changed hotkey
    /// registers, and the settings window shows it.
    pub(in crate::app::state) fn follow_hexpick_change(&mut self) {
        self.apply_hexpick_settings();
        self.refresh_settings_window();
    }

    /// A hand edit of Hexpick's file made while Hexway runs, or one the
    /// other program saved, is read again before a screen tool opens.
    pub(in crate::app::state) fn refresh_hexpick_from_disk(&mut self) {
        let side = &mut self.settings_app.hexpick;
        let Some(paths) = side.paths.as_ref() else {
            return;
        };
        let Ok(bytes) = read_settings_bytes(&paths.settings_file) else {
            return;
        };
        let Some(session) = side.session.as_mut() else {
            return;
        };
        let disk = session.changed_on_disk(bytes);
        // A reload only changes the store here; the tools read it next.
        self.take_disk_change(Some(disk));
    }
}
