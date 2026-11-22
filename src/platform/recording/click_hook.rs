//! The clicks a recording marks, heard by a low-level mouse hook on a
//! thread of its own while the recording runs. The hook only notes a left
//! or right press, stamped on the performance counter, and passes every
//! event on untouched: it never swallows one, never waits and asks nothing
//! of any window, so Windows never drops it for slowness and the mouse never
//! sticks. Presses Windows says were injected are noted too. The notes wait
//! in a short queue of the source's own, the oldest dropped when it is full,
//! until the recording thread takes them; a press that finds the queue being
//! taken is let go rather than wait. Each source's thread holds its own
//! queue, so a source let go late never touches a newer one's presses. A
//! hook Windows removes silently is put back within half a minute; dropping
//! the source ends the thread and its hook with it.

// -- Std Imports --
use std::cell::OnceCell;
use std::collections::VecDeque;
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, PoisonError, TryLockError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, LRESULT, WAIT_TIMEOUT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, MSG, MSLLHOOKSTRUCT, MsgWaitForMultipleObjectsEx, PM_NOREMOVE, PM_REMOVE, PeekMessageW,
    PostThreadMessageW, QS_ALLINPUT, SetWindowsHookExW, UnhookWindowsHookEx, WH_MOUSE_LL, WM_LBUTTONDOWN, WM_QUIT,
    WM_RBUTTONDOWN,
};

// -- Crate Imports --
use super::audio_capture::performance_time;
use super::{RecordingFailure, RecordingStep, failed_at, refused_at};
use crate::platform::bounded_join::{WATCH_STOP_LIMIT, join_by};

/// How often the hook's health is proven.
const HEALTH_CHECK: Duration = Duration::from_secs(30);
/// How long the start waits for the thread's word.
const START_WAIT: Duration = Duration::from_secs(2);
/// The most presses kept between two takes.
const QUEUE_CAP: usize = 64;

/// The presses noted and not yet taken, oldest first: the hook's thread
/// notes them and the recording thread takes them.
type Presses = Arc<Mutex<VecDeque<RawClick>>>;

thread_local! {
    /// The queue of the source whose hook runs on this thread.
    static NOTED: OnceCell<Presses> = const { OnceCell::new() };
}

/// A press of the left or right button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RawClick {
    /// When, on the performance counter in 100-nanosecond units.
    pub stamp: i64,
    /// Where, on the virtual desktop in physical pixels.
    pub x: i32,
    pub y: i32,
    /// The right button; else the left.
    pub right: bool,
}

/// The running hook. Dropping it ends its thread, waiting a moment at most.
pub struct ClickSource {
    thread_id: u32,
    thread: Option<JoinHandle<()>>,
    presses: Presses,
}

impl ClickSource {
    /// Start hearing clicks into a queue of this source's own.
    pub fn start() -> Result<ClickSource, RecordingFailure> {
        let presses: Presses = Arc::new(Mutex::new(VecDeque::with_capacity(QUEUE_CAP)));
        let (noted, (named, name), (word, heard)) = (Arc::clone(&presses), channel(), channel());
        let thread = std::thread::Builder::new()
            .name("record-clicks".to_owned())
            .spawn(move || hook_main(noted, named, word))
            .map_err(|_| refused_at(RecordingStep::Clicks))?;
        let Ok(thread_id) = name.recv_timeout(START_WAIT) else {
            // A thread that never named itself cannot be told to quit; it is
            // let go, and its hook, if it ever makes one, ends with the process.
            return Err(refused_at(RecordingStep::Clicks));
        };
        let source = ClickSource { thread_id, thread: Some(thread), presses };
        // On a refusal, dropping the source tells the thread to quit and
        // waits a moment for it.
        match heard.recv_timeout(START_WAIT) {
            Ok(Ok(())) => Ok(source),
            Ok(Err(failure)) => Err(failure),
            Err(_) => Err(refused_at(RecordingStep::Clicks)),
        }
    }

    /// Every press noted since the last take, oldest first.
    pub fn drain(&mut self) -> Vec<RawClick> {
        take_from(&self.presses)
    }
}

impl Drop for ClickSource {
    fn drop(&mut self) {
        // SAFETY: posts a quit message to the hook thread's queue; no handle.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        let Some(thread) = self.thread.take() else {
            return;
        };
        if join_by(thread, Instant::now() + WATCH_STOP_LIMIT).is_err() {
            eprintln!("hexway: the record-clicks thread did not stop in time; leaving it to the process exit");
        }
    }
}

/// Note `press` in `queue`, the oldest dropped when it is full. The queue
/// keeps its room between takes, so a note never allocates; while the
/// recording thread takes the queue, the press is let go instead of waited on.
fn note_in(queue: &Mutex<VecDeque<RawClick>>, press: RawClick) {
    let mut queue = match queue.try_lock() {
        Ok(queue) => queue,
        // The queue holds plain values, whole after any panic.
        Err(TryLockError::Poisoned(poisoned)) => poisoned.into_inner(),
        Err(TryLockError::WouldBlock) => return,
    };
    if queue.len() >= QUEUE_CAP {
        queue.pop_front();
    }
    queue.push_back(press);
}

/// Every press in `queue`, oldest first, leaving it empty: the queue is
/// swapped for one made before the lock, so nothing is allocated under it.
fn take_from(queue: &Mutex<VecDeque<RawClick>>) -> Vec<RawClick> {
    let fresh = VecDeque::with_capacity(QUEUE_CAP);
    let taken = std::mem::replace(&mut *queue.lock().unwrap_or_else(PoisonError::into_inner), fresh);
    taken.into()
}

/// Note `press` in the queue of the source whose hook runs on this thread.
fn note(press: RawClick) {
    NOTED.with(|noted| noted.get().into_iter().for_each(|queue| note_in(queue, press)));
}

