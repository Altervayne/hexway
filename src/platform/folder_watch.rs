//! Watching one folder for file changes on a thread of its own. The thread waits
//! on the folder's change notification and on a stop handle together, so it
//! costs nothing while nothing changes. A change is debounced: editors save in
//! steps, so the callback runs once after the folder has been quiet for a
//! moment. It also runs once as soon as the watch is armed, so a change made
//! before then is not missed. The stop needs no event object: a sentinel thread blocks on a
//! channel and exits when its sender drops, and its thread handle, signalled on
//! exit, is the stop the watcher waits on.

// -- Std Imports --
use std::ffi::OsStr;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::AsRawHandle;
use std::path::Path;
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::Storage::FileSystem::{
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FindCloseChangeNotification, FindFirstChangeNotificationW, FindNextChangeNotification,
};
use windows::Win32::System::Threading::{INFINITE, WaitForMultipleObjects};
use windows::core::PCWSTR;

// -- Crate Imports --
use super::bounded_join::{WATCH_STOP_LIMIT, finish_watch_by};

/// How long the folder must stay quiet after a change before the callback runs.
pub(in crate::platform) const SETTLE_DELAY_MILLISECONDS: u32 = 250;

// ##################
// # Folder watcher #
// ##################

/// What a watch is for, as its error-stream lines name it: the settings
/// folder by its path, a calendar file's folder never by its path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchPurpose {
    Settings,
    CalendarFolder,
    /// The folder of the Windows taskbar's restore record.
    RestoreRecord,
}

/// What a watch wakes for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchedChanges {
    /// Files written, created, renamed, or deleted in the folder.
    Files,
    /// Folders created, renamed, or deleted in the folder.
    Folders,
}

/// A running watch of one folder, not its subfolders. Dropping it stops the
/// watch and joins both of its threads, waiting a moment at most.
pub struct FolderWatcher {
    /// Dropped to end the sentinel, whose exit stops the watcher.
    stop_sender: Option<Sender<()>>,
    watcher: Option<JoinHandle<()>>,
    /// Joined only after the watcher, so its handle, which the watcher waits on,
    /// stays open until the watcher has left its wait.
    sentinel: Option<JoinHandle<()>>,
}

impl FolderWatcher {
    /// Watch `folder` for `changes`, calling `on_change` on the watch thread once
    /// the watch is armed and then once per settled burst of changes. A folder
    /// that cannot be watched, or a watch that fails later (the folder deleted,
    /// a share gone), ends the watch with one `hexway:` line and a call to
    /// `on_end`, so the owner can decide whether to watch again. A watch
    /// stopped by its owner never calls `on_end`. `purpose` names the watch in
    /// that line, so a folder the person keeps private is never printed.
    pub fn spawn(
        folder: &Path,
        changes: WatchedChanges,
        purpose: WatchPurpose,
        mut on_change: impl FnMut() + Send + 'static,
        on_end: impl FnOnce() + Send + 'static,
    ) -> io::Result<FolderWatcher> {
        let (stop_sender, stop_receiver) = channel::<()>();
        let sentinel = thread::Builder::new()
            .name("folder-watch-stop".to_owned())
            .spawn(move || {
                // Returns once the sender drops; nothing is ever sent.
                let _ = stop_receiver.recv();
            })?;
        // The raw handle crosses as integer bits: a handle is not `Send`, and the
        // bits stay valid while `sentinel` is held here.
        let stop_bits = sentinel.as_raw_handle() as isize;
        let folder_wide = wide_path(folder.as_os_str());
        let described = match purpose {
            WatchPurpose::Settings => format!("{} for settings changes", folder.display()),
            WatchPurpose::CalendarFolder => "a calendar file's folder".to_owned(),
            WatchPurpose::RestoreRecord => "the folder of the note about Windows' taskbar".to_owned(),
        };

        let watcher = thread::Builder::new()
            .name("folder-watch".to_owned())
            .spawn(move || {
                let stop = HANDLE(stop_bits as *mut core::ffi::c_void);
                let ended =
                    watch_until_stopped(&folder_wide, &described, changes, stop, &mut on_change);
                if ended {
                    on_end();
                }
            });
        let watcher = match watcher {
            Ok(watcher) => watcher,
            Err(error) => {
                drop(stop_sender);
                let _ = sentinel.join();
                return Err(error);
            }
        };
        Ok(FolderWatcher {
            stop_sender: Some(stop_sender),
            watcher: Some(watcher),
            sentinel: Some(sentinel),
        })
    }
}

impl FolderWatcher {
    /// Stop the watch, without waiting: ending the sentinel signals its
    /// handle, which wakes the watcher.
    pub fn signal_stop(&mut self) {
        drop(self.stop_sender.take());
    }

