//! The check after a click on a pinned button that switched to a window
//! nobody can see: hidden, cloaked, sized to nothing, off every screen or
//! fully transparent, whatever Win32 says. Such a window can be listed when
//! its app asked Explorer, not Hexway, to keep it off the taskbar; the switch
//! then shows nothing, so the pin is launched shortly after unless something
//! a person can see came forward first. What is read is the window a switch
//! brings forward (its last active popup or owned window), so an owner window
//! sized to nothing over a real form never counts. Only a plain click on a pin
//! that runs with nothing to ask is checked. A minimized window never is,
//! since its restore is under way, and neither is one that shows, so a slow
//! but real restore never launches a second copy. A window the check gave up
//! on is kept off the bars until it is gone or reads as shown.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::clicks::{ClickAct, ClickButton, ClickInput};
use crate::platform::{ForeignWindow, WindowPresence};

/// A click's switch still waiting to show, on the bar `Bar`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ClickCheck<Bar> {
    /// The button clicked.
    pub(in crate::app) key: u64,
    /// The id of the pin it stands for.
    pub(in crate::app) pin: String,
    pub(in crate::app) bar: Bar,
    /// The listed window the click switched to or minimized; it carries its
    /// process.
    pub(in crate::app) window: ForeignWindow,
    /// The click minimized the window rather than switching to it.
    pub(in crate::app) minimized: bool,
    pub(in crate::app) armed_at: Instant,
}

/// What the check keeps between clicks, on the bars `Bar`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct ClickNet<Bar> {
    pub(in crate::app) check: Option<ClickCheck<Bar>>,
    /// The button whose fallback launch ran last.
    pub(in crate::app) fallback: Option<u64>,
    /// Windows the check gave up on, kept off the bars.
    pub(in crate::app) ghosts: Vec<ForeignWindow>,
    /// The pin record of the new-window or fallback launch under way: its run
    /// opens the pin, never switches to a window it already has.
    pub(in crate::app) fresh_run: Option<String>,
}

impl<Bar> Default for ClickNet<Bar> {
    fn default() -> Self {
        ClickNet { check: None, fallback: None, ghosts: Vec::new(), fresh_run: None }
    }
}

impl<Bar> ClickNet<Bar> {
    /// Whether `window` is kept off the bars.
    pub(in crate::app) fn hides(&self, window: ForeignWindow) -> bool {
        self.ghosts.contains(&window)
    }

    /// Whether a window may be chosen to switch to: listed, and never one
    /// the check gave up on.
    pub(in crate::app) fn switchable(&self, listed: bool, window: ForeignWindow) -> bool {
        listed && !self.hides(window)
    }

    /// The window a run switches to among `candidates` (each listed or not,
    /// with when it last came forward): the latest one that is switchable.
    pub(in crate::app) fn running_pick(
        &self,
        candidates: impl IntoIterator<Item = (ForeignWindow, bool, u64)>,
    ) -> Option<isize> {
        let switchable = candidates.into_iter().filter(|(window, listed, _)| self.switchable(*listed, *window));
        switchable.max_by_key(|(_, _, last_active)| *last_active).map(|(window, _, _)| window.bits())
    }

    /// The fresh run's record, taken: it serves one run only.
    pub(in crate::app) fn take_fresh(&mut self) -> Option<String> {
        self.fresh_run.take()
    }

    /// Forget the fallback launch once it no longer starts (`pending`).
    pub(in crate::app) fn settle_fallback(&mut self, pending: impl Fn(u64) -> bool) {
        self.fallback = self.fallback.filter(|key| pending(*key));
    }
}

/// Whether nothing of a window can be seen, minimized or not: hidden,
/// cloaked, sized to nothing, off every screen, or layered with an alpha of
/// zero.
pub(in crate::app) fn unseeable(presence: &WindowPresence) -> bool {
    !presence.visible
        || presence.cloaked
        || presence.width <= 0
        || presence.height <= 0
        || !presence.on_screen
        || presence.layered_transparent
}

/// Whether a window shows to a person: there, not minimized, and seeable.
pub(in crate::app) fn shows(presence: Option<WindowPresence>) -> bool {
    presence.is_some_and(|presence| !presence.minimized && !unseeable(&presence))
}