/// The hook's thread: its queue made and its id sent, the hook installed and
/// that word sent, then messages waited on until the quit. The presses it
/// notes go to `noted`.
fn hook_main(noted: Presses, named: Sender<u32>, word: Sender<Result<(), RecordingFailure>>) {
    NOTED.with(|cell| {
        cell.get_or_init(|| noted);
    });
    let mut message = MSG::default();
    // SAFETY: makes this thread's message queue, so a quit posted from now
    // on is never lost.
    let _ = unsafe { PeekMessageW(&mut message, None, 0, 0, PM_NOREMOVE) };
    // SAFETY: reads this thread's own id.
    let _ = named.send(unsafe { GetCurrentThreadId() });
    // SAFETY: installs a hook on this thread; it is removed before the
    // thread ends, and the system removes the thread's hooks on exit anyway.
    let mut hook = match unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0) } {
        Ok(hook) => hook,
        Err(error) => {
            let _ = word.send(Err(failed_at(RecordingStep::Clicks)(error)));
            return;
        }
    };
    let _ = word.send(Ok(()));
    loop {
        // SAFETY: waits on this thread's own queue with a timeout, so a
        // silently removed hook is proven within HEALTH_CHECK.
        let status = unsafe { MsgWaitForMultipleObjectsEx(None, HEALTH_CHECK.as_millis() as u32, QS_ALLINPUT, Default::default()) };
        if status == WAIT_TIMEOUT {
            // Unhook and hook again: one Windows removed is put back.
            // SAFETY: the handle is this thread's own hook, or one already gone.
            let _ = unsafe { UnhookWindowsHookEx(hook) };
            // SAFETY: installs the hook on this thread again.
            match unsafe { SetWindowsHookExW(WH_MOUSE_LL, Some(mouse_hook), None, 0) } {
                Ok(rehooked) => hook = rehooked,
                Err(_) => {
                    eprintln!("hexway: the recording's click hook could not be put back; no more clicks are marked");
                    return wait_for_quit();
                }
            }
            continue;
        }
        if drain_messages() {
            break;
        }
    }
    // SAFETY: the handle is this thread's own hook.
    let _ = unsafe { UnhookWindowsHookEx(hook) };
}

/// Take every message waiting on this thread's queue. Returns whether one
/// was the quit.
fn drain_messages() -> bool {
    let mut message = MSG::default();
    // SAFETY: pulls messages from this thread's own queue.
    while unsafe { PeekMessageW(&mut message, None, 0, 0, PM_REMOVE) }.as_bool() {
        if message.message == WM_QUIT {
            return true;
        }
    }
    false
}

/// With no hook left, wait only for the quit.
fn wait_for_quit() {
    loop {
        // SAFETY: waits on this thread's own queue, without a timeout.
        let _ = unsafe { MsgWaitForMultipleObjectsEx(None, u32::MAX, QS_ALLINPUT, Default::default()) };
        if drain_messages() {
            return;
        }
    }
}

/// The low-level mouse hook: notes a left or right press and passes every
/// event on at once.
unsafe extern "system" fn mouse_hook(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let press = matches!(wparam.0 as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN);
    if code >= 0 && press {
        // SAFETY: the caller hands an MSLLHOOKSTRUCT with every mouse event.
        let event = unsafe { &*(lparam.0 as *const MSLLHOOKSTRUCT) };
        let right = wparam.0 as u32 == WM_RBUTTONDOWN;
        note(RawClick { stamp: performance_time(), x: event.pt.x, y: event.pt.y, right });
    }
    // SAFETY: passes the event on as it came.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{NOTED, QUEUE_CAP, RawClick, note, note_in, take_from};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    fn press(stamp: i64) -> RawClick {
        RawClick { stamp, x: 1, y: 2, right: stamp % 2 == 0 }
    }

    #[test]
    fn a_full_queue_drops_its_oldest_press_and_a_take_empties_it() {
        let queue = Mutex::new(VecDeque::new());
        (0..QUEUE_CAP as i64 + 3).for_each(|stamp| note_in(&queue, press(stamp)));
        let taken = take_from(&queue);
        assert_eq!(taken.len(), QUEUE_CAP);
        assert_eq!((taken[0], taken[QUEUE_CAP - 1]), (press(3), press(QUEUE_CAP as i64 + 2)), "oldest first, the first three dropped");
        assert!(take_from(&queue).is_empty(), "each press is taken once");
    }

    #[test]
    fn a_press_that_finds_the_queue_being_taken_is_let_go_without_waiting() {
        let queue = Mutex::new(VecDeque::new());
        let held = queue.lock().expect("the queue");
        note_in(&queue, press(1));
        drop(held);
        assert!(take_from(&queue).is_empty(), "let go, not waited on");
        note_in(&queue, press(2));
        assert_eq!(take_from(&queue), [press(2)]);
    }

    #[test]
    fn each_hook_thread_notes_into_its_own_source_s_queue_only() {
        let (older, newer) = (Arc::new(Mutex::new(VecDeque::new())), Arc::new(Mutex::new(VecDeque::new())));
        let on_thread = |queue: &Arc<Mutex<VecDeque<RawClick>>>, stamp: i64| {
            let queue = Arc::clone(queue);
            std::thread::spawn(move || {
                NOTED.with(|cell| {
                    cell.get_or_init(|| queue);
                });
                note(press(stamp));
            })
            .join()
            .expect("the noting thread");
        };
        on_thread(&older, 1);
        on_thread(&newer, 2);
        note(press(3));
        assert_eq!((take_from(&older), take_from(&newer)), (vec![press(1)], vec![press(2)]), "a thread with no queue notes nothing");
    }
}
