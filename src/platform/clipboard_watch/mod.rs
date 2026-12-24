//! Watching the clipboard on a thread of its own: each change Windows
//! reports is judged (`rules`, over `markers` and `owner`), read when the
//! rules allow it (`read`) and left in a bounded queue (`queue`) for the UI
//! thread, which a posted signal wakes. A copy the rules leave out is decided
//! on before any of its content is read, and leaves nothing behind.
//! `ClipboardWatch` is the running watch, taken by `start`, which waits for
//! nothing, and ended by `let_go`, which waits for nothing either, or by a
//! drop. Reading a format its program renders late waits on that program for
//! as long as Windows does, some 30 seconds when it hangs, and keeps the
//! clipboard from every other program meanwhile. `read` avoids most of that
//! wait and cannot exclude it, so the drop waits 2 s at most and then lets the
//! thread end on its own.

// Submodules.
#[cfg(test)]
mod fake_clipboard;
mod last_copy;
#[cfg(test)]
mod late_render_tests;
#[cfg(test)]
mod loop_script;
mod markers;
mod owner;
#[cfg(test)]
mod private_station;
mod queue;
mod read;
mod recheck;
mod rules;
mod source;
#[cfg(test)]
mod station_programs;
#[cfg(test)]
mod stop_tests;
mod watch_loop;
#[cfg(test)]
mod watch_loop_tests;
mod watch_thread;
#[cfg(test)]
mod windows_tests;

pub use queue::Captures;
pub use read::{Capture, CapturedFormat};
pub use rules::WatchRules;
pub use source::ClipboardFormat;

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::io;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

// -- Crate Imports --
use super::SystemEvent;
use super::bounded_join::join_by;
use super::reserved_messages::CLIPBOARD_ORDER_MESSAGE;
use super::worker_wakeup::WorkerPoster;
use queue::CaptureQueue;

const THREAD_NAME: &str = "clipboard";
/// How long a drop waits for the thread.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// Why the clipboard is not watched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchRefused {
    /// The thread did not start.
    ThreadFailed,
    /// Windows refused, with its error code.
    WindowsFailed(u32),
}

impl Display for WatchRefused {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            WatchRefused::ThreadFailed => formatter.write_str("the clipboard thread did not start"),
            WatchRefused::WindowsFailed(code) => write!(formatter, "Windows refused to report the clipboard (error 0x{code:08X})"),
        }
    }
}

/// What the watch is asked to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchOrder {
    /// Read the clipboard if it changed since the watch last looked: a
    /// change made while the PC slept.
    Look,
}

/// What the owner of the watch and its thread share.
#[derive(Default)]
struct Shared {
    /// Swapped whole on a change, so the thread holds the lock for a moment
    /// only.
    rules: RwLock<Arc<WatchRules>>,
    orders: Mutex<Vec<WatchOrder>>,
    queue: Mutex<CaptureQueue>,
    stopping: AtomicBool,
    /// New rules took captures out of the queue, which may be rendered again.
    cleared: AtomicBool,
    /// The bits of the thread's window, zero until it listens.
    window: AtomicIsize,
    /// Windows refused the thread what it listens with.
    failed: AtomicBool,
}

impl Shared {
    fn with_rules(rules: WatchRules) -> Arc<Shared> {
        Arc::new(Shared { rules: RwLock::new(Arc::new(rules)), ..Shared::default() })
    }

    /// The rules in force; none when they cannot be read, and then nothing is
    /// recorded.
    fn rules(&self) -> Option<Arc<WatchRules>> {
        self.rules.read().ok().map(|rules| Arc::clone(&rules))
    }

    fn stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// The oldest order not carried out yet.
    fn take_order(&self) -> Option<WatchOrder> {
        let mut orders = self.orders.lock().ok()?;
        (!orders.is_empty()).then(|| orders.remove(0))
    }
}

/// The clipboard, watched.
pub struct ClipboardWatch {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<()>>,
}

