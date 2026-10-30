//! Holding the tray role: Hexway's own `Shell_TrayWnd` on a thread of its
//! own, every message it receives passed on to Explorer's tray by a second
//! thread, the live icons handed to the UI as whole values. `TrayHost` is the
//! running role, taken by `take` and given back by `give_back` or a drop,
//! its badge book handed over beside the icons through a slot of its own,
//! which waits at most 2 s for both threads and leaves a slower one to end
//! on its own; nothing in the UI ever waits on an app. A tray that starts
//! after the UI stopped waiting for it lets the role go at once. Only `std` types and the tray's own copies of icons cross to
//! the UI. The wire format and every rule are `crate::tray`'s.

// Submodules.
mod badge_events;
mod callbacks;
mod forwarder;
mod promoted_read;
mod shared_section;
mod shell_trace;
mod shell_trays;
mod taskband;
mod taskband_forward;
mod taskband_payloads;
mod trace_lines;
mod trace_sources;
mod tray_events;
mod tray_facts;
mod tray_thread;
mod tray_window;

pub(crate) use badge_events::BadgeSnapshot;
pub(crate) use callbacks::{deliver_tray_gesture, press_thumb_button};

/// The tray's two threads: the one that owns Hexway's tray window, and the
/// one that passes its traffic on to Explorer's. Neither may ever give the
/// Windows taskbar back: the shell would ask Hexway's own tray window, which
/// they hold up, and the answer could not be trusted.
pub(crate) const TRAY_THREAD_NAMES: [&str; 2] = ["tray", "tray-forward"];
pub(in crate::platform) use shell_trace::trace_bar_message;
pub(crate) use shell_trace::{trace_click, trace_jump_list, trace_menu_hold};
pub(in crate::platform) use shell_trace::{
    trace_elevation_probe, trace_foreground_change, trace_window_request, watch_foreground_in_trace,
};
pub(in crate::platform) use shell_trays::{ExplorerTray, broadcast_taskbar_created};
pub(crate) use tray_facts::{TrayIconCopy, resolved_program};

// -- Std Imports --
use std::fmt::{self, Display, Formatter};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

// -- Crate Imports --
use super::reserved_messages::TRAY_ORDER_MESSAGE;
use super::worker_wakeup::WorkerPoster;
use crate::tray::{ForwardQueue, LiveIcon, PromotedEntry, RectBook};
use badge_events::{MOST_ASKS, queue_asks};
use forwarder::{ForwardLane, spawn_forwarder};
use shell_trace::trace_badge;
use trace_lines::asks_dropped_line;

/// How long taking the role waits for the tray window, and how long giving
/// it back waits past the drain for each thread to end.
const READY_WAIT: Duration = Duration::from_secs(2);
/// How long a late tray's answer is still taken after the wait gave up.
const LATE_READY_WAIT: Duration = Duration::from_millis(500);
/// How long stopping the tray may hold the UI thread, both threads together.
const STOP_WAIT: Duration = Duration::from_secs(2);

/// The live tray, as handed to the UI.
#[derive(Clone, Debug, Default)]
pub(crate) struct TraySnapshot {
    /// Whether the tray thread still holds the role: false once it let go,
    /// for whatever reason.
    pub(crate) held: bool,
    pub(crate) icons: Vec<LiveIcon<Arc<TrayIconCopy>>>,
    /// Windows' own list, as read when the role was taken or last asked.
    pub(crate) promoted: Vec<PromotedEntry>,
}

/// What the UI asks of the tray thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TrayOrder {
    /// Remove every icon whose owner is gone.
    Prune,
    /// Energy saver began or ended: animated icons step more slowly.
    SetCalm(bool),
    /// Read Windows' own list again.
    ReadPromoted,
    /// The app changed Explorer's taskbar: look at the tray windows now and
    /// twice more, so Hexway's ends up first.
    LookAgain,
    /// Ask the windows left in `TrayShared::asks` to send their badges again.
    AskBadges,
    /// Give the role back.
    GiveBack,
}

/// Set while a `TrayHost` lives: Hexway's tray window may then be the one
/// `SHAppBarMessage` finds.
static HOST_LIVE: AtomicBool = AtomicBool::new(false);
/// The newest take of the role, counted from one.
static ROLE_EPOCH: AtomicU64 = AtomicU64::new(0);

/// Whether Hexway holds the tray role, so the shell's appbar calls may reach
/// Hexway's own tray window instead of Explorer's.
pub(in crate::platform) fn tray_role_held() -> bool {
    HOST_LIVE.load(Ordering::Relaxed)
}

/// What the UI and the tray thread share.
#[derive(Default)]
pub(crate) struct TrayShared {
    snapshot: Mutex<Option<TraySnapshot>>,
    badges: Mutex<Option<BadgeSnapshot>>,
    /// The take of the role this tray serves.
    role_epoch: u64,
    book: Mutex<RectBook>,
    orders: Mutex<Vec<TrayOrder>>,
    /// The windows just shown that the UI wants asked for their badges.
    asks: Mutex<Vec<isize>>,
    /// The UI stopped waiting for the tray to start: a tray that starts
    /// anyway lets the role go at once.
    abandoned: AtomicBool,
}

impl TrayShared {
    /// Whether the UI stopped waiting for the tray to start.
    pub(super) fn abandoned(&self) -> bool {
        self.abandoned.load(Ordering::Relaxed)
    }
}

/// Taking the role failed.
#[derive(Debug)]
pub(crate) enum TrayError {
    /// The tray window could not be made (a Win32 error code).
    WindowsFailed(u32),
    /// A thread could not start, or the tray window never came.
    ThreadFailed,
}

