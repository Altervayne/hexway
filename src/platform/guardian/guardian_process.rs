//! The guardian from the side of the Hexway it watches: started from this
//! same program file, inheriting stderr and the environment, and counted as
//! started only once its host exists, which it creates after it took its
//! mutex and opened this process; a thread then waits on its end and wakes
//! the UI thread with a scalar signal. Dropping it stops that thread and
//! never ends the guardian. The bounded waits on the UI thread answer what
//! is sent to it meanwhile, as the take's own waits do.

// -- Std Imports --
use std::os::windows::io::AsRawHandle;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{Sender, channel};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::System::Threading::{INFINITE, WaitForMultipleObjects, WaitForSingleObject};

// -- Crate Imports --
use super::guardian_host::post_released;
use crate::platform::bounded_join::{WATCH_STOP_LIMIT, finish_watch_by};
use crate::platform::program_identity::GUARDIAN;
use crate::platform::sent_rest::rest_answering_sent;
use crate::platform::single_instance::hosts_of;
use crate::platform::system_event::SystemEvent;
use crate::platform::worker_wakeup::WorkerPoster;

/// How long a start waits for the guardian's host.
const START_LIMIT: Duration = Duration::from_secs(3);
/// How often a bounded wait looks again.
const LOOK_EVERY: Duration = Duration::from_millis(10);

/// Why no guardian watches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardianFailure {
    /// The program file or the process could not be started.
    NotStarted,
    /// It ended before its host showed it watches: another guardian watches
    /// this Hexway, or this Hexway could not be opened.
    Ended,
    /// No host within the wait; the process is ended.
    NoHost,
    /// No thread to watch its end; the process is ended.
    NoWatch,
}

/// A started guardian, its host, and the watch on its end.
pub struct GuardianProcess {
    /// `None` once let go while the watch still waits on its handle.
    child: Option<Child>,
    /// The host's raw bits, which a post turns back into a window.
    host: isize,
    /// Dropped to end the sentinel, whose exit stops the watcher.
    stop_sender: Option<Sender<()>>,
    watcher: Option<JoinHandle<()>>,
    /// Joined after the watcher, which waits on its handle.
    sentinel: Option<JoinHandle<()>>,
}

impl GuardianProcess {
    /// Start this program with `arguments` as a guardian, wait for its host,
    /// then watch its end, which signals `SystemEvent::GuardianEnded`
    /// through `poster`.
    pub fn start(arguments: &[String], poster: WorkerPoster) -> Result<GuardianProcess, GuardianFailure> {
        let program = std::env::current_exe().map_err(|_| GuardianFailure::NotStarted)?;
        let mut child = Command::new(program)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(|_| GuardianFailure::NotStarted)?;
        let host = match await_host(&mut child) {
            Ok(host) => host,
            Err(failure) => {
                let _ = child.kill();
                return Err(failure);
            }
        };
        let (stop_sender, stop_receiver) = channel::<()>();
        let sentinel = thread::Builder::new().name("guardian-watch-stop".to_owned()).spawn(move || {
            // Returns once the sender drops; nothing is ever sent.
            let _ = stop_receiver.recv();
        });
        let Ok(sentinel) = sentinel else {
            let _ = child.kill();
            return Err(GuardianFailure::NoWatch);
        };
        // Both handles cross as integer bits: a handle is not `Send`, and the
        // bits stay valid while `child` and `sentinel` are held here.
        let (child_bits, stop_bits) = (child.as_raw_handle() as isize, sentinel.as_raw_handle() as isize);
        let watcher = thread::Builder::new().name("guardian-watch".to_owned()).spawn(move || {
            let handles = [HANDLE(child_bits as *mut core::ffi::c_void), HANDLE(stop_bits as *mut core::ffi::c_void)];
            // SAFETY: both handles stay open for the wait: the guardian's
            // until this watch is joined or let go, the sentinel's until it
            // is joined after this thread.
            if unsafe { WaitForMultipleObjects(&handles, false, INFINITE) } == WAIT_OBJECT_0 {
                let _ = poster.post_signal(SystemEvent::GuardianEnded);
            }
        });
        let Ok(watcher) = watcher else {
            let _ = child.kill();
            drop(stop_sender);
            let _ = sentinel.join();
            return Err(GuardianFailure::NoWatch);
        };
        Ok(GuardianProcess {
            child: Some(child),
            host,
            stop_sender: Some(stop_sender),
            watcher: Some(watcher),
            sentinel: Some(sentinel),
        })
    }

    /// Tell the guardian the taskbar was given back. Returns whether it was
    /// posted.
    pub fn post_released(&self) -> bool {
        post_released(self.host)
    }

    /// Whether the guardian has ended.
    pub fn has_ended(&self) -> bool {
        self.child.as_ref().is_none_or(|child| {
            // SAFETY: a process handle `child` holds open; a zero wait only
            // reads whether it ended.
            let woken = unsafe { WaitForSingleObject(HANDLE(child.as_raw_handle()), 0) };
            woken == WAIT_OBJECT_0
        })
    }

    /// Whether the guardian ends within `limit`.
    pub fn ended_within(&self, limit: Duration) -> bool {
        let deadline = Instant::now() + limit;
        loop {
            if self.has_ended() {
                return true;
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            rest_answering_sent(left.min(LOOK_EVERY));
        }
    }

    /// The guardian's process id, for the trace.
    pub fn process_id(&self) -> u32 {
        self.child.as_ref().map_or(0, Child::id)
    }
}

impl Drop for GuardianProcess {
    fn drop(&mut self) {
        drop(self.stop_sender.take());
        if !finish_watch_by("guardian", &mut self.watcher, &mut self.sentinel, Instant::now() + WATCH_STOP_LIMIT) {
            // The watch still waits on the guardian's handle: it stays open.
            std::mem::forget(self.child.take());
        }
    }
}

/// Wait, bounded, for the host of the guardian `child` to exist. Returns its
/// raw bits.
fn await_host(child: &mut Child) -> Result<isize, GuardianFailure> {
    let deadline = Instant::now() + START_LIMIT;
    loop {
        if let Some((host, _)) = hosts_of(&GUARDIAN).into_iter().find(|(_, process_id)| *process_id == child.id()) {
            return Ok(host.0 as isize);
        }
        if !matches!(child.try_wait(), Ok(None)) {
            return Err(GuardianFailure::Ended);
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(GuardianFailure::NoHost);
        }
        rest_answering_sent(left.min(LOOK_EVERY));
    }
}
