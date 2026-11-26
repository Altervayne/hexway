//! Hexway's motion language: how each kind of surface arrives and leaves,
//! shared by every surface of that kind. An exit is always shorter than the
//! entry; panels settle a little back toward their bar as they fade, menus
//! and chips fade in place; nothing scales. Reduced motion keeps every fade
//! but a colour switch's crossfade, and moves nothing; with animations off
//! everything lands at once. A double-click on the button that opens a
//! surface opens it once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::render::{Easing, MotionScale, Timing};

/// How one kind of surface arrives and leaves: its entry, sliding in from
/// `enter_travel` DIPs toward where it opens from, and its exit, settling
/// `exit_travel` DIPs back that way.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MotionToken {
    pub enter: Timing,
    pub enter_travel: u8,
    pub exit: Timing,
    pub exit_travel: u8,
}

/// Start, the status panels, the hidden icons' face, a hive's capture and
/// naming, previews and the held picker.
pub const PANEL: MotionToken = MotionToken {
    enter: Timing::new(200, Easing::Decelerate),
    enter_travel: 8,
    exit: Timing::new(120, Easing::Accelerate),
    exit_travel: 4,
};

/// The window and bar menus, Win+X, a tray icon's menu, the watch and run
/// chip menus, a hive's card, and Start's own menus.
pub const MENU: MotionToken = MotionToken {
    enter: Timing::new(150, Easing::Decelerate),
    enter_travel: 4,
    exit: Timing::new(83, Easing::Accelerate),
    exit_travel: 0,
};

/// Win+X's "Shut down or sign out", sliding out sideways from its row; it
/// leaves with its menu, or on its own as a menu does.
pub const SUBMENU: MotionToken = MotionToken {
    enter: Timing::new(120, Easing::Decelerate),
    enter_travel: 4,
    exit: Timing::new(83, Easing::Accelerate),
    exit_travel: 0,
};

/// Hover cards, tips and the account's tips: a fade only.
pub const HOVER: MotionToken = MotionToken {
    enter: Timing::new(83, Easing::Linear),
    enter_travel: 0,
    exit: Timing::new(120, Easing::Accelerate),
    exit_travel: 0,
};

/// The run chip, notice chips, the volume chip and balloons.
pub const CHIP: MotionToken = MotionToken {
    enter: Timing::new(150, Easing::Decelerate),
    enter_travel: 4,
    exit: Timing::new(120, Easing::Accelerate),
    exit_travel: 0,
};

/// A screen tool's chrome over its frozen frame: a fade in place, while the
/// frame itself shows at once.
pub const INSTRUMENTS: MotionToken = MotionToken {
    enter: Timing::new(150, Easing::Decelerate),
    enter_travel: 0,
    exit: Timing::new(120, Easing::Accelerate),
    exit_travel: 0,
};

impl MotionToken {
    /// The entry's travel, in DIPs.
    pub fn enter_distance(self) -> f32 {
        f32::from(self.enter_travel)
    }

    /// The exit's travel, in DIPs.
    pub fn exit_distance(self) -> f32 {
        f32::from(self.exit_travel)
    }
}

/// How a window's last frame fades out over its next when the colours switch
/// between light and dark: as a hover card leaves, at full motion only.
/// Reduced motion and animations off switch at once.
pub fn palette_crossfade(motion_scale: MotionScale) -> Option<Timing> {
    (motion_scale == MotionScale::Full).then_some(HOVER.exit)
}

/// Whether a press on the button that opened a surface, at `now`, closes
/// it: not when it is a double-click's second press, within `double_click`
/// of the open at `opened_at`, while the surface still enters over `entry`,
/// so a double-click opens it once.
pub fn second_press_closes(opened_at: Option<Instant>, now: Instant, double_click: Duration, entry: Duration) -> bool {
    let Some(opened_at) = opened_at else {
        return true;
    };
    let since = now.saturating_duration_since(opened_at);
    since > double_click || since >= entry
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CHIP, HOVER, MENU, MotionToken, PANEL, SUBMENU, palette_crossfade, second_press_closes};
    use crate::render::{Easing, MotionScale};
    use std::time::{Duration, Instant};

    #[test]
    fn a_colour_switch_crossfades_at_full_motion_only() {
        let fade = palette_crossfade(MotionScale::Full).expect("a fade at full motion");
        assert_eq!((fade.duration.as_millis(), fade.delay), (120, Duration::ZERO), "a hover card's exit");
        assert_eq!(palette_crossfade(MotionScale::Reduced), None, "reduced: at once");
        assert_eq!(palette_crossfade(MotionScale::Off), None, "off: at once");
    }

    #[test]
    fn a_double_click_on_start_opens_it_once_and_a_later_press_closes_it() {
        let opened = Instant::now();
        let at = |milliseconds| opened + Duration::from_millis(milliseconds);
        let (double_click, entry) = (Duration::from_millis(500), PANEL.enter.duration);
        assert!(!second_press_closes(Some(opened), at(150), double_click, entry), "the second press of a double-click");
        assert!(second_press_closes(Some(opened), at(200), double_click, entry), "entered: a press closes it");
        assert!(second_press_closes(Some(opened), at(150), Duration::from_millis(100), entry), "past the double-click");
        assert!(second_press_closes(Some(opened), at(10), double_click, Duration::ZERO), "motion off: no entry to keep");
        assert!(second_press_closes(None, at(10), double_click, entry));
    }

    fn shape(token: MotionToken) -> ((u128, Easing, u8), (u128, Easing, u8)) {
        let millis = |timing: crate::render::Timing| timing.duration.as_millis();
        (
            (millis(token.enter), token.enter.easing, token.enter_travel),
            (millis(token.exit), token.exit.easing, token.exit_travel),
        )
    }

    #[test]
    fn each_kind_of_surface_has_nova_s_entry_and_exit() {
        use Easing::{Accelerate, Decelerate, Linear};
        assert_eq!(shape(PANEL), ((200, Decelerate, 8), (120, Accelerate, 4)));
        assert_eq!(shape(MENU), ((150, Decelerate, 4), (83, Accelerate, 0)));
        assert_eq!(shape(SUBMENU), ((120, Decelerate, 4), (83, Accelerate, 0)));
        assert_eq!(shape(HOVER), ((83, Linear, 0), (120, Accelerate, 0)));
        assert_eq!(shape(CHIP), ((150, Decelerate, 4), (120, Accelerate, 0)));
    }

    #[test]
    fn every_exit_is_shorter_than_its_entry_but_a_hover_s_and_none_waits() {
        for token in [PANEL, MENU, SUBMENU, CHIP] {
            assert!(token.exit.duration < token.enter.duration, "{token:?}");
        }
        for token in [PANEL, MENU, SUBMENU, HOVER, CHIP] {
            assert!(token.enter.delay.is_zero() && token.exit.delay.is_zero());
        }
    }
}
