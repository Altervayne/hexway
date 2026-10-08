//! Operations run outside every handler call. A shell launch can pump messages
//! for as long as it takes, and inside a handler call the re-entrancy guard drops
//! everything it pumps, the clock's ticks included. An operation queued here
//! runs from its own posted message with no handler on the stack, so what it
//! pumps reaches the handler as usual. Operations run one at a time and in
//! order, never one inside another.

// -- Std Imports --
use std::cell::RefCell;
use std::collections::VecDeque;

// -- Windows Imports --
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

// -- Crate Imports --
use super::reserved_messages::DEFERRED_OPERATION_MESSAGE;
use super::window::WindowHandle;
use super::worker_wakeup::WakeupPostError;

type DeferredOperation = Box<dyn FnOnce()>;

// ##################
// # Deferred queue #
// ##################

/// The operations waiting to run, whether a wakeup to run them is already
/// posted, and whether a run is under way.
struct DeferredQueue {
    operations: VecDeque<DeferredOperation>,
    wakeup_posted: bool,
    running: bool,
}

impl DeferredQueue {
    const fn new() -> Self {
        Self {
            operations: VecDeque::new(),
            wakeup_posted: false,
            running: false,
        }
    }

    /// Queue `operation`, returning whether a wakeup must be posted to run it:
    /// only when no run is under way and none is posted yet.
    fn push(&mut self, operation: DeferredOperation) -> bool {
        self.operations.push_back(operation);
        let must_post = !self.running && !self.wakeup_posted;
        if must_post {
            self.wakeup_posted = true;
        }
        must_post
    }

    /// The wakeup could not be posted: drop what it would have run, so the next
    /// push posts again. The queue was idle before that push, so only its
    /// operation is lost.
    fn cancel_wakeup(&mut self) {
        self.operations.clear();
        self.wakeup_posted = false;
    }

    /// Begin a run, or refuse when one is already under way further down the
    /// stack: that run drains whatever is queued meanwhile.
    fn begin_run(&mut self) -> bool {
        if self.running {
            return false;
        }
        self.running = true;
        self.wakeup_posted = false;
        true
    }

    fn take_next(&mut self) -> Option<DeferredOperation> {
        self.operations.pop_front()
    }

    fn end_run(&mut self) {
        self.running = false;
    }
}

thread_local! {
    static DEFERRED_QUEUE: RefCell<DeferredQueue> = const { RefCell::new(DeferredQueue::new()) };
}

// ###########
// # Running #
// ###########

impl WindowHandle {
    /// Run `operation` on this thread outside every handler call, from a message
    /// posted to this window. UI thread only. Fails when the wakeup cannot be
    /// posted, and the operation is then dropped unrun.
    pub fn run_outside_handler(
        self,
        operation: impl FnOnce() + 'static,
    ) -> Result<(), WakeupPostError> {
        let must_post = DEFERRED_QUEUE.with_borrow_mut(|queue| queue.push(Box::new(operation)));
        if !must_post {
            return Ok(());
        }
        // SAFETY: only enqueues a message for a window owned by this thread.
        let posted = unsafe {
            PostMessageW(
                Some(self.hwnd()),
                DEFERRED_OPERATION_MESSAGE,
                WPARAM(0),
                LPARAM(0),
            )
        };
        if posted.is_err() {
            DEFERRED_QUEUE.with_borrow_mut(DeferredQueue::cancel_wakeup);
            return Err(WakeupPostError);
        }
        Ok(())
    }
}

/// Run every queued operation, one at a time, in order. The queue's borrow is
/// released before each operation runs: an operation that pumps messages can
/// queue another, and a borrow still held would make that second borrow panic
/// inside the window procedure, which aborts the process.
pub(super) fn run_deferred_operations() {
    if !DEFERRED_QUEUE.with_borrow_mut(DeferredQueue::begin_run) {
        return;
    }
    while let Some(operation) = DEFERRED_QUEUE.with_borrow_mut(DeferredQueue::take_next) {
        operation();
    }
    DEFERRED_QUEUE.with_borrow_mut(DeferredQueue::end_run);
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DeferredOperation, DeferredQueue};
    use std::cell::RefCell;
    use std::rc::Rc;

    fn recording(log: &Rc<RefCell<Vec<u32>>>, value: u32) -> DeferredOperation {
        let log = Rc::clone(log);
        Box::new(move || log.borrow_mut().push(value))
    }

    #[test]
    fn only_the_first_push_posts_a_wakeup() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut queue = DeferredQueue::new();
        assert!(queue.push(recording(&log, 1)));
        assert!(!queue.push(recording(&log, 2)));
    }

    #[test]
    fn a_run_takes_the_operations_in_order() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut queue = DeferredQueue::new();
        queue.push(recording(&log, 1));
        queue.push(recording(&log, 2));
        assert!(queue.begin_run());
        while let Some(operation) = queue.take_next() {
            operation();
        }
        queue.end_run();
        assert_eq!(*log.borrow(), [1, 2]);
    }

    #[test]
    fn a_push_during_a_run_is_drained_by_that_run_without_a_wakeup() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut queue = DeferredQueue::new();
        queue.push(recording(&log, 1));
        assert!(queue.begin_run());
        assert!(!queue.push(recording(&log, 2)));
        assert_eq!(queue.operations.len(), 2);
    }

    #[test]
    fn a_nested_run_is_refused() {
        let mut queue = DeferredQueue::new();
        assert!(queue.begin_run());
        assert!(!queue.begin_run());
        queue.end_run();
        assert!(queue.begin_run());
    }

    #[test]
    fn a_push_after_the_run_posts_again() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut queue = DeferredQueue::new();
        queue.push(recording(&log, 1));
        queue.begin_run();
        while queue.take_next().is_some() {}
        queue.end_run();
        assert!(queue.push(recording(&log, 2)));
    }

    #[test]
    fn a_cancelled_wakeup_drops_the_operation_and_lets_the_next_push_post() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut queue = DeferredQueue::new();
        assert!(queue.push(recording(&log, 1)));
        queue.cancel_wakeup();
        assert!(queue.take_next().is_none());
        assert!(queue.push(recording(&log, 2)));
    }
}