    /// Wait for both threads until `deadline`; a watcher stuck in the file
    /// system is left to the process exit. Returns whether both were joined.
    pub fn finish_by(&mut self, deadline: Instant) -> bool {
        finish_watch_by("folder", &mut self.watcher, &mut self.sentinel, deadline)
    }
}

impl Drop for FolderWatcher {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + WATCH_STOP_LIMIT);
    }
}

/// A path as a NUL-terminated wide string.
fn wide_path(path: &OsStr) -> Vec<u16> {
    path.encode_wide().chain(std::iter::once(0)).collect()
}

/// The watch thread's body: wait for a change or the stop, settle each burst,
/// and close the notification on the way out. Returns whether the watch ended
/// on its own rather than by the stop.
fn watch_until_stopped(
    folder_wide: &[u16],
    described: &str,
    changes: WatchedChanges,
    stop: HANDLE,
    on_change: &mut impl FnMut(),
) -> bool {
    let filter = match changes {
        WatchedChanges::Files => {
            FILE_NOTIFY_CHANGE_LAST_WRITE | FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_SIZE
        }
        WatchedChanges::Folders => FILE_NOTIFY_CHANGE_DIR_NAME,
    };
    // SAFETY: a NUL-terminated wide path that outlives the call.
    let change = match unsafe {
        FindFirstChangeNotificationW(PCWSTR(folder_wide.as_ptr()), false, filter)
    } {
        Ok(change) => change,
        Err(error) => {
            eprintln!("hexway: cannot watch {described} ({error})");
            return true;
        }
    };

    on_change();
    let handles = [change, stop];
    let mut debounce = Debounce::Idle;
    let ended = loop {
        // SAFETY: both handles stay open for the whole loop: the notification
        // until it is closed below, the sentinel's until it is joined after this
        // thread ends.
        let woken =
            unsafe { WaitForMultipleObjects(&handles, false, debounce.wait_milliseconds()) };
        let event = if woken == WAIT_OBJECT_0 {
            // SAFETY: re-arms the notification this thread owns.
            if let Err(error) = unsafe { FindNextChangeNotification(change) } {
                eprintln!("hexway: watching {described} stopped ({error})");
                break true;
            }
            WatchEvent::Changed
        } else if woken == WAIT_TIMEOUT {
            WatchEvent::Quiet
        } else {
            // The stop ends the watch as asked; a failed wait ends it on its own.
            break woken.0 != WAIT_OBJECT_0.0 + 1;
        };
        let (next, fire) = debounce.step(event);
        debounce = next;
        if fire {
            on_change();
        }
    };
    // SAFETY: closes the notification this thread opened, once.
    unsafe {
        let _ = FindCloseChangeNotification(change);
    }
    ended
}

// ############
// # Debounce #
// ############

/// What woke the watch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) enum WatchEvent {
    Changed,
    /// The settle delay passed with no change.
    Quiet,
}

/// Whether a burst of changes is settling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::platform) enum Debounce {
    Idle,
    Settling,
}

impl Debounce {
    /// How long the next wait may last before it counts as quiet.
    pub(in crate::platform) fn wait_milliseconds(self) -> u32 {
        match self {
            Debounce::Idle => INFINITE,
            Debounce::Settling => SETTLE_DELAY_MILLISECONDS,
        }
    }

    /// The next state, and whether the callback runs now.
    pub(in crate::platform) fn step(self, event: WatchEvent) -> (Debounce, bool) {
        match (self, event) {
            (_, WatchEvent::Changed) => (Debounce::Settling, false),
            (Debounce::Settling, WatchEvent::Quiet) => (Debounce::Idle, true),
            (Debounce::Idle, WatchEvent::Quiet) => (Debounce::Idle, false),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Debounce, INFINITE, SETTLE_DELAY_MILLISECONDS, WatchEvent};

    /// The number of callbacks a sequence of wakes produces.
    fn callbacks(events: &[WatchEvent]) -> usize {
        let mut state = Debounce::Idle;
        let mut fired = 0;
        for event in events {
            let (next, fire) = state.step(*event);
            state = next;
            fired += usize::from(fire);
        }
        fired
    }

    #[test]
    fn a_burst_makes_one_call_and_a_quiet_gap_makes_two() {
        use WatchEvent::{Changed, Quiet};
        assert_eq!(callbacks(&[Changed, Changed, Changed, Quiet]), 1);
        assert_eq!(callbacks(&[Changed, Quiet, Changed, Quiet]), 2);
        assert_eq!(callbacks(&[Changed, Changed]), 0);
    }

    #[test]
    fn idle_waits_forever_and_settling_waits_the_delay() {
        assert_eq!(Debounce::Idle.wait_milliseconds(), INFINITE);
        assert_eq!(
            Debounce::Settling.wait_milliseconds(),
            SETTLE_DELAY_MILLISECONDS
        );
    }
}
