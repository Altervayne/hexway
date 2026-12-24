//! Whether a ring may open now, and whether its keys can be heard.

// -- Crate Imports --
use crate::platform::{Foreground, ForeignWindow};

/// What forbids a ring, as things are at the press.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct OpenFacts {
    /// A module's own program.
    pub(super) module: bool,
    /// An app in exclusive fullscreen is in front: a top-most window would
    /// knock it out of that mode.
    pub(super) exclusive_fullscreen: bool,
    /// A screen tool's overlay shows or is about to, this program's or
    /// another's.
    pub(super) screen_tool: bool,
    /// The settings are recording a shortcut.
    pub(super) recording_shortcut: bool,
    pub(super) device_lost: bool,
    pub(super) displays_settling: bool,
    pub(super) quitting: bool,
}

/// Where each fact is read, faked in tests.
pub(super) trait GateDesk {
    fn is_module(&self) -> bool;
    fn exclusive_fullscreen(&self) -> bool;
    fn own_screen_tool(&self) -> bool;
    fn other_screen_tool(&self) -> bool;
    fn recording_shortcut(&self) -> bool;
    fn device_lost(&self) -> bool;
    fn displays_settling(&self) -> bool;
    fn quitting(&self) -> bool;
}

impl OpenFacts {
    /// The facts as `desk` has them now.
    pub(super) fn at(desk: &impl GateDesk) -> OpenFacts {
        OpenFacts {
            module: desk.is_module(),
            exclusive_fullscreen: desk.exclusive_fullscreen(),
            screen_tool: desk.own_screen_tool() || desk.other_screen_tool(),
            recording_shortcut: desk.recording_shortcut(),
            device_lost: desk.device_lost(),
            displays_settling: desk.displays_settling(),
            quitting: desk.quitting(),
        }
    }
}

/// Whether a ring opens. Presenting and a borderless fullscreen app forbid
/// nothing: the person asked for it.
pub(super) fn may_open(facts: OpenFacts) -> bool {
    facts == OpenFacts::default()
}

/// Whether the ring hears its keys over `front`. Over a window run as
/// administrator Windows tells a hook nothing, and reads the shortcut as
/// already up: the ring is then picked by the mouse alone.
pub(super) fn hears_keys(front: Foreground, window: Option<ForeignWindow>, accepts: impl FnOnce(ForeignWindow) -> bool) -> bool {
    match (front, window) {
        (Foreground::Window(_), Some(window)) => accepts(window),
        _ => true,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GateDesk, OpenFacts, hears_keys, may_open};
    use crate::platform::{Foreground, ForeignWindow};

    /// A desk where only the thing named here is so.
    struct Desk(&'static str);

    impl GateDesk for Desk {
        fn is_module(&self) -> bool {
            self.0 == "module"
        }

        fn exclusive_fullscreen(&self) -> bool {
            self.0 == "exclusive fullscreen"
        }

        fn own_screen_tool(&self) -> bool {
            self.0 == "own tool"
        }

        fn other_screen_tool(&self) -> bool {
            self.0 == "other tool"
        }

        fn recording_shortcut(&self) -> bool {
            self.0 == "recording"
        }

        fn device_lost(&self) -> bool {
            self.0 == "device"
        }

        fn displays_settling(&self) -> bool {
            self.0 == "displays"
        }

        fn quitting(&self) -> bool {
            self.0 == "quitting"
        }
    }

    #[test]
    fn each_thing_the_desk_says_is_a_fact_of_its_own_and_forbids_a_ring() {
        let free = OpenFacts::default();
        assert_eq!(OpenFacts::at(&Desk("nothing")), free);
        assert!(may_open(free));
        for (thing, facts) in [
            ("module", OpenFacts { module: true, ..free }),
            ("exclusive fullscreen", OpenFacts { exclusive_fullscreen: true, ..free }),
            ("own tool", OpenFacts { screen_tool: true, ..free }),
            ("other tool", OpenFacts { screen_tool: true, ..free }),
            ("recording", OpenFacts { recording_shortcut: true, ..free }),
            ("device", OpenFacts { device_lost: true, ..free }),
            ("displays", OpenFacts { displays_settling: true, ..free }),
            ("quitting", OpenFacts { quitting: true, ..free }),
        ] {
            assert_eq!(OpenFacts::at(&Desk(thing)), facts, "{thing}");
            assert!(!may_open(facts), "{thing}");
        }
    }

    #[test]
    fn only_a_window_that_refuses_hexway_s_messages_keeps_the_keys_from_the_ring() {
        let window = Some(ForeignWindow::for_test(7, 1));
        assert!(!hears_keys(Foreground::Window(7), window, |_| false), "run as administrator");
        assert!(hears_keys(Foreground::Window(7), window, |_| true));
        assert!(hears_keys(Foreground::Window(7), None, |_| false), "gone meanwhile");
        assert!(hears_keys(Foreground::Hexway, None, |_| false));
        assert!(hears_keys(Foreground::Nothing, None, |_| false));
    }
}
