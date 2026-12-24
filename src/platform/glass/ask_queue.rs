//! What the glass watch's thread is asked, and its wait for the next ask. The
//! compositor tells its changes through the thread's dispatcher queue, which
//! runs on messages, so the wait dispatches them; an ask is left in a channel
//! and a message wakes the thread to read it.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, WAIT_FAILED, WPARAM};
use windows::Win32::System::Threading::{GetCurrentThreadId, INFINITE};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, MSG, MWMO_INPUTAVAILABLE, MsgWaitForMultipleObjectsEx, PM_REMOVE, PeekMessageW, PostThreadMessageW,
    QS_ALLINPUT, WM_NULL,
};

/// The rest after a wait Windows refused, so the thread never spins.
const WAIT_REFUSED_REST: Duration = Duration::from_millis(50);

/// What the thread is asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ask {
    /// Something may have changed.
    Read,
    /// Something changed that may have been in the way: what was refused has
    /// every try again.
    ReadAnew,
    Stop,
}

/// Asks from any thread.
#[derive(Clone)]
pub(super) struct Asker {
    asks: Sender<Ask>,
    /// The listening thread, zero while none listens.
    thread: Arc<AtomicU32>,
}

impl Asker {
    /// Leave `ask` for the thread, without waiting.
    pub(super) fn ask(&self, ask: Ask) {
        // Left first: a thread that does not listen yet reads it as it begins.
        let _ = self.asks.send(ask);
        let thread = self.thread.load(Ordering::SeqCst);
        if thread != 0 {
            // SAFETY: only enqueues a message that means nothing by itself.
            let _ = unsafe { PostThreadMessageW(thread, WM_NULL, WPARAM(0), LPARAM(0)) };
        }
    }
}

/// The asks as their thread reads them.
pub(super) struct AskQueue {
    asks: Receiver<Ask>,
    thread: Arc<AtomicU32>,
}

pub(super) fn ask_queue() -> (Asker, AskQueue) {
    let (asks, asked) = channel();
    let thread = Arc::new(AtomicU32::new(0));
    (Asker { asks, thread: Arc::clone(&thread) }, AskQueue { asks: asked, thread })
}

impl AskQueue {
    /// Have asks wake the calling thread from here on.
    pub(super) fn listen(&self) {
        dispatch_waiting();
        // SAFETY: reads the calling thread's id.
        self.thread.store(unsafe { GetCurrentThreadId() }, Ordering::SeqCst);
    }

    /// The next ask, dispatching the thread's messages until it comes; `None`
    /// once `limit` is over, when there is one.
    pub(super) fn next(&self, limit: Option<Duration>) -> Option<Ask> {
        let end = limit.map(|limit| Instant::now() + limit);
        loop {
            dispatch_waiting();
            match self.asks.try_recv() {
                Ok(ask) => return Some(ask),
                Err(TryRecvError::Disconnected) => return Some(Ask::Stop),
                Err(TryRecvError::Empty) => {}
            }
            let left = end.map(|end| end.saturating_duration_since(Instant::now()));
            if left.is_some_and(|left| left.is_zero()) {
                return None;
            }
            // Rounded up, so the last wait does not end just short of it.
            let milliseconds = left.map_or(INFINITE, |left| left.as_millis() as u32 + 1);
            // SAFETY: waits on this thread's own queue; a message that came
            // since it was last emptied ends the wait at once.
            let woken = unsafe { MsgWaitForMultipleObjectsEx(None, milliseconds, QS_ALLINPUT, MWMO_INPUTAVAILABLE) };
            if woken == WAIT_FAILED {
                std::thread::sleep(WAIT_REFUSED_REST);
            }
        }
    }
}

impl Drop for AskQueue {
    fn drop(&mut self) {
        self.thread.store(0, Ordering::SeqCst);
    }
}

fn dispatch_waiting() {
    let mut message = MSG::default();
    // SAFETY: the standard loop over this thread's own queue; it has no
    // window that takes keys.
    unsafe {
        while PeekMessageW(&mut message, None, 0, 0, PM_REMOVE).as_bool() {
            DispatchMessageW(&message);
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Ask, ask_queue};
    use std::time::{Duration, Instant};

    #[test]
    fn asks_reach_a_thread_before_it_listens_while_it_waits_and_never_after() {
        let (asker, queue) = ask_queue();
        asker.ask(Ask::Read);
        let far = Some(Duration::from_secs(20));
        let thread = std::thread::spawn(move || {
            queue.listen();
            let begun = Instant::now();
            let heard = [queue.next(far), queue.next(far), queue.next(Some(Duration::ZERO))];
            (heard, begun.elapsed())
        });
        std::thread::sleep(Duration::from_millis(100));
        asker.ask(Ask::ReadAnew);
        let (heard, took) = thread.join().expect("it ended");
        assert_eq!(heard, [Some(Ask::Read), Some(Ask::ReadAnew), None]);
        assert!(took < Duration::from_secs(10), "woken, not timed out");
        asker.ask(Ask::Stop);
    }

    #[test]
    fn a_queue_nobody_can_ask_any_more_stops() {
        let (asker, queue) = ask_queue();
        drop(asker);
        assert_eq!(queue.next(None), Some(Ask::Stop));
    }
}
