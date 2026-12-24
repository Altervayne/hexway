//! A bar pushed off its edge while Hexway holds the Windows taskbar, and what
//! the looks at the bands do about it. A taskbar window hidden before
//! Explorer released its strip can keep reserving that strip: the bars on
//! that edge then negotiate their bands above a strip nobody sees, and the
//! work area agrees with them, so renegotiating lands them in the same place.
//! A look finds such an edge, names what lies under the bars, and picks the
//! step due: at the first look, auto-hide is set again exactly as Hexway
//! applied it; at the second, the hidden window is shown for at most 2 s so
//! Explorer looks at it again. Each step runs once per window and Explorer
//! process in a hold, only for a hold that turned auto-hide on and while it
//! still reads as applied. A bar counts as pushed only while the shell would
//! still refuse it its band flush with the edge. Only a hidden window of the
//! held Explorer reaching as far in as the bars were pushed is repaired;
//! anything else is only said. Pure: the rectangles, the windows and the
//! shell's answers come in.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::band_check::{depths, work_depth};
use crate::config::{DockEdge, Hold};
use crate::platform::{EXEMPT_LIMIT, ScreenRectangle, TaskbarWindowFacts};

/// How far a hidden taskbar window's reach may differ from the push, in
/// pixels, and still be what pushed the bars.
pub(in crate::app) const PUSH_TOLERANCE: i32 = 2;
/// The longest a hidden taskbar window shows on purpose.
pub(in crate::app) const SHOW_LIMIT: Duration = EXEMPT_LIMIT;
/// How often a window shown on purpose is looked at.
pub(in crate::app) const SHOW_POLL: Duration = Duration::from_millis(100);

/// The docked bars on one edge of one screen, as a look reads them.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct EdgeBands<'a> {
    pub(in crate::app) edge: DockEdge,
    pub(in crate::app) monitor: ScreenRectangle,
    pub(in crate::app) work_area: ScreenRectangle,
    /// The windows of the bars on that edge.
    pub(in crate::app) bars: &'a [ScreenRectangle],
}

/// How far in from the edge the outermost bar starts, when the bars are
/// pushed: Hexway holds the taskbar (`held`), the outermost bar does not
/// sit on the edge, the work area starts at the innermost bar's inner edge,
/// so the shell agrees with the raised band, and `shell_pushes` says the
/// shell would still not grant the outermost bar, by its index in the bars,
/// its band flush with the edge: a band of Hexway's left where it was after
/// Explorer let go is not a push. `shell_pushes` is asked only when all
/// else holds. `None` otherwise.
pub(in crate::app) fn push_of(
    bands: &EdgeBands<'_>,
    held: bool,
    shell_pushes: impl FnOnce(usize) -> bool,
) -> Option<i32> {
    if !held {
        return None;
    }
    let reaches = bands.bars.iter().map(|bar| depths(bands.edge, *bar, bands.monitor));
    let (outer_index, outermost) = reaches.clone().map(|(outer, _)| outer).enumerate().min_by_key(|(_, outer)| *outer)?;
    let innermost = reaches.map(|(_, inner)| inner).max()?;
    let agreed = work_depth(bands.edge, bands.monitor, bands.work_area) == innermost;
    (outermost > 0 && agreed && shell_pushes(outer_index)).then_some(outermost)
}

/// Whether a repair step may run for the hold `hold`, auto-hide reading
/// `live` now. Only a hold that changed the state: when auto-hide was
/// already the person's own, a push cannot be the race the steps answer,
/// and setting it again could only overwrite a newer choice of theirs. And
/// only while the state reads as Hexway applied it; while Hexway's tray is
/// first the shell answers for it and the state reads as unknown, which
/// does not stop a step.
pub(in crate::app) fn steps_allowed(live: Option<u32>, hold: &Hold) -> bool {
    hold.before != hold.applied && live.is_none_or(|live| live == hold.applied)
}

/// What lies under the bars of a pushed edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum Occupant {
    /// A hidden taskbar window, `window` of the Explorer process `process`,
    /// reaching as far in as the bars were pushed: the strip it kept.
    HiddenTaskbar { window: isize, process: u32 },
    /// A hidden taskbar window slid to its auto-hidden sliver.
    HiddenSlid,
    /// A shown taskbar window: the re-hide's to hide.
    ShownTaskbar,
    /// Nothing of the taskbar's explains the push.
    Unknown,
}

