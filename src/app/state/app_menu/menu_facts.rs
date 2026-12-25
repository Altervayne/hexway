//! What the rows of a window's menu are made from, apart from any window:
//! why it cannot be asked, what its frame offers, and the other screens it
//! can go to, with the way Windows' own shortcut takes it there. That
//! shortcut goes from screen to screen, so its way is named only with two.

// -- Crate Imports --
use crate::platform::WindowMenuState;
use crate::ui::{AppMenuFacts, OtherScreen, Side, WindowBar};

/// A connected screen: its device name, its number, and where it begins
/// from the left.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct ScreenAt {
    pub(super) device: String,
    pub(super) number: usize,
    pub(super) left: i32,
}

/// Every one of `screens` but the one named `own`: the rows' facts, and in
/// the same order the devices they go to.
pub(super) fn other_screens(screens: &[ScreenAt], own: Option<&str>) -> (Vec<OtherScreen>, Vec<String>) {
    let is_own = |screen: &&ScreenAt| own.is_some_and(|own| own.eq_ignore_ascii_case(&screen.device));
    let from = screens.iter().find(is_own);
    let toward = |screen: &ScreenAt| {
        let from = from.filter(|_| screens.len() == 2)?;
        match screen.left.cmp(&from.left) {
            std::cmp::Ordering::Less => Some(Side::Left),
            std::cmp::Ordering::Equal => None,
            std::cmp::Ordering::Greater => Some(Side::Right),
        }
    };
    screens
        .iter()
        .filter(|screen| !is_own(screen))
        .map(|screen| (OtherScreen { number: screen.number, toward: toward(screen) }, screen.device.clone()))
        .unzip()
}

/// What a window lets Hexway do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Standing {
    /// It refused every call of a request before.
    pub(super) refused: bool,
    /// It takes Hexway's messages: it does not run as administrator.
    pub(super) accepts: bool,
}

/// The facts of a window in `state`, with the screens `others` to go to. A
/// hung window's ghost is Windows' own and takes no message of Hexway's, so
/// it is never taken for a window run as administrator.
pub(super) fn facts_of(state: WindowMenuState, standing: Standing, others: Vec<OtherScreen>) -> AppMenuFacts {
    let barred = match standing {
        _ if state.ghost => Some(WindowBar::NotResponding),
        Standing { refused: true, .. } => Some(WindowBar::Refused),
        _ if state.hung => Some(WindowBar::NotResponding),
        Standing { accepts: false, .. } => Some(WindowBar::Administrator),
        _ => None,
    };
    AppMenuFacts {
        maximized: state.maximized,
        can_minimize: state.can_minimize,
        can_maximize: state.can_maximize,
        can_size: state.can_size,
        barred,
        others,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ScreenAt, Standing, facts_of, other_screens};
    use crate::platform::WindowMenuState;
    use crate::ui::{OtherScreen, Side, WindowBar};

    fn screen(number: usize, left: i32) -> ScreenAt {
        ScreenAt { device: format!("\\\\.\\DISPLAY{number}"), number, left }
    }

    #[test]
    fn a_window_goes_to_every_screen_but_its_own() {
        let two = [screen(1, 0), screen(2, 1920)];
        let (rows, devices) = other_screens(&two, Some("\\\\.\\display1"));
        assert_eq!(rows, [OtherScreen { number: 2, toward: Some(Side::Right) }]);
        assert_eq!(devices, ["\\\\.\\DISPLAY2"]);
        let (rows, _) = other_screens(&two, Some("\\\\.\\DISPLAY2"));
        assert_eq!(rows, [OtherScreen { number: 1, toward: Some(Side::Left) }]);
        assert!(other_screens(&two[..1], Some("\\\\.\\DISPLAY1")).0.is_empty(), "one screen: nowhere to go");
    }

    #[test]
    fn windows_way_there_is_named_only_between_two_screens_side_by_side() {
        let three = [screen(1, 0), screen(2, 1920), screen(3, -1920)];
        let (rows, devices) = other_screens(&three, Some("\\\\.\\DISPLAY1"));
        assert!(rows.iter().all(|row| row.toward.is_none()));
        assert_eq!((rows.len(), devices.len()), (2, 2));
        let stacked = [screen(1, 0), screen(2, 0)];
        assert_eq!(other_screens(&stacked, Some("\\\\.\\DISPLAY1")).0[0].toward, None);
        assert_eq!(other_screens(&stacked, None).0.len(), 2, "a window on no known screen can go to any");
    }

    #[test]
    fn only_a_window_that_refused_loses_every_row_and_a_ghost_never_counts_as_one() {
        let well = WindowMenuState::default();
        let hung = WindowMenuState { hung: true, ..well };
        let ghost = WindowMenuState { ghost: true, ..hung };
        let barred = |state, refused, accepts| facts_of(state, Standing { refused, accepts }, Vec::new()).barred;
        assert_eq!(barred(well, false, true), None);
        assert_eq!(barred(well, false, false), Some(WindowBar::Administrator), "only the probe failed");
        assert_eq!(barred(well, true, false), Some(WindowBar::Refused));
        assert_eq!(barred(hung, false, true), Some(WindowBar::NotResponding));
        assert_eq!(barred(hung, false, false), Some(WindowBar::NotResponding));
        assert_eq!(barred(hung, true, false), Some(WindowBar::Refused));
        for (refused, accepts) in [(false, true), (false, false), (true, false)] {
            assert_eq!(barred(ghost, refused, accepts), Some(WindowBar::NotResponding), "{refused} {accepts}");
        }
    }
}
