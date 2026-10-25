//! What a bar click does after it took the foreground from one of Windows'
//! own shell surfaces. The bell opens the notification center, unless the
//! center (or a flyout of the same host) was what the click took the
//! foreground from: the click has closed it, as a click on the taskbar
//! would, and the focus goes back to the app. Any other click over a shell
//! surface that does nothing hands the focus back too, so the bar never keeps
//! it: to the window in front before the surface when it is still listed,
//! else to the one in front most recently.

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

/// The window the focus goes back to, by its handle bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum FocusBack {
    /// The window in front before the shell surface.
    Before(isize),
    /// The listed window in front most recently.
    MostRecent(isize),
}

impl FocusBack {
    pub(in crate::app) fn bits(self) -> isize {
        match self {
            FocusBack::Before(bits) | FocusBack::MostRecent(bits) => bits,
        }
    }
}

/// Where the focus goes back to: the window in front `before` the shell
/// surface when it is among `listed` (each alive listed window, by its bits
/// and when it was last in front), else the one last in front.
pub(in crate::app) fn focus_back_target(before: Option<isize>, listed: &[(isize, u64)]) -> Option<FocusBack> {
    if let Some(bits) = before.filter(|bits| listed.iter().any(|(listed, _)| listed == bits)) {
        return Some(FocusBack::Before(bits));
    }
    listed
        .iter()
        .filter(|(_, last_active)| *last_active > 0)
        .max_by_key(|(_, last_active)| *last_active)
        .map(|(bits, _)| FocusBack::MostRecent(*bits))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BellAct, FocusBack, bell_act, focus_back_target, hands_focus_back};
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
    fn the_focus_goes_back_to_the_window_before_the_surface_when_listed_else_the_most_recent() {
        let listed = [(1, 3), (2, 9), (3, 0)];
        assert_eq!(focus_back_target(Some(1), &listed), Some(FocusBack::Before(1)), "alive and listed");
        assert_eq!(focus_back_target(Some(3), &listed), Some(FocusBack::Before(3)), "listed, never in front since");
        assert_eq!(focus_back_target(Some(7), &listed), Some(FocusBack::MostRecent(2)), "gone or not listed");
        assert_eq!(focus_back_target(None, &listed), Some(FocusBack::MostRecent(2)));
        assert_eq!(focus_back_target(None, &[(3, 0)]), None, "nothing was ever in front");
        assert_eq!(focus_back_target(Some(4), &[]), None);
        assert_eq!(FocusBack::Before(5).bits(), 5);
        assert_eq!(FocusBack::MostRecent(6).bits(), 6);
    }

    #[test]
    fn a_click_over_a_shell_surface_that_does_nothing_hands_the_focus_back() {
        for front in FRONTS {
            assert_eq!(hands_focus_back(front, false), front.is_some(), "{front:?}");
            assert!(!hands_focus_back(front, true), "{front:?}: the click acted");
        }
    }
}