/// Whether a click is plain: the primary button with no key held.
pub(in crate::app) fn plain_click(input: ClickInput) -> bool {
    input.button == ClickButton::Primary && !input.control && !input.shift
}

/// A click on a button, as the check reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct NetClick {
    pub(in crate::app) act: ClickAct,
    /// No modifier held, the primary button or a plain Win+number.
    pub(in crate::app) plain: bool,
    /// The button stands for a pin.
    pub(in crate::app) pinned: bool,
    /// The button's fallback launch is still starting.
    pub(in crate::app) starting: bool,
}

/// What a click the check covers found.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Arming {
    /// The window shows nothing: the check waits.
    Armed,
    Shows,
    Minimized,
    /// The button's fallback launch is still starting.
    Starting,
    /// The pin asks before it runs, and a question never appears unasked.
    Asks,
}

/// What the check makes of `click`, with `target` the presence of the window
/// the switch brings forward, read right after it (or before a minimize);
/// `asks` is asked only for a target nobody can see. `None` for a click it
/// does not cover: an unpinned button, a modifier or the middle button, any
/// act but a switch or a minimize, or a window gone.
pub(in crate::app) fn arming(
    click: NetClick,
    target: Option<WindowPresence>,
    asks: impl FnOnce() -> bool,
) -> Option<Arming> {
    let switch = matches!(click.act, ClickAct::Activate(_) | ClickAct::Minimize(_));
    if !click.pinned || !click.plain || !switch {
        return None;
    }
    let target = target?;
    Some(if target.minimized {
        Arming::Minimized
    } else if !unseeable(&target) {
        Arming::Shows
    } else if click.starting {
        Arming::Starting
    } else if asks() {
        Arming::Asks
    } else {
        Arming::Armed
    })
}

/// Whether a plain launch from a button waits instead: the button's fallback
/// launch is still `starting`, and a second one would open a second copy.
pub(in crate::app) fn held_by_fallback(starting: bool, plain: bool, act: ClickAct) -> bool {
    starting && plain && matches!(act, ClickAct::Launch { .. })
}

/// Whether the check a button held survives a click on a button: only a
/// click on that same button (`same_key`) that does nothing, a double-click's
/// second.
pub(in crate::app) fn keeps_check(same_key: bool, act: ClickAct) -> bool {
    same_key && act == ClickAct::Nothing
}

/// The check after a click: the one it armed, else the `earlier` one when the
/// click `keeps` it, else none.
pub(in crate::app) fn next_check<Check>(earlier: Option<Check>, keeps: bool, armed: Option<Check>) -> Option<Check> {
    armed.or(earlier.filter(|_| keeps))
}

/// Something that happened while the check waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum NetEvent {
    /// Windows came forward; `counts` says one counts (`counts_forward`).
    CameForward { counts: bool },
    /// A window flashed; `of_slot` says it is the checked window or another of
    /// its button: a refused switch to it shows.
    Flashed { of_slot: bool },
    /// A press on a bar: `second_click` when it is on the check's own bar
    /// within the double-click time, the second press of a double-click.
    BarPress { second_click: bool },
    /// Another window button was clicked.
    OtherClick,
    StartOpened,
}

/// Whether a window that came forward counts against the check: another
/// window of the button (`of_slot`), or one that `shows` which, after a
/// minimize (`after_minimize`), is of the minimized window's own process
/// (`own_process`), since Windows hands the foreground on by itself.
pub(in crate::app) fn counts_forward(after_minimize: bool, shows: bool, own_process: bool, of_slot: bool) -> bool {
    of_slot || (shows && (own_process || !after_minimize))
}

/// Whether `event` ends the check: the app showed itself, or the person
/// moved on.
pub(in crate::app) fn clears(event: NetEvent) -> bool {
    match event {
        NetEvent::CameForward { counts } => counts,
        NetEvent::Flashed { of_slot } => of_slot,
        NetEvent::BarPress { second_click } => !second_click,
        NetEvent::OtherClick | NetEvent::StartOpened => true,
    }
}

/// Whether a press `since` the check armed, on its own bar or not
/// (`same_bar`), is a double-click's second.
pub(in crate::app) fn second_click(same_bar: bool, since: Duration, double_click: Duration) -> bool {
    same_bar && since <= double_click
}