impl ClipboardWatch {
    /// Watch the clipboard under `rules`, signalling `event` to `poster`'s
    /// window after each capture left in the queue. Returns before the thread
    /// listens: what the clipboard holds by then is not read, and a thread
    /// Windows refuses says so and leaves `has_failed` set.
    pub fn start(rules: WatchRules, poster: WorkerPoster, event: SystemEvent) -> Result<ClipboardWatch, WatchRefused> {
        ClipboardWatch::on_thread(rules, move |shared| {
            let wake = || {
                let _ = poster.post_signal(event);
            };
            watch_thread::run_clipboard_thread(&shared, &wake);
        })
        .map_err(|_| WatchRefused::ThreadFailed)
    }

    /// A watch whose thread runs `body`.
    fn on_thread(rules: WatchRules, body: impl FnOnce(Arc<Shared>) + Send + 'static) -> io::Result<ClipboardWatch> {
        let shared = Shared::with_rules(rules);
        let thread_shared = Arc::clone(&shared);
        let thread = thread::Builder::new().name(THREAD_NAME.to_owned()).spawn(move || body(thread_shared))?;
        Ok(ClipboardWatch { shared, thread: Some(thread) })
    }

    /// Whether the thread found it cannot listen.
    pub fn has_failed(&self) -> bool {
        self.shared.failed.load(Ordering::SeqCst)
    }

    /// End the watch without waiting for its thread. The captures waiting are
    /// gone when this returns, and a copy being read is dropped: nothing of
    /// this watch is delivered after.
    pub fn let_go(mut self) {
        self.set_rules(WatchRules { paused: true, ..WatchRules::default() });
        self.signal_stop();
        self.thread = None;
    }

    /// Follow `rules` from now on: the captures waiting that they leave out
    /// are gone when this returns, and a copy being read is judged by them.
    pub fn set_rules(&self, rules: WatchRules) {
        let rules = Arc::new(rules);
        let now = Arc::clone(&rules);
        let previous = self.shared.rules.write().map(|mut held| std::mem::replace(&mut *held, now));
        // Freed outside the lock.
        drop(previous);
        // After the rules: a capture handed over in between was judged by the
        // old ones and is in the queue by now.
        if let Ok(mut queue) = self.shared.queue.lock() {
            if queue.keep_within(&rules) || rules.paused {
                self.shared.cleared.store(true, Ordering::SeqCst);
            }
        }
    }

    /// Leave `order` for the thread and wake it. An order still waiting is
    /// not left twice.
    pub fn order(&self, order: WatchOrder) {
        if let Ok(mut orders) = self.shared.orders.lock() {
            if !orders.contains(&order) {
                orders.push(order);
            }
        }
        self.wake_thread();
    }

    /// The captures waiting, oldest first, and how many copies were lost
    /// since the last take.
    pub fn take_captures(&self) -> Captures {
        self.shared.queue.lock().map(|mut queue| queue.take()).unwrap_or_default()
    }

    /// Ask the thread to end, without waiting.
    pub fn signal_stop(&self) {
        self.shared.stopping.store(true, Ordering::SeqCst);
        self.wake_thread();
    }

    /// Wait for the thread until `deadline`. Returns whether it was joined;
    /// one still held by another program is let go.
    pub fn finish_by(&mut self, deadline: Instant) -> bool {
        let Some(thread) = self.thread.take() else {
            return false;
        };
        let joined = join_by(thread, deadline).is_ok();
        if !joined {
            eprintln!("hexway: the clipboard thread did not stop in time; it is left to end on its own");
        }
        joined
    }

    fn wake_thread(&self) {
        let bits = self.shared.window.load(Ordering::SeqCst);
        if bits == 0 {
            return;
        }
        let window = HWND(bits as *mut core::ffi::c_void);
        // SAFETY: only enqueues to the watch's window, by value; a window
        // gone fails the post.
        unsafe {
            let _ = PostMessageW(Some(window), CLIPBOARD_ORDER_MESSAGE, WPARAM(0), LPARAM(0));
        }
    }
}

impl Drop for ClipboardWatch {
    fn drop(&mut self) {
        self.signal_stop();
        self.finish_by(Instant::now() + STOP_WAIT);
    }
}
