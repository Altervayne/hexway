//! The forwarding thread: every copy the tray thread queues goes on to
//! Explorer's own tray window as the same `WM_COPYDATA`, with the same
//! `wParam` and bytes, in order, each under a bounded wait that also gives
//! up at once on an Explorer that stopped answering. A request's answer is
//! handed back through its own slot. A copy that cannot land marks
//! forwarding incomplete. The thread ends once the queue is closed and
//! everything in it went. A panic on the way marks the lane broken and
//! abandons the queue, and the tray thread then lets the role go.

// -- Std Imports --
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Condvar, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::DataExchange::COPYDATASTRUCT;
use windows::Win32::UI::WindowsAndMessaging::{
    SMTO_ABORTIFHUNG, SMTO_BLOCK, SendMessageTimeoutW, WM_COPYDATA,
};

// -- Crate Imports --
use super::shell_trays::ExplorerTray;
use crate::platform::callback_guard::caught;
use crate::tray::{ForwardQueue, NOTICE_TIMEOUT, REQUEST_TIMEOUT};

/// Where a request's answer lands: `Some(None)` when it could not be sent.
#[derive(Default)]
pub(super) struct AnswerSlot {
    answer: Mutex<Option<Option<usize>>>,
    ready: Condvar,
}

impl AnswerSlot {
    /// Explorer's answer, waiting at most `milliseconds`; zero when it never
    /// came.
    pub(super) fn wait(&self, milliseconds: u32) -> usize {
        let Ok(held) = self.answer.lock() else {
            return 0;
        };
        let waited = self.ready.wait_timeout_while(held, Duration::from_millis(u64::from(milliseconds)), |answer| answer.is_none());
        waited.ok().and_then(|(answer, _)| *answer).flatten().unwrap_or(0)
    }

    fn put(&self, answer: Option<usize>) {
        if let Ok(mut held) = self.answer.lock() {
            *held = Some(answer);
            self.ready.notify_all();
        }
    }
}

/// One copy on its way: the payload's kind, the `wParam` it came with, its
/// bytes, and for a request the slot its answer goes to.
pub(super) struct Outgoing {
    pub(super) kind: usize,
    pub(super) wparam: usize,
    pub(super) bytes: Vec<u8>,
    pub(super) answer: Option<Arc<AnswerSlot>>,
}

/// The queue the tray thread fills and the forwarding thread empties.
#[derive(Default)]
pub(super) struct ForwardLane {
    pub(super) queue: Mutex<ForwardQueue<Outgoing>>,
    pub(super) wake: Condvar,
    /// The forwarding thread panicked: nothing reaches Explorer any more.
    pub(super) broken: AtomicBool,
}

impl ForwardLane {
    /// Run `change` on the queue, then wake the forwarding thread.
    pub(super) fn with_queue<T>(&self, change: impl FnOnce(&mut ForwardQueue<Outgoing>) -> T) -> Option<T> {
        let mut queue = self.queue.lock().ok()?;
        let result = change(&mut queue);
        self.wake.notify_all();
        Some(result)
    }

    /// Wait, at most `milliseconds`, until everything queued went.
    pub(super) fn wait_drained(&self, milliseconds: u32) -> bool {
        let Ok(queue) = self.queue.lock() else {
            return false;
        };
        let waited = self.wake.wait_timeout_while(queue, Duration::from_millis(u64::from(milliseconds)), |queue| !queue.is_drained());
        waited.is_ok_and(|(queue, _)| queue.is_drained())
    }
}

/// Start the forwarding thread on `lane`; it signals `done` as it ends.
pub(super) fn spawn_forwarder(lane: Arc<ForwardLane>, done: Sender<()>) -> std::io::Result<JoinHandle<()>> {
    thread::Builder::new().name(super::TRAY_THREAD_NAMES[1].to_owned()).spawn(move || {
        if caught(|| forward_all(&lane)).is_none() {
            lane.broken.store(true, Ordering::Relaxed);
            lane.with_queue(ForwardQueue::abandon);
            lane.wake.notify_all();
        }
        let _ = done.send(());
    })
}

/// Forward every copy in order until the queue is closed and empty.
fn forward_all(lane: &ForwardLane) {
    let mut explorer = ExplorerTray::default();
    while let Some(outgoing) = next(lane) {
        let timeout = if outgoing.answer.is_some() { REQUEST_TIMEOUT } else { NOTICE_TIMEOUT };
        let answer = explorer.find().and_then(|target| send(target, &outgoing, timeout));
        if answer.is_none() {
            lane.with_queue(ForwardQueue::note_failed);
        }
        if let Some(slot) = &outgoing.answer {
            slot.put(answer);
        }
        lane.wake.notify_all();
    }
}

/// The next copy, waiting for one; `None` once the queue is closed and empty.
fn next(lane: &ForwardLane) -> Option<Outgoing> {
    let mut queue = lane.queue.lock().ok()?;
    loop {
        if let Some(forward) = queue.pop() {
            return Some(forward.payload);
        }
        if queue.is_closed() {
            lane.wake.notify_all();
            return None;
        }
        queue = lane.wake.wait(queue).ok()?;
    }
}

/// Send `outgoing` to the tray window `target`; Explorer's answer, or `None`
/// when it did not land.
fn send(target: isize, outgoing: &Outgoing, timeout: u32) -> Option<usize> {
    let data = COPYDATASTRUCT {
        dwData: outgoing.kind,
        cbData: outgoing.bytes.len() as u32,
        lpData: outgoing.bytes.as_ptr() as *mut core::ffi::c_void,
    };
    let mut answer = 0usize;
    // SAFETY: the data and its bytes outlive the call, which copies them
    // into the receiving process; the wait is bounded and gives up at once
    // on a window that stopped answering.
    let sent = unsafe {
        SendMessageTimeoutW(
            HWND(target as *mut core::ffi::c_void),
            WM_COPYDATA,
            WPARAM(outgoing.wparam),
            LPARAM(&data as *const COPYDATASTRUCT as isize),
            SMTO_ABORTIFHUNG | SMTO_BLOCK,
            timeout,
            Some(&mut answer),
        )
    };
    (sent.0 != 0).then_some(answer)
}
