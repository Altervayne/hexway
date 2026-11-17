//! Watching Windows' Print Screen option on a thread of its own: one change
//! notification on `HKCU\Control Panel\Keyboard`, signalling an event waited
//! on together with a stop handle. The key is armed again before the callback
//! hears of a change, so a write while the value is read fires once more
//! rather than being lost. The key holds other keyboard values too, so a
//! change may leave the option as it was; the caller reads it again. A key
//! that will not arm is said once and the watch ends. Idle costs one blocked
//! thread; the stop is a sentinel thread's handle, as the consent watch's is.

// -- Std Imports --
use std::io;
use std::os::windows::io::AsRawHandle;
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::Instant;

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_THREAD_AGNOSTIC, RegNotifyChangeKeyValue,
};
use windows::Win32::System::Threading::{CreateEventW, INFINITE, WaitForMultipleObjects};

// -- Crate Imports --
use super::bounded_join::{WATCH_STOP_LIMIT, finish_watch_by};
use super::consent::OpenKey;
use super::print_screen::KEYBOARD_KEY;

/// What one wait of the watch returned.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Woken {
    Changed,
    /// The stop, or a failed wait.
    Stopped,
}

/// What the watch loop needs of the key.
trait OptionWait {
    fn wait(&mut self) -> Woken;
    /// Arm the key's notification again. Returns whether it is armed.
    fn rearm(&mut self) -> bool;
}

/// The watch's loop until the stop: each change re-arms the key, then
/// `on_change` hears of it. A key that will not arm again ends the loop,
/// after `on_change` has heard of the change that fired.
fn watch_option(key: &mut dyn OptionWait, on_change: &mut dyn FnMut()) {
    loop {
        match key.wait() {
            Woken::Changed => {
                let armed = key.rearm();
                on_change();
                if !armed {
                    eprintln!("hexway: Windows' Print Screen option is no longer followed; it is read again with Settings");
                    return;
                }
            }
            Woken::Stopped => return,
        }
    }
}

/// The key, its event and the stop, on the watch thread.
struct KeyboardKey {
    key: Option<OpenKey>,
    event: HANDLE,
    stop: HANDLE,
}

impl KeyboardKey {
    /// Open and arm the key, or `None` when it cannot be watched.
    fn open(stop: HANDLE) -> Option<KeyboardKey> {
        let path: Vec<u16> = KEYBOARD_KEY.encode_utf16().chain(std::iter::once(0)).collect();
        let key = OpenKey::open(HKEY_CURRENT_USER, &path)?;
        // SAFETY: creates an auto-reset event this value owns and closes.
        let event = unsafe { CreateEventW(None, false, false, None) }.ok()?;
        let mut watched = KeyboardKey { key: Some(key), event, stop };
        watched.rearm().then_some(watched)
    }
}

impl OptionWait for KeyboardKey {
    fn wait(&mut self) -> Woken {
        let handles = [self.event, self.stop];
        // SAFETY: both handles stay open for the wait: the event until this
        // value drops, the stop until its sentinel is joined after this thread.
        let woken = unsafe { WaitForMultipleObjects(&handles, false, INFINITE) };
        if woken == WAIT_OBJECT_0 { Woken::Changed } else { Woken::Stopped }
    }

    fn rearm(&mut self) -> bool {
        let Some(key) = &self.key else {
            return false;
        };
        let filter = REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC;
        // SAFETY: an open key and an event this value keeps open; the
        // notification is asynchronous and only signals the event.
        unsafe { RegNotifyChangeKeyValue(key.0, false, filter, Some(self.event), true) == ERROR_SUCCESS }
    }
}

impl Drop for KeyboardKey {
    fn drop(&mut self) {
        // The key closes first, which ends its notification.
        self.key = None;
        // SAFETY: closes the event this value created, once.
        unsafe {
            let _ = CloseHandle(self.event);
        }
    }
}

