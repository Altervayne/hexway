//! What a close request does, decided by the window it names and where it came
//! from. Only the person's own close command on the hub hides it; any external
//! close ends the app, whichever window it happens to reach.

// -- Crate Imports --
use crate::platform::CloseSource;

// #################
// # Close routing #
// #################

/// The outcome of a close request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CloseAction {
    /// Dismiss the hub, as Escape does.
    HideHub,
    /// End the app.
    Exit,
}

/// Route a close request. An external `WM_CLOSE` reaches one top-level window of
/// the process, which can be the hub, open or hidden, so it ends the app on any
/// window. A bar never takes focus, so a close command naming one cannot come
/// from the keyboard and ends the app too.
pub(super) fn route_close_request(is_hub: bool, source: CloseSource) -> CloseAction {
    match (is_hub, source) {
        (true, CloseSource::User) => CloseAction::HideHub,
        _ => CloseAction::Exit,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CloseAction, route_close_request};
    use crate::platform::CloseSource;

    #[test]
    fn an_external_close_on_the_hub_exits() {
        assert_eq!(
            route_close_request(true, CloseSource::External),
            CloseAction::Exit
        );
    }

    #[test]
    fn the_users_close_on_the_hub_hides_it() {
        assert_eq!(
            route_close_request(true, CloseSource::User),
            CloseAction::HideHub
        );
    }

    #[test]
    fn a_close_on_a_bar_exits_from_either_source() {
        assert_eq!(
            route_close_request(false, CloseSource::External),
            CloseAction::Exit
        );
        assert_eq!(
            route_close_request(false, CloseSource::User),
            CloseAction::Exit
        );
    }
}
