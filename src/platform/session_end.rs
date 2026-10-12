//! What runs when Windows ends the session. `WM_ENDSESSION` is a sent message
//! that can arrive inside a nested pump, where the re-entrancy guard would drop
//! a handler call, and once it returns the process may end at any moment. So
//! the host answers it with actions registered at startup that borrow no
//! handler state: each holds only what it needs, and waits a bounded time,
//! together well inside the time Windows gives. Hexway never blocks a
//! sign-out: `WM_QUERYENDSESSION` always agrees.

// -- Std Imports --
use std::cell::RefCell;

/// A registered action and its rank.
type Action = (u32, Box<dyn Fn()>);

thread_local! {
    static SESSION_END_ACTIONS: RefCell<Vec<Action>> = const { RefCell::new(Vec::new()) };
}

/// Register what runs at session end at `rank`, replacing an earlier action
/// at the same rank; actions run from the lowest rank up, whatever order
/// they were registered in. UI thread only: the host's window procedure runs
/// them there.
pub fn set_session_end_action(rank: u32, action: impl Fn() + 'static) {
    SESSION_END_ACTIONS.with_borrow_mut(|actions| {
        actions.retain(|(kept, _)| *kept != rank);
        let at = actions.partition_point(|(kept, _)| *kept < rank);
        actions.insert(at, (rank, Box::new(action)));
    });
}

/// Run every registered action.
pub(super) fn run_session_end_action() {
    SESSION_END_ACTIONS.with_borrow(|actions| {
        for (_, action) in actions {
            action();
        }
    });
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{run_session_end_action, set_session_end_action};
    use std::cell::RefCell;
    use std::rc::Rc;

    #[test]
    fn actions_run_by_rank_whatever_order_they_came_in_and_a_rank_again_replaces_its_own() {
        let ran = Rc::new(RefCell::new(Vec::new()));
        let note = |word: &'static str| {
            let ran = Rc::clone(&ran);
            move || ran.borrow_mut().push(word)
        };
        set_session_end_action(1, note("second"));
        set_session_end_action(0, note("first"));
        set_session_end_action(1, note("second again"));
        run_session_end_action();
        assert_eq!(*ran.borrow(), ["first", "second again"]);
    }
}