/// What lies under the bars of `edge`, pushed `push` pixels in, among the
/// taskbar windows of that screen.
pub(in crate::app) fn occupant_of(edge: DockEdge, push: i32, taskbars: &[TaskbarWindowFacts]) -> Occupant {
    let on_edge: Vec<&TaskbarWindowFacts> = taskbars.iter().filter(|taskbar| taskbar.edge == edge).collect();
    if on_edge.iter().any(|taskbar| taskbar.visible) {
        return Occupant::ShownTaskbar;
    }
    if let Some(kept) = on_edge.iter().find(|taskbar| (taskbar.depth - push).abs() <= PUSH_TOLERANCE) {
        return Occupant::HiddenTaskbar { window: kept.window, process: kept.process };
    }
    if on_edge.iter().any(|taskbar| taskbar.slid()) {
        return Occupant::HiddenSlid;
    }
    Occupant::Unknown
}

/// The step a look runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum RepairStep {
    Nothing,
    /// Set auto-hide again as the hold applied it.
    SetStateAgain,
    /// Show the hidden taskbar window `window` of `process` on purpose.
    ShowTaskbar { window: isize, process: u32 },
}

/// A taskbar window by its handle bits and its Explorer process.
type WindowKey = (isize, u32);

/// What the steps have spent in the current hold, and what was said.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct RepairBudget {
    /// The hold and the Explorer process the budget counts for.
    key: Option<(Hold, u32)>,
    set_again: Vec<WindowKey>,
    shown: Vec<WindowKey>,
    /// A push was said in this hold.
    said: bool,
    /// A step ran and the looks have not yet said how it ended.
    stepped: bool,
}

impl RepairBudget {
    /// Count for the hold `hold` of the Explorer process `explorer`: a new
    /// hold, a hold given back or a restarted Explorer starts over.
    pub(in crate::app) fn follow(&mut self, hold: Option<Hold>, explorer: Option<u32>) {
        let key = hold.zip(explorer);
        if key != self.key {
            *self = RepairBudget { key, ..RepairBudget::default() };
        }
    }

    /// Whether this is the first push said in the hold; it is said from now.
    pub(in crate::app) fn first_said(&mut self) -> bool {
        !std::mem::replace(&mut self.said, true)
    }

    /// Whether a step ran that no look has said the end of; it is said from
    /// now.
    pub(in crate::app) fn take_stepped(&mut self) -> bool {
        std::mem::take(&mut self.stepped)
    }

    /// The step due at the look `look`, 0 being the first, for what lies
    /// under every pushed edge. Only the windows of the held Explorer
    /// process `explorer` are repaired: another's are not Hexway's to show,
    /// and with none held nothing is.
    pub(in crate::app) fn step(&mut self, look: usize, occupants: &[Occupant], explorer: Option<u32>) -> RepairStep {
        let mut hidden = occupants.iter().filter_map(|occupant| match occupant {
            Occupant::HiddenTaskbar { window, process } if Some(*process) == explorer => Some((*window, *process)),
            _ => None,
        });
        let step = match look {
            0 => {
                let fresh: Vec<WindowKey> = hidden.filter(|key| !self.set_again.contains(key)).collect();
                self.set_again.extend(&fresh);
                if fresh.is_empty() { RepairStep::Nothing } else { RepairStep::SetStateAgain }
            }
            1 => match hidden.find(|key| !self.shown.contains(key)) {
                Some((window, process)) => {
                    self.shown.push((window, process));
                    RepairStep::ShowTaskbar { window, process }
                }
                None => RepairStep::Nothing,
            },
            _ => RepairStep::Nothing,
        };
        self.stepped |= step != RepairStep::Nothing;
        step
    }
}

/// Why a window shown on purpose is hidden again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ShowEnd {
    /// Explorer let its strip go.
    Released,
    /// It slid to its auto-hidden sliver.
    Slid,
    /// It is gone, or its screen is.
    Gone,
    /// It showed for the longest it may.
    Bound,
    /// The hold ended meanwhile: nothing is hidden again.
    HoldEnded,
}

