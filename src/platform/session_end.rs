//! What runs when Windows ends the session. `WM_ENDSESSION` is a sent message
//! that can arrive inside a nested pump, where the re-entrancy guard would drop
//! a handler call, and once it returns the process may end at any moment. So
//! the host answers it with an action registered at startup that borrows no
//! handler state: it holds only what it needs to flush, and waits a bounded
//! time. Hexway never blocks a sign-out: `WM_QUERYENDSESSION` always agrees.

// -- Std Imports --
use std::cell::RefCell;

thread_local! {
    static SESSION_END_ACTION: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// Register what runs at session end, replacing any earlier action. UI thread
/// only: the host's window procedure runs it there.
pub fn set_session_end_action(action: impl Fn() + 'static) {
    SESSION_END_ACTION.with_borrow_mut(|slot| *slot = Some(Box::new(action)));
}

/// Run the registered action, if any.
pub(super) fn run_session_end_action() {
    SESSION_END_ACTION.with_borrow(|slot| {
        if let Some(action) = slot {
            action();
        }
    });
}