impl Display for TrayError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            TrayError::WindowsFailed(code) => write!(formatter, "the tray window was not made (win32 error 0x{code:08X})"),
            TrayError::ThreadFailed => formatter.write_str("the tray thread did not start"),
        }
    }
}

/// The tray role, held.
pub(crate) struct TrayHost {
    shared: Arc<TrayShared>,
    lane: Arc<ForwardLane>,
    tray: isize,
    threads: Vec<(JoinHandle<()>, Receiver<()>)>,
}

impl TrayHost {
    /// Take the tray role, waking `poster`'s window with `TrayChanged` at
    /// each hand-over.
    pub(crate) fn take(poster: WorkerPoster) -> Result<TrayHost, TrayError> {
        let role_epoch = ROLE_EPOCH.fetch_add(1, Ordering::Relaxed) + 1;
        let shared = Arc::new(TrayShared { role_epoch, ..TrayShared::default() });
        let lane = Arc::new(ForwardLane::default());
        let (forwarder_sender, forwarder_done) = channel::<()>();
        let forwarder = spawn_forwarder(Arc::clone(&lane), forwarder_sender).map_err(|_| TrayError::ThreadFailed)?;
        let (ready_sender, ready) = channel();
        let (done_sender, tray_done) = channel::<()>();
        let (thread_shared, thread_lane) = (Arc::clone(&shared), Arc::clone(&lane));
        let spawned = thread::Builder::new().name(TRAY_THREAD_NAMES[0].to_owned()).spawn(move || {
            tray_thread::run_tray_thread(thread_shared, thread_lane, poster, ready_sender);
            let _ = done_sender.send(());
        });
        let mut host = TrayHost { shared, lane, tray: 0, threads: vec![(forwarder, forwarder_done)] };
        let Ok(tray_thread) = spawned else {
            return Err(TrayError::ThreadFailed);
        };
        host.threads.insert(0, (tray_thread, tray_done));
        match ready.recv_timeout(READY_WAIT) {
            Ok(Ok(tray)) => {
                host.tray = tray;
                HOST_LIVE.store(true, Ordering::Relaxed);
                Ok(host)
            }
            Ok(Err(code)) => Err(TrayError::WindowsFailed(code)),
            Err(_) => {
                host.shared.abandoned.store(true, Ordering::Relaxed);
                // A tray that answered just as the wait ended is told to let
                // go as the host drops; one that answers later sees the mark.
                if let Ok(Ok(tray)) = ready.recv_timeout(LATE_READY_WAIT) {
                    host.tray = tray;
                }
                Err(TrayError::ThreadFailed)
            }
        }
    }

    /// Leave `order` for the tray thread and wake it.
    pub(crate) fn order(&self, order: TrayOrder) {
        if let Ok(mut orders) = self.shared.orders.lock() {
            orders.push(order);
        }
        // SAFETY: only enqueues to the tray window; a window gone fails it.
        unsafe {
            let _ = PostMessageW(Some(HWND(self.tray as *mut core::ffi::c_void)), TRAY_ORDER_MESSAGE, WPARAM(0), LPARAM(0));
        }
    }

    /// Have the tray thread ask each of `windows`, just shown, to send its
    /// badges again.
    pub(crate) fn ask_badges(&self, windows: &[isize]) {
        let Ok(mut asks) = self.shared.asks.lock() else {
            return;
        };
        let dropped = queue_asks(&mut asks, windows);
        drop(asks);
        if dropped > 0 {
            trace_badge(|| asks_dropped_line(dropped, MOST_ASKS));
        }
        self.order(TrayOrder::AskBadges);
    }

    /// The newest hand-over not taken yet.
    pub(crate) fn take_snapshot(&self) -> Option<TraySnapshot> {
        self.shared.snapshot.lock().ok()?.take()
    }

    /// The newest badge book not taken yet.
    pub(crate) fn take_badges(&self) -> Option<BadgeSnapshot> {
        self.shared.badges.lock().ok()?.take()
    }

    /// The take of the role this host holds; a book of another is stale.
    pub(crate) fn role_epoch(&self) -> u64 {
        self.shared.role_epoch
    }

    /// Whether the app's balloon `serial` reached Explorer's own tray, so
    /// Windows shows it as its own notification; `None` while it has not
    /// been sent.
    pub(crate) fn balloon_landed(&self, serial: u64) -> Option<bool> {
        self.lane.balloon_landed(serial)
    }

    /// Where the bar now draws the tray, for apps that ask where their icon is.
    pub(crate) fn set_rect_book(&self, book: RectBook) {
        if let Ok(mut held) = self.shared.book.lock() {
            *held = book;
        }
    }

    /// Give the role back and wait, bounded, for both threads.
    pub(crate) fn give_back(mut self) {
        self.stop();
    }

    /// Stop both threads, waiting at most `STOP_WAIT` in all; a thread still
    /// draining then is left to end on its own, and every app is told to add
    /// its icons again, since its queue may not reach Explorer.
    fn stop(&mut self) {
        HOST_LIVE.store(false, Ordering::Relaxed);
        if self.tray != 0 {
            self.order(TrayOrder::GiveBack);
            self.tray = 0;
        } else {
            self.shared.abandoned.store(true, Ordering::Relaxed);
            self.lane.with_queue(ForwardQueue::close);
        }
        let deadline = Instant::now() + STOP_WAIT;
        let mut left_running = false;
        for (thread, done) in self.threads.drain(..) {
            let wait = deadline.saturating_duration_since(Instant::now());
            if done.recv_timeout(wait).is_ok() || thread.is_finished() {
                let _ = thread.join();
            } else {
                left_running = true;
            }
        }
        if left_running {
            eprintln!("hexway: the tray did not stop in time; it is left to end on its own");
            shell_trays::broadcast_taskbar_created();
        }
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        self.stop();
    }
}