/// Whether the window shown on purpose `since` ago is hidden again now,
/// Hexway still holding the taskbar (`held`), the window read as `window`,
/// `None` once it or its screen is gone, its strip `released` as the shell's
/// answer to a bar's query, or the work area, says.
pub(in crate::app) fn show_end(
    held: bool,
    window: Option<&TaskbarWindowFacts>,
    released: bool,
    since: Duration,
) -> Option<ShowEnd> {
    match window {
        _ if !held => Some(ShowEnd::HoldEnded),
        None => Some(ShowEnd::Gone),
        Some(window) if window.slid() => Some(ShowEnd::Slid),
        Some(_) if released => Some(ShowEnd::Released),
        _ if since >= SHOW_LIMIT => Some(ShowEnd::Bound),
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        EdgeBands, Occupant, RepairBudget, RepairStep, SHOW_LIMIT, SHOW_POLL, ShowEnd, occupant_of, push_of, show_end,
        steps_allowed,
    };
    use crate::config::{DockEdge, Hold};
    use crate::platform::{ScreenRectangle, TaskbarWindowFacts, window_over};
    use std::time::Duration;

    fn rect(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    /// The secondary screen, right of a 1920 x 1080 main one.
    const SCREEN: ScreenRectangle = ScreenRectangle { left: 1920, top: 0, right: 3840, bottom: 1080 };

    /// A window reaching `depth` in from `edge` of `SCREEN`, 48 thick.
    fn band(edge: DockEdge, depth: i32) -> ScreenRectangle {
        let ScreenRectangle { left, top, right, bottom } = SCREEN;
        match edge {
            DockEdge::Bottom => rect(left, bottom - depth, right, bottom - depth + 48),
            DockEdge::Top => rect(left, top + depth - 48, right, top + depth),
            DockEdge::Left => rect(left + depth - 48, top, left + depth, bottom),
            DockEdge::Right => rect(right - depth, top, right - depth + 48, bottom),
        }
    }

    /// The work area with `depth` taken from `edge`.
    fn work(edge: DockEdge, depth: i32) -> ScreenRectangle {
        let mut area = SCREEN;
        match edge {
            DockEdge::Bottom => area.bottom -= depth,
            DockEdge::Top => area.top += depth,
            DockEdge::Left => area.left += depth,
            DockEdge::Right => area.right -= depth,
        }
        area
    }

    /// The push of `bars`, the shell still pushing the outermost.
    fn pushed(edge: DockEdge, bars: &[ScreenRectangle], work_depth: i32, held: bool) -> Option<i32> {
        push_of(&EdgeBands { edge, monitor: SCREEN, work_area: work(edge, work_depth), bars }, held, |_| true)
    }

    #[test]
    fn a_band_the_shell_would_grant_flush_again_is_not_a_push_and_the_shell_is_asked_last() {
        let bars = [band(DockEdge::Bottom, 144), band(DockEdge::Bottom, 96)];
        let bands = EdgeBands { edge: DockEdge::Bottom, monitor: SCREEN, work_area: work(DockEdge::Bottom, 144), bars: &bars };
        let mut asked = Vec::new();
        assert_eq!(push_of(&bands, true, |index| { asked.push(index); false }), None, "Explorer let go: stale, not pushed");
        assert_eq!(asked, [1], "about the outermost bar");
        assert_eq!(push_of(&bands, true, |_| true), Some(48));
        let mut asked = false;
        let flush = [band(DockEdge::Bottom, 48)];
        let healthy = EdgeBands { bars: &flush, work_area: work(DockEdge::Bottom, 48), ..bands };
        assert_eq!(push_of(&healthy, true, |_| { asked = true; true }), None);
        assert_eq!(push_of(&bands, false, |_| { asked = true; true }), None);
        assert!(!asked, "a bar on its edge, or no hold, asks the shell nothing");
    }

    const EDGES: [DockEdge; 4] = [DockEdge::Bottom, DockEdge::Top, DockEdge::Left, DockEdge::Right];

    #[test]
    fn a_pushed_bar_whose_window_reaches_past_its_band_is_found_by_the_band_on_every_edge() {
        for edge in EDGES {
            let window = window_over(edge, band(edge, 96), 40);
            assert_eq!(pushed(edge, &[window_over(edge, window, -40)], 96, true), Some(48), "{edge:?}");
            assert_eq!(pushed(edge, &[window], 96, true), None, "{edge:?}: by its window the push is missed");
        }
    }

    #[test]
    fn a_bar_raised_by_a_strip_the_shell_agrees_with_is_pushed_on_every_edge() {
        for edge in EDGES {
            assert_eq!(pushed(edge, &[band(edge, 96)], 96, true), Some(48), "{edge:?}");
            assert_eq!(pushed(edge, &[band(edge, 96)], 96, false), None, "{edge:?}: not held, not pushed");
            assert_eq!(pushed(edge, &[band(edge, 96)], 144, true), None, "{edge:?}: the work area disagrees");
        }
    }

    #[test]
    fn a_correct_machine_is_never_pushed() {
        for edge in EDGES {
            assert_eq!(pushed(edge, &[band(edge, 48)], 48, true), None, "{edge:?}: flush");
            assert_eq!(pushed(edge, &[band(edge, 48), band(edge, 96)], 96, true), None, "{edge:?}: stacked from the edge");
            assert_eq!(pushed(edge, &[], 0, true), None, "{edge:?}: no bar");
        }
    }

    #[test]
    fn stacked_bars_are_pushed_by_the_outermost_and_agreed_at_the_innermost() {
        let stack = [band(DockEdge::Bottom, 96), band(DockEdge::Bottom, 144)];
        assert_eq!(pushed(DockEdge::Bottom, &stack, 144, true), Some(48));
        assert_eq!(pushed(DockEdge::Bottom, &stack, 96, true), None);
    }

    fn taskbar(edge: DockEdge, visible: bool, depth: i32) -> TaskbarWindowFacts {
        TaskbarWindowFacts {
            window: 7,
            class: "Shell_SecondaryTrayWnd".to_owned(),
            process: 40,
            visible,
            rect: band(edge, depth),
            edge,
            depth,
            work_depth: 96,
        }
    }

    #[test]
    fn each_occupant_is_named_on_every_edge_within_two_pixels() {
        let kept = Occupant::HiddenTaskbar { window: 7, process: 40 };
        for edge in EDGES {
            assert_eq!(occupant_of(edge, 48, &[taskbar(edge, false, 48)]), kept, "{edge:?}");
            assert_eq!(occupant_of(edge, 48, &[taskbar(edge, false, 46)]), kept, "{edge:?}: 2 px short");
            assert_eq!(occupant_of(edge, 48, &[taskbar(edge, false, 50)]), kept, "{edge:?}: 2 px over");
            assert_eq!(occupant_of(edge, 48, &[taskbar(edge, false, 45)]), Occupant::Unknown, "{edge:?}: 3 px short");
            assert_eq!(occupant_of(edge, 48, &[taskbar(edge, false, 51)]), Occupant::Unknown, "{edge:?}: 3 px over");
            assert_eq!(occupant_of(edge, 48, &[taskbar(edge, false, 2)]), Occupant::HiddenSlid, "{edge:?}");
            assert_eq!(occupant_of(edge, 48, &[taskbar(edge, true, 48)]), Occupant::ShownTaskbar, "{edge:?}");
            assert_eq!(occupant_of(edge, 48, &[]), Occupant::Unknown, "{edge:?}: no taskbar");
        }
        assert_eq!(occupant_of(DockEdge::Bottom, 48, &[taskbar(DockEdge::Top, false, 48)]), Occupant::Unknown, "another edge");
    }

    fn hold(taken_at: i64) -> Hold {
        Hold { owner_id: 1, owner_started: 1, before: 0, applied: 1, taken_at }
    }

    const KEPT: Occupant = Occupant::HiddenTaskbar { window: 7, process: 40 };

    const HELD: Option<u32> = Some(40);

    #[test]
    fn the_first_look_sets_auto_hide_again_and_the_second_shows_the_window_once_per_hold() {
        let mut budget = RepairBudget::default();
        budget.follow(Some(hold(10)), HELD);
        assert_eq!(budget.step(0, &[KEPT], HELD), RepairStep::SetStateAgain);
        assert!(budget.take_stepped() && !budget.take_stepped());
        assert_eq!(budget.step(1, &[KEPT], HELD), RepairStep::ShowTaskbar { window: 7, process: 40 });
        assert_eq!(budget.step(2, &[KEPT], HELD), RepairStep::Nothing, "the later looks verify");
        assert_eq!(budget.step(3, &[KEPT], HELD), RepairStep::Nothing);
        assert!(budget.take_stepped(), "the show is a step");
        // A re-hide pass starts the looks over: nothing is spent twice.
        assert_eq!(budget.step(0, &[KEPT], HELD), RepairStep::Nothing);
        assert_eq!(budget.step(1, &[KEPT], HELD), RepairStep::Nothing);
        assert!(!budget.take_stepped());
        let other = Occupant::HiddenTaskbar { window: 9, process: 40 };
        assert_eq!(budget.step(1, &[KEPT, other], HELD), RepairStep::ShowTaskbar { window: 9, process: 40 }, "another window");
    }

    #[test]
    fn only_a_kept_strip_of_the_held_explorer_is_repaired() {
        let mut budget = RepairBudget::default();
        budget.follow(Some(hold(10)), HELD);
        for occupant in [Occupant::HiddenSlid, Occupant::ShownTaskbar, Occupant::Unknown] {
            assert_eq!(budget.step(0, &[occupant], HELD), RepairStep::Nothing, "{occupant:?}");
            assert_eq!(budget.step(1, &[occupant], HELD), RepairStep::Nothing, "{occupant:?}");
        }
        assert_eq!(budget.step(1, &[], HELD), RepairStep::Nothing);
        let foreign = Occupant::HiddenTaskbar { window: 8, process: 41 };
        assert_eq!(budget.step(0, &[foreign], HELD), RepairStep::Nothing, "another process's window");
        assert_eq!(budget.step(1, &[foreign], HELD), RepairStep::Nothing);
        assert_eq!(budget.step(1, &[KEPT], None), RepairStep::Nothing, "no Explorer held: nothing is shown");
        assert_eq!(budget.step(1, &[foreign, KEPT], HELD), RepairStep::ShowTaskbar { window: 7, process: 40 });
    }

    #[test]
    fn no_step_runs_unless_the_hold_changed_the_state_and_it_still_reads_as_applied() {
        let changed = hold(10);
        assert!(steps_allowed(Some(1), &changed), "reads as applied");
        assert!(steps_allowed(None, &changed), "unread while Hexway's tray is first");
        assert!(!steps_allowed(Some(0), &changed), "the person turned auto-hide off since");
        let already = Hold { before: 1, applied: 1, ..changed };
        assert!(!steps_allowed(Some(1), &already), "auto-hide was already theirs");
        assert!(!steps_allowed(None, &already));
    }

    #[test]
    fn a_new_hold_or_a_restarted_explorer_starts_the_budget_over() {
        let mut budget = RepairBudget::default();
        budget.follow(Some(hold(10)), HELD);
        budget.step(0, &[KEPT], HELD);
        budget.step(1, &[KEPT], HELD);
        assert!(budget.first_said() && !budget.first_said(), "said once per hold");
        budget.follow(Some(hold(10)), HELD);
        assert_eq!(budget.step(1, &[KEPT], HELD), RepairStep::Nothing, "the same hold");
        budget.follow(Some(hold(10)), Some(41));
        let restarted = Occupant::HiddenTaskbar { window: 7, process: 41 };
        let shown = RepairStep::ShowTaskbar { window: 7, process: 41 };
        assert_eq!(budget.step(1, &[restarted], Some(41)), shown, "a restarted Explorer");
        budget.follow(None, Some(41));
        budget.follow(Some(hold(20)), Some(41));
        assert_eq!(budget.step(0, &[restarted], Some(41)), RepairStep::SetStateAgain, "a new hold");
        assert!(budget.first_said());
    }

    #[test]
    fn a_window_shown_on_purpose_hides_again_once_explorer_lets_go_or_at_two_seconds() {
        let shown = |depth: i32| taskbar(DockEdge::Bottom, true, depth);
        let early = SHOW_POLL;
        assert_eq!(show_end(true, Some(&shown(48)), false, early), None, "still holding its strip");
        assert_eq!(show_end(true, Some(&shown(2)), false, early), Some(ShowEnd::Slid));
        assert_eq!(show_end(true, Some(&shown(48)), true, early), Some(ShowEnd::Released), "before any slide");
        assert_eq!(show_end(true, None, false, early), Some(ShowEnd::Gone));
        assert_eq!(show_end(true, Some(&shown(48)), false, SHOW_LIMIT), Some(ShowEnd::Bound));
        assert_eq!(show_end(false, Some(&shown(48)), true, early), Some(ShowEnd::HoldEnded));
        assert_eq!((SHOW_LIMIT, SHOW_POLL), (Duration::from_secs(2), Duration::from_millis(100)));
    }
}
