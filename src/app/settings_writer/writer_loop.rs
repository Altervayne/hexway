//! The settings writer's loop: holding the newest snapshot until it is due, a
//! flush asks for it, or the writer stops, merging snapshots so a skipped one
//! never takes its backup with it, and saving once with a few more tries when
//! the save fails on I/O.

// -- Std Imports --
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

// -- Crate Imports --
use super::WriterCommand;
use super::shelf_save::save_last;
use crate::config::{
    KeptContent, SaveFailed, SaveOutcome, SaveSnapshot, SettingsPaths, save_dismissed, save_history_seen, save_modules_fold, save_modules_seen, save_open_tabs,
    save_quiet, save_snapshot, save_trust, save_updates_answered,
};

/// How many times a save is attempted when it fails on I/O, and the pause
/// between attempts.
pub(super) const SAVE_ATTEMPTS: u32 = 3;
pub(super) const SAVE_RETRY_PAUSE: Duration = Duration::from_millis(400);

/// The debounce: quiet time before a save, and the longest a snapshot waits.
pub(in crate::app) const DEBOUNCE: Debounce = Debounce {
    quiet: Duration::from_millis(500),
    cap: Duration::from_secs(2),
};

// ############
// # Debounce #
// ############

/// When a held snapshot is due.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct Debounce {
    pub(super) quiet: Duration,
    pub(super) cap: Duration,
}

impl Debounce {
    /// The save is due `quiet` after the newest snapshot, and never later than
    /// `cap` after the first one the save will carry.
    pub(super) fn deadline(self, first_received: Instant, last_received: Instant) -> Instant {
        (last_received + self.quiet).min(first_received + self.cap)
    }
}

// ###############
// # Writer loop #
// ###############

/// The writer loop: hold the newest snapshot until it is due, a flush asks for
/// it, or the writer stops; a held snapshot is saved before the loop ends.
pub(in crate::app) fn write_until_stopped(
    commands: &Receiver<WriterCommand>,
    debounce: Debounce,
    mut save: impl FnMut(SaveSnapshot),
    keep: impl Fn(&KeptContent),
) {
    let mut held: Option<(SaveSnapshot, Instant, Instant)> = None;
    // The shelf, while a change of it is still to be saved.
    let mut unsaved = None;
    loop {
        let command = match &held {
            None => commands.recv().map_err(|_| RecvTimeoutError::Disconnected),
            Some((_, first, last)) => {
                let due = debounce.deadline(*first, *last);
                commands.recv_timeout(due.saturating_duration_since(Instant::now()))
            }
        };
        match command {
            Ok(WriterCommand::Save(snapshot)) => {
                let now = Instant::now();
                held = Some(match held.take() {
                    Some((older, first, _)) => (merge_snapshots(older, snapshot), first, now),
                    None => (snapshot, now, now),
                });
            }
            Ok(WriterCommand::KeepCopy(kept)) => keep(&kept),
            Ok(WriterCommand::Dismiss(path, notice)) => {
                if let Err(error) = save_dismissed(&path, &notice) {
                    eprintln!("hexway: state.ini was not saved ({error}); the notice may show again");
                }
            }
            Ok(WriterCommand::Quiet(path, record)) => save_quiet(&path, &record).unwrap_or_else(|error| {
                eprintln!("hexway: state.ini was not saved ({error}); Quiet mode and Focus end with this run");
            }),
            Ok(WriterCommand::OpenTabs(path, open)) => save_open_tabs(&path, &open).unwrap_or_else(|error| {
                eprintln!("hexway: state.ini was not saved ({error}); each tab panel shows its first tab next time");
            }),
            Ok(WriterCommand::HistorySeen(path, seen)) => save_history_seen(&path, seen).unwrap_or_else(|error| {
                eprintln!("hexway: state.ini was not saved ({error}); the History dot may light for what you saw");
            }),
            Ok(WriterCommand::ModulesSeen(path, added)) => save_modules_seen(&path, added).unwrap_or_else(|error| {
                eprintln!("hexway: state.ini was not saved ({error}); a shortcut a module took may be said again");
            }),
            Ok(WriterCommand::ModulesFold(path, closed)) => save_modules_fold(&path, closed).unwrap_or_else(|error| {
                eprintln!("hexway: state.ini was not saved ({error}); the modules' list in Settings opens as before next time");
            }),
            Ok(WriterCommand::UpdatesAnswered(path, of)) => save_updates_answered(&path, of).unwrap_or_else(|error| {
                eprintln!("hexway: state.ini was not saved ({error}); Setup's answer on updates is looked at again next time");
            }),
            Ok(WriterCommand::Trust { path, trusted }) => save_trust(&path, &trusted).unwrap_or_else(|error| {
                eprintln!("hexway: trust.ini was not saved ({error}); what you trusted holds until Hexway restarts");
            }),
            Ok(WriterCommand::Shelf(save)) => {
                unsaved = save.run();
            }
            Ok(WriterCommand::FlushNow(reply)) => {
                if let Some((snapshot, _, _)) = held.take() {
                    save(snapshot);
                }
                let _ = reply.send(());
            }
            Err(RecvTimeoutError::Timeout) => {
                if let Some((snapshot, _, _)) = held.take() {
                    save(snapshot);
                }
            }
            Ok(WriterCommand::Stop) | Err(RecvTimeoutError::Disconnected) => {
                if let Some((snapshot, _, _)) = held.take() {
                    save(snapshot);
                }
                if let Some(shelf) = unsaved {
                    save_last(&shelf);
                }
                return;
            }
        }
    }
}

/// The snapshot that replaces `older` in the writer: the newer one, carrying
/// every pinned save point either asked for, so a skipped snapshot never
/// takes its backup with it.
pub(super) fn merge_snapshots(older: SaveSnapshot, mut newer: SaveSnapshot) -> SaveSnapshot {
    for pin in older.pins {
        if !newer.pins.contains(&pin) {
            newer.pins.push(pin);
        }
    }
    newer
}

/// Save once, trying again a few times when the save fails on I/O.
pub(super) fn save_with_retries(
    paths: &SettingsPaths,
    snapshot: &SaveSnapshot,
    first_save_of_session: bool,
) -> SaveOutcome {
    let mut attempt = 1;
    loop {
        let outcome = save_snapshot(paths, snapshot, SystemTime::now(), first_save_of_session);
        let failed_on_io = matches!(outcome, SaveOutcome::Failed(SaveFailed::Io { .. }));
        if !failed_on_io || attempt == SAVE_ATTEMPTS {
            return outcome;
        }
        attempt += 1;
        thread::sleep(SAVE_RETRY_PAUSE);
    }
}