/// A running watch of Windows' Print Screen option. Dropping it stops the
/// watch and joins both of its threads.
pub struct PrintScreenWatch {
    stop_sender: Option<Sender<()>>,
    watcher: Option<JoinHandle<()>>,
    sentinel: Option<JoinHandle<()>>,
}

impl PrintScreenWatch {
    /// Watch the option, calling `on_change` on the watch thread after each
    /// change to its key.
    pub fn spawn(mut on_change: impl FnMut() + Send + 'static) -> io::Result<PrintScreenWatch> {
        let (stop_sender, stop_receiver) = channel::<()>();
        let sentinel = thread::Builder::new().name("print-screen-watch-stop".to_owned()).spawn(move || {
            // Returns once the sender drops; nothing is ever sent.
            let _ = stop_receiver.recv();
        })?;
        // The raw handle crosses as integer bits: it stays valid while
        // `sentinel` is held here.
        let stop_bits = sentinel.as_raw_handle() as isize;
        let watcher = thread::Builder::new().name("print-screen-watch".to_owned()).spawn(move || {
            match KeyboardKey::open(HANDLE(stop_bits as *mut core::ffi::c_void)) {
                Some(mut key) => watch_option(&mut key, &mut on_change),
                None => eprintln!("hexway: Windows' Print Screen option cannot be followed; it is read again with Settings"),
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
        Ok(PrintScreenWatch { stop_sender: Some(stop_sender), watcher: Some(watcher), sentinel: Some(sentinel) })
    }
}

impl PrintScreenWatch {
    /// Stop the watch, without waiting: ending the sentinel signals its
    /// handle, which wakes the watcher.
    pub fn signal_stop(&mut self) {
        drop(self.stop_sender.take());
    }

    /// Wait for both threads until `deadline`. Returns whether both were
    /// joined.
    pub fn finish_by(&mut self, deadline: Instant) -> bool {
        finish_watch_by("Print Screen option", &mut self.watcher, &mut self.sentinel, deadline)
    }
}

impl Drop for PrintScreenWatch {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + WATCH_STOP_LIMIT);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{OptionWait, Woken, watch_option};

    /// Plays a script of wakes; arming fails once `arms_left` runs out.
    struct Script {
        wakes: Vec<Woken>,
        arms_left: usize,
        calls: Vec<&'static str>,
    }

    impl OptionWait for Script {
        fn wait(&mut self) -> Woken {
            self.calls.push("wait");
            if self.wakes.is_empty() { Woken::Stopped } else { self.wakes.remove(0) }
        }

        fn rearm(&mut self) -> bool {
            self.calls.push("rearm");
            self.arms_left = self.arms_left.saturating_sub(1);
            self.arms_left > 0
        }
    }

    fn run(script: &mut Script) -> usize {
        let mut heard = 0;
        watch_option(script, &mut || heard += 1);
        heard
    }

    #[test]
    fn each_change_is_armed_again_before_it_is_heard_and_the_stop_ends_the_watch() {
        let mut script = Script { wakes: vec![Woken::Changed, Woken::Changed], arms_left: usize::MAX, calls: Vec::new() };
        assert_eq!(run(&mut script), 2);
        assert_eq!(script.calls, ["wait", "rearm", "wait", "rearm", "wait"]);
    }

    #[test]
    fn a_key_that_will_not_arm_again_is_heard_once_more_and_the_watch_ends() {
        let mut script = Script { wakes: vec![Woken::Changed, Woken::Changed], arms_left: 1, calls: Vec::new() };
        assert_eq!(run(&mut script), 1, "the change that fired is still heard");
        assert_eq!(script.calls, ["wait", "rearm"], "nothing waits after");
    }

    #[test]
    fn a_stop_before_any_change_hears_nothing() {
        let mut script = Script { wakes: vec![Woken::Stopped, Woken::Changed], arms_left: usize::MAX, calls: Vec::new() };
        assert_eq!(run(&mut script), 0);
        assert_eq!(script.calls, ["wait"]);
    }
}