/// What the check reads at its deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct DeadlineFacts {
    /// The window a switch to the checked one brings forward, now.
    pub(in crate::app) target: Option<WindowPresence>,
    /// The window in front is of the checked window's process and shows.
    pub(in crate::app) front_of_process_shows: bool,
    /// Another window of the button shows.
    pub(in crate::app) slot_window_shows: bool,
}

/// Whether the check launches the pin at its deadline: only while nothing of
/// the app shows, neither the target nor a window of its own in front nor
/// another window of the button.
pub(in crate::app) fn fires(facts: DeadlineFacts) -> bool {
    !shows(facts.target) && !facts.front_of_process_shows && !facts.slot_window_shows
}

/// Whether a window the check gave up on stays off the bars, after an event
/// that marked it (`marked`) or not: until it is gone or reads as shown.
pub(in crate::app) fn keeps_ghost(marked: bool, presence: Option<WindowPresence>) -> bool {
    !marked || (presence.is_some() && !shows(presence))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        Arming, ClickNet, DeadlineFacts, NetClick, NetEvent, arming, clears, counts_forward, fires, held_by_fallback,
        keeps_check, keeps_ghost, next_check, plain_click, second_click,
    };
    use crate::app::windows::click_trace::NetLine;
    use crate::app::windows::clicks::{ClickAct, ClickButton, ClickInput};
    use crate::platform::{ForeignWindow, WindowPresence};
    use std::cell::Cell;
    use std::time::Duration;

    const PLAIN: ClickInput = ClickInput {
        button: ClickButton::Primary,
        control: false,
        shift: false,
    };

    /// A window a person sees.
    const SHOWN: WindowPresence = WindowPresence {
        visible: true,
        cloaked: false,
        minimized: false,
        on_screen: true,
        width: 800,
        height: 600,
        layered_transparent: false,
    };

    /// A window Win32 calls visible that shows nothing.
    const GHOST: WindowPresence = WindowPresence { on_screen: false, width: 0, height: 0, ..SHOWN };

    fn pinned(act: ClickAct) -> NetClick {
        NetClick { act, plain: true, pinned: true, starting: false }
    }

    fn arms(click: NetClick, target: Option<WindowPresence>) -> Option<Arming> {
        arming(click, target, || false)
    }

    #[test]
    fn a_hidden_zero_sized_off_screen_or_transparent_window_arms() {
        let ghosts = [
            WindowPresence { visible: false, ..SHOWN },
            WindowPresence { cloaked: true, ..SHOWN },
            WindowPresence { width: 0, ..SHOWN },
            WindowPresence { height: 0, ..SHOWN },
            WindowPresence { on_screen: false, ..SHOWN },
            WindowPresence { layered_transparent: true, ..SHOWN },
        ];
        for ghost in ghosts {
            assert_eq!(arms(pinned(ClickAct::Activate(7)), Some(ghost)), Some(Arming::Armed), "{ghost:?}");
            assert_eq!(arms(pinned(ClickAct::Minimize(7)), Some(ghost)), Some(Arming::Armed), "{ghost:?}");
        }
    }

    #[test]
    fn a_window_that_shows_or_is_minimized_never_arms() {
        assert_eq!(arms(pinned(ClickAct::Activate(7)), Some(SHOWN)), Some(Arming::Shows));
        let minimized = WindowPresence { minimized: true, on_screen: false, width: 160, height: 28, ..SHOWN };
        assert_eq!(arms(pinned(ClickAct::Activate(7)), Some(minimized)), Some(Arming::Minimized));
        let hidden_minimized = WindowPresence { visible: false, ..minimized };
        assert_eq!(arms(pinned(ClickAct::Activate(7)), Some(hidden_minimized)), Some(Arming::Minimized));
    }

    #[test]
    fn an_owner_sized_to_nothing_over_a_real_form_never_arms_and_a_lone_ghost_does() {
        // The switch brings forward the owner's last active popup: the form,
        // which shows, though the listed owner reads 0x0.
        assert_eq!(arms(pinned(ClickAct::Activate(7)), Some(SHOWN)), Some(Arming::Shows));
        // A ghost with nothing owned is its own target.
        assert_eq!(arms(pinned(ClickAct::Activate(7)), Some(GHOST)), Some(Arming::Armed));
        let form_in_front = DeadlineFacts { target: Some(GHOST), front_of_process_shows: true, slot_window_shows: false };
        assert!(!fires(form_in_front), "a window of the app in front that shows");
        let ghost_in_front = DeadlineFacts { target: Some(GHOST), front_of_process_shows: false, slot_window_shows: false };
        assert!(fires(ghost_in_front), "the ghost itself in front shows nothing");
    }

    #[test]
    fn the_ask_is_read_only_for_a_target_nobody_can_see_and_an_asking_pin_never_arms() {
        let asked = Cell::new(false);
        let ask = || {
            asked.set(true);
            true
        };
        assert_eq!(arming(pinned(ClickAct::Activate(7)), Some(SHOWN), ask), Some(Arming::Shows));
        assert!(!asked.get(), "a window that shows never reads the ask");
        let asking = arming(pinned(ClickAct::Activate(7)), Some(GHOST), || true);
        assert_eq!(asking, Some(Arming::Asks));
        let line = NetLine::NotArmed { bits: 0x7, arming: Arming::Asks }.to_string();
        assert_eq!(line, "click check: not armed on 7: the pin asks before it runs");
    }

    #[test]
    fn only_a_plain_click_on_a_pin_that_switches_or_minimizes_is_covered() {
        let unpinned = NetClick { pinned: false, ..pinned(ClickAct::Activate(7)) };
        assert_eq!(arms(unpinned, Some(GHOST)), None);
        let modified = NetClick { plain: false, ..pinned(ClickAct::Activate(7)) };
        assert_eq!(arms(modified, Some(GHOST)), None);
        for act in [ClickAct::Nothing, ClickAct::OpenPicker, ClickAct::Launch { elevated: false }] {
            assert_eq!(arms(pinned(act), Some(GHOST)), None);
        }
        assert_eq!(arms(pinned(ClickAct::Activate(7)), None), None, "a window gone");
        assert!(plain_click(PLAIN));
        for input in [
            ClickInput { control: true, ..PLAIN },
            ClickInput { shift: true, ..PLAIN },
            ClickInput { button: ClickButton::Middle, ..PLAIN },
        ] {
            assert!(!plain_click(input));
        }
    }

    #[test]
    fn while_the_fallback_launch_starts_a_click_neither_arms_nor_launches_again() {
        let starting = NetClick { starting: true, ..pinned(ClickAct::Activate(7)) };
        assert_eq!(arms(starting, Some(GHOST)), Some(Arming::Starting));
        assert!(held_by_fallback(true, true, ClickAct::Launch { elevated: false }));
        assert!(!held_by_fallback(true, false, ClickAct::Launch { elevated: false }), "a new window on purpose");
        assert!(!held_by_fallback(false, true, ClickAct::Launch { elevated: false }));
        assert!(!held_by_fallback(true, true, ClickAct::Activate(7)));
    }

    #[test]
    fn a_do_nothing_click_on_the_same_button_keeps_the_check_and_a_new_one_replaces_it() {
        assert!(keeps_check(true, ClickAct::Nothing), "a double-click's second");
        assert!(!keeps_check(false, ClickAct::Nothing));
        assert!(!keeps_check(true, ClickAct::Activate(7)));
        assert_eq!(next_check(Some("old"), true, None), Some("old"));
        assert_eq!(next_check(Some("old"), true, Some("new")), Some("new"), "re-arming replaces it");
        assert_eq!(next_check(Some("old"), false, Some("new")), Some("new"));
        assert_eq!(next_check(Some("old"), false, None), None);
        assert_eq!(next_check::<&str>(None, false, None), None);
    }

    #[test]
    fn a_window_of_the_app_or_the_button_coming_forward_or_flashing_clears_the_check() {
        assert!(counts_forward(false, true, false, false), "after a switch, any window that shows");
        assert!(!counts_forward(false, false, true, false), "a window nobody sees never counts");
        assert!(!counts_forward(true, true, false, false), "the next window Windows hands the foreground to");
        assert!(counts_forward(true, true, true, false));
        assert!(counts_forward(true, false, false, true), "another window of the button");
        assert!(clears(NetEvent::CameForward { counts: true }));
        assert!(!clears(NetEvent::CameForward { counts: false }));
        assert!(clears(NetEvent::Flashed { of_slot: true }));
        assert!(!clears(NetEvent::Flashed { of_slot: false }));
        assert!(clears(NetEvent::OtherClick));
        assert!(clears(NetEvent::StartOpened));
    }

    #[test]
    fn a_bar_press_clears_the_check_unless_it_is_a_double_clicks_second() {
        let double_click = Duration::from_millis(500);
        let quick = second_click(true, Duration::from_millis(200), double_click);
        assert!(quick);
        assert!(!clears(NetEvent::BarPress { second_click: quick }));
        assert!(!second_click(false, Duration::from_millis(200), double_click), "another bar");
        let late = second_click(true, Duration::from_millis(700), double_click);
        assert!(clears(NetEvent::BarPress { second_click: late }));
    }

    #[test]
    fn the_deadline_fires_only_while_nothing_of_the_app_shows() {
        let facts = |target| DeadlineFacts { target, front_of_process_shows: false, slot_window_shows: false };
        assert!(!fires(facts(Some(SHOWN))), "it showed, slowly");
        assert!(fires(facts(Some(GHOST))));
        assert!(fires(facts(Some(WindowPresence { layered_transparent: true, ..SHOWN }))));
        assert!(fires(facts(Some(WindowPresence { minimized: true, ..SHOWN }))), "the ghost the click minimized");
        assert!(fires(facts(None)), "the window went and nothing came");
        assert!(!fires(DeadlineFacts { slot_window_shows: true, ..facts(Some(GHOST)) }), "another window of the button");
    }

    #[test]
    fn a_ghost_stays_off_the_bars_until_it_is_gone_or_reads_as_shown() {
        assert!(keeps_ghost(false, None), "an event about another window");
        assert!(keeps_ghost(true, Some(GHOST)));
        assert!(keeps_ghost(true, Some(WindowPresence { minimized: true, ..SHOWN })));
        assert!(!keeps_ghost(true, Some(SHOWN)), "it showed");
        assert!(!keeps_ghost(true, None), "it is gone");
        let mut net = ClickNet::<u8>::default();
        let ghost = ForeignWindow::for_test(0x30, 4);
        net.ghosts.push(ghost);
        assert!(net.hides(ghost));
        assert!(!net.hides(ForeignWindow::for_test(0x30, 5)), "a handle used again by another process");
    }

    #[test]
    fn after_a_fallback_a_run_never_switches_back_to_the_ghost() {
        let (ghost, real) = (ForeignWindow::for_test(0x30, 4), ForeignWindow::for_test(0x40, 4));
        let mut net = ClickNet::<u8>::default();
        net.ghosts.push(ghost);
        // The fallback showed Discord: a run switches to its real window.
        assert_eq!(net.running_pick([(ghost, true, 9), (real, true, 5)]), Some(0x40));
        // Closed to the tray, the real window left the list: nothing to
        // switch to, so the plain click's run launches.
        assert_eq!(net.running_pick([(ghost, true, 9), (real, false, 5)]), None);
        assert!(!net.switchable(true, ghost));
        // Once the ghost shows it is a window like any other.
        net.ghosts.clear();
        assert_eq!(net.running_pick([(ghost, true, 9), (real, false, 5)]), Some(0x30));
    }

    #[test]
    fn the_fresh_run_serves_one_run_and_the_fallback_ends_with_its_launch() {
        let mut net = ClickNet::<u8> { fresh_run: Some("pin.discord".to_owned()), ..ClickNet::default() };
        assert_eq!(net.take_fresh().as_deref(), Some("pin.discord"));
        assert_eq!(net.take_fresh(), None, "a run answered later never inherits it");
        net.fallback = Some(7);
        net.settle_fallback(|key| key == 7);
        assert_eq!(net.fallback, Some(7), "still starting");
        net.settle_fallback(|_| false);
        assert_eq!(net.fallback, None, "its window appeared or the wait ended");
    }

    #[test]
    fn the_fired_line_says_the_launch_was_a_fallback() {
        let line = NetLine::Fired { pin: "discord" }.to_string();
        assert!(line.contains("launching pin discord"));
        assert!(line.ends_with("launched as a fallback: the window it switched to never showed"));
        assert_eq!(
            NetLine::Cleared(NetEvent::Flashed { of_slot: true }).to_string(),
            "click check: cleared by a flash of the button's window"
        );
    }
}
