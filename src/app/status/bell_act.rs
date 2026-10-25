//! What a bar click does after it took the foreground from one of Windows'
//! own shell surfaces. The bell opens the notification center, unless the
//! center (or a flyout of the same host) was what the click took the
//! foreground from: the click has closed it, as a click on the taskbar
//! would, and the focus goes back to the app. Any other click over a shell
//! surface that does nothing hands the focus back too, so the bar never keeps
//! it.

// -- Crate Imports --
use crate::platform::ShellSurfaceKind;

/// What a click on the bell does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum BellAct {
    /// Open Windows' notification center.
    OpenCenter,
    /// The center the click took the foreground from is gone; nothing opens.
    CloseOnly,
}

/// What the bell does, given the shell surface in front at its press.
pub(in crate::app) fn bell_act(front_at_press: Option<ShellSurfaceKind>) -> BellAct {
    match front_at_press {
        Some(ShellSurfaceKind::NotificationsOrFlyout) => BellAct::CloseOnly,
        _ => BellAct::OpenCenter,
    }
}

/// Whether a bar click hands the focus back to the app: it took the
/// foreground from a shell surface and its release `acts` on nothing.
pub(in crate::app) fn hands_focus_back(front_at_press: Option<ShellSurfaceKind>, acts: bool) -> bool {
    front_at_press.is_some() && !acts
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BellAct, bell_act, hands_focus_back};
    use crate::platform::ShellSurfaceKind;

    const FRONTS: [Option<ShellSurfaceKind>; 5] = [
        None,
        Some(ShellSurfaceKind::NotificationsOrFlyout),
        Some(ShellSurfaceKind::ControlCenter),
        Some(ShellSurfaceKind::WindowsStart),
        Some(ShellSurfaceKind::Search),
    ];

    #[test]
    fn the_bell_only_closes_the_center_it_took_the_foreground_from_and_opens_it_otherwise() {
        for front in FRONTS {
            let wanted = if front == Some(ShellSurfaceKind::NotificationsOrFlyout) {
                BellAct::CloseOnly
            } else {
                BellAct::OpenCenter
            };
            assert_eq!(bell_act(front), wanted, "{front:?}");
        }
    }

    #[test]
    fn a_click_over_a_shell_surface_that_does_nothing_hands_the_focus_back() {
        for front in FRONTS {
            assert_eq!(hands_focus_back(front, false), front.is_some(), "{front:?}");
            assert!(!hands_focus_back(front, true), "{front:?}: the click acted");
        }
    }
}
