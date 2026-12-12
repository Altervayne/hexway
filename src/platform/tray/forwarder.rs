//! The forwarding thread: every copy the tray thread queues goes on to
//! Explorer's own tray window as the same `WM_COPYDATA`, with the same
//! `wParam` and bytes, in order, each under a bounded wait that also gives
//! up at once on an Explorer that stopped answering. A request's answer is
//! handed back through its own slot. A copy that cannot land marks
//! forwarding incomplete. A copy that carries an app's balloon leaves word
//! of whether it landed, so Hexway shows that balloon itself only when
//! Windows never heard of it. A request whose app was already answered
//! with nothing, its wait run out, is never sent: the app has freed what it
//! named. An app's overlay and progress calls take the same lane to the
//! window Explorer names for them. The thread ends once the queue is closed and everything in it
//! went. A panic on the way marks the lane broken and
//! abandons the queue, and the tray thread then lets the role go.

// -- Std Imports --
use std::collections::VecDeque;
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
use super::taskband_forward::{BadgeMisses, TaskbandOutgoing, send_taskband};
use crate::platform::callback_guard::caught;
use crate::tray::{ForwardQueue, NOTICE_TIMEOUT, REQUEST_TIMEOUT};

/// Where a request's answer lands: `Some(None)` when it could not be sent.
#[derive(Default)]
pub(super) struct AnswerSlot {
    answer: Mutex<Option<Option<usize>>>,
    ready: Condvar,
    /// The wait ran out and the app was answered with nothing.
    given_up: AtomicBool,
}

impl AnswerSlot {
    /// Explorer's answer, waiting at most `milliseconds`; zero when it never
    /// came, and the request is then given up.
    pub(super) fn wait(&self, milliseconds: u32) -> usize {
        self.wait_for(milliseconds).unwrap_or(0)
    }

    /// Explorer's answer as `wait` has it, but `None` when none came: the
    /// wait ran out or the copy did not land, apart from Explorer's FALSE.
    pub(super) fn wait_for(&self, milliseconds: u32) -> Option<usize> {
        let answer = self.answer.lock().ok().and_then(|held| {
            let waited = self.ready.wait_timeout_while(held, Duration::from_millis(u64::from(milliseconds)), |answer| answer.is_none());
            waited.ok().and_then(|(answer, _)| *answer)
        });
        if answer.is_none() {
            self.given_up.store(true, Ordering::Relaxed);
        }
        answer.flatten()
    }

    /// Whether the app was already answered with nothing.
    fn given_up(&self) -> bool {
        self.given_up.load(Ordering::Relaxed)
    }

    fn put(&self, answer: Option<usize>) {
        if let Ok(mut held) = self.answer.lock() {
            *held = Some(answer);
            self.ready.notify_all();
        }
    }
}

/// One message on its way: an app's tray copy, or an overlay or progress
/// call.
pub(super) enum Outgoing {
    Copy(CopyOutgoing),
    Taskband(TaskbandOutgoing),
}

/// One copy on its way: the payload's kind, the `wParam` it came with, its
/// bytes, and for a request the slot its answer goes to.
pub(super) struct CopyOutgoing {
    pub(super) kind: usize,
    pub(super) wparam: usize,
    pub(super) bytes: Vec<u8>,
    pub(super) answer: Option<Arc<AnswerSlot>>,
    /// The serial of the app's balloon it carries, if it carries one.
    pub(super) balloon: Option<u64>,
}

/// How many balloons' outcomes the lane keeps.
const BALLOONS_KEPT: usize = 32;

/// The queue the tray thread fills and the forwarding thread empties.
#[derive(Default)]
pub(super) struct ForwardLane {
    pub(super) queue: Mutex<ForwardQueue<Outgoing>>,
    pub(super) wake: Condvar,
    /// The forwarding thread panicked: nothing reaches Explorer any more.
    pub(super) broken: AtomicBool,
    /// The newest balloons sent on, by their serial, and whether each landed.
    pub(super) balloons: Mutex<VecDeque<(u64, bool)>>,
    /// The overlay and progress calls that did not reach Explorer.
    pub(super) badge_misses: BadgeMisses,
}

impl ForwardLane {
    /// Run `change` on the queue, then wake the forwarding thread.
    pub(super) fn with_queue<T>(&self, change: impl FnOnce(&mut ForwardQueue<Outgoing>) -> T) -> Option<T> {
        let mut queue = self.queue.lock().ok()?;
        let result = change(&mut queue);
        self.wake.notify_all();
        Some(result)
    }

    /// Note that the copy carrying the balloon `serial` landed or not.
    fn note_balloon(&self, serial: u64, landed: bool) {
        if let Ok(mut balloons) = self.balloons.lock() {
            if balloons.len() >= BALLOONS_KEPT {
                balloons.pop_front();
            }
            balloons.push_back((serial, landed));
        }
    }

    /// Whether the copy carrying the balloon `serial` landed; `None` while
    /// it has not been sent.
    pub(super) fn balloon_landed(&self, serial: u64) -> Option<bool> {
        let balloons = self.balloons.lock().ok()?;
        balloons.iter().find(|(sent, _)| *sent == serial).map(|(_, landed)| *landed)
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

/// Forward every message in order until the queue is closed and empty.
fn forward_all(lane: &ForwardLane) {
    let mut explorer = ExplorerTray::default();
    while let Some(outgoing) = next(lane) {
        match outgoing {
            Outgoing::Copy(copy) => forward_copy(lane, &mut explorer, &copy),
            Outgoing::Taskband(call) => {
                if !send_taskband(&mut explorer, &call) {
                    lane.badge_misses.note(call.window);
                }
            }
        }
        lane.wake.notify_all();
    }
}

fn forward_copy(lane: &ForwardLane, explorer: &mut ExplorerTray, outgoing: &CopyOutgoing) {
    if !still_wanted(outgoing) {
        lane.with_queue(ForwardQueue::note_failed);
        return;
    }
    let timeout = if outgoing.answer.is_some() { REQUEST_TIMEOUT } else { NOTICE_TIMEOUT };
    let answer = explorer.find().and_then(|target| send(target, outgoing, timeout));
    if let Some(serial) = outgoing.balloon {
        lane.note_balloon(serial, answer.is_some());
    }
    if answer.is_none() {
        lane.with_queue(ForwardQueue::note_failed);
    }
    if let Some(slot) = &outgoing.answer {
        slot.put(answer);
    }
}

/// Whether `outgoing` still has someone to answer: a notice always, a
/// request while its app still waits.
fn still_wanted(outgoing: &CopyOutgoing) -> bool {
    outgoing.answer.as_ref().is_none_or(|slot| !slot.given_up())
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
fn send(target: isize, outgoing: &CopyOutgoing, timeout: u32) -> Option<usize> {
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AnswerSlot, BALLOONS_KEPT, CopyOutgoing, ForwardLane, still_wanted};
    use std::sync::Arc;

    fn request(slot: &Arc<AnswerSlot>) -> CopyOutgoing {
        CopyOutgoing { kind: 0, wparam: 0, bytes: vec![0; 64], answer: Some(Arc::clone(slot)), balloon: None }
    }

    #[test]
    fn a_request_whose_wait_ran_out_is_never_sent() {
        let slot = Arc::new(AnswerSlot::default());
        assert!(still_wanted(&request(&slot)), "its app still waits");
        assert_eq!(slot.wait(0), 0, "the wait runs out");
        assert!(!still_wanted(&request(&slot)), "the app has freed what the copy names");
        let notice = CopyOutgoing { answer: None, ..request(&slot) };
        assert!(still_wanted(&notice), "a notice always goes");
    }

    #[test]
    fn a_request_answered_in_time_is_not_given_up() {
        let slot = Arc::new(AnswerSlot::default());
        slot.put(Some(1));
        assert_eq!(slot.wait(0), 1);
        assert!(still_wanted(&request(&slot)));
    }

    #[test]
    fn explorer_s_false_reads_apart_from_no_answer() {
        let refused = Arc::new(AnswerSlot::default());
        refused.put(Some(0));
        assert_eq!(refused.wait_for(0), Some(0), "Explorer answered FALSE");
        let lost = Arc::new(AnswerSlot::default());
        lost.put(None);
        assert_eq!(lost.wait_for(0), None, "the copy did not land");
        let late = Arc::new(AnswerSlot::default());
        assert_eq!(late.wait_for(0), None, "the wait ran out");
        assert!(!still_wanted(&request(&late)));
        assert_eq!(lost.wait(0), 0, "an app hears both as nothing");
    }

    #[test]
    fn a_balloon_reads_back_whether_it_landed_and_one_never_sent_reads_unknown() {
        let lane = ForwardLane::default();
        lane.note_balloon(1, true);
        lane.note_balloon(2, false);
        assert_eq!(lane.balloon_landed(1), Some(true));
        assert_eq!(lane.balloon_landed(2), Some(false), "Hexway shows this one itself");
        assert_eq!(lane.balloon_landed(3), None, "not sent yet, so not judged");
    }

    #[test]
    fn the_oldest_balloon_is_forgotten_once_the_lane_is_full() {
        let lane = ForwardLane::default();
        for serial in 1..=BALLOONS_KEPT as u64 + 1 {
            lane.note_balloon(serial, true);
        }
        assert_eq!(lane.balloon_landed(1), None);
        assert_eq!(lane.balloon_landed(2), Some(true));
    }
}
