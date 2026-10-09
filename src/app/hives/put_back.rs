//! Putting windows back: every hive switch first records the windows it is
//! about to change (the members it moves, places or restores, the windows it
//! minimizes) and the window in front then, five records deep and in memory
//! only, each under the switch's number. Put back walks one record: the
//! window in front then comes forward first, and every recorded window the
//! switch changed that is not as it was returns to its state and visible
//! frame, back to front, then stacks behind it in the recorded order. The
//! front window itself is only brought forward and ordered, never placed,
//! unless the switch moved it. A window as it was is not touched, nor is any
//! window the switch did not change, so a window snapped or moved since
//! keeps its place. A window whose screen is gone gets its state back where
//! it is. A window opened since stays on top: the front one then goes behind
//! it instead of coming forward. Nothing ever goes behind a window that stays
//! on top, which would keep it on top too. Windows closed since are skipped
//! quietly, and a window now on another desktop or not responding is skipped
//! and named. Pure.

// -- Crate Imports --
use super::switch_plan::MemberSkip;
use crate::platform::{ForeignWindow, SavedPlacement, ScreenRectangle, WindowSnapshot};

/// How many records the stack keeps.
const DEPTH: usize = 5;

/// One window as a record keeps it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct RecordedWindow {
    pub(in crate::app) window: ForeignWindow,
    /// Its visible frame, in physical screen pixels.
    pub(in crate::app) frame: Option<ScreenRectangle>,
    /// The device name of the screen holding most of it.
    pub(in crate::app) screen: Option<String>,
    pub(in crate::app) placement: Option<SavedPlacement>,
    pub(in crate::app) minimized: bool,
    pub(in crate::app) maximized: bool,
    pub(in crate::app) topmost: bool,
    /// The switch changes it. The front window alone is only brought forward
    /// again.
    pub(in crate::app) changed: bool,
}

impl RecordedWindow {
    fn of(snapshot: &WindowSnapshot, changed: bool) -> RecordedWindow {
        RecordedWindow {
            window: snapshot.window,
            frame: snapshot.frame,
            screen: snapshot.screen.clone(),
            placement: snapshot.placement,
            minimized: snapshot.minimized,
            maximized: snapshot.maximized,
            topmost: snapshot.topmost,
            changed,
        }
    }
}

/// What one switch changes, as it was before.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct PutBackRecord {
    /// The switch's number, which names the record.
    pub(in crate::app) number: u64,
    /// The window in front then.
    pub(in crate::app) front: Option<ForeignWindow>,
    /// The windows the switch changes, and the front one, top of the
    /// z-order first.
    pub(in crate::app) windows: Vec<RecordedWindow>,
    /// Every window there then: any other was opened since.
    pub(in crate::app) known: Vec<ForeignWindow>,
}

impl PutBackRecord {
    /// The windows of `snapshot` that switch `number` changes (`changed`),
    /// and `front`, as they are before it. A window on another desktop is
    /// not kept: put back never reaches it.
    pub(in crate::app) fn of(
        number: u64,
        snapshot: &[WindowSnapshot],
        front: Option<ForeignWindow>,
        changed: &[ForeignWindow],
    ) -> PutBackRecord {
        PutBackRecord {
            number,
            front,
            windows: snapshot
                .iter()
                .filter(|window| !window.cloaked)
                .filter(|window| changed.contains(&window.window) || Some(window.window) == front)
                .map(|window| RecordedWindow::of(window, changed.contains(&window.window)))
                .collect(),
            known: snapshot.iter().map(|window| window.window).collect(),
        }
    }
}

/// The records, newest last.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct PutBackStack {
    records: Vec<PutBackRecord>,
}

impl PutBackStack {
    /// Keep `record`, dropping the oldest past five.
    pub(in crate::app) fn push(&mut self, record: PutBackRecord) {
        self.records.push(record);
        if self.records.len() > DEPTH {
            self.records.remove(0);
        }
    }

    /// The newest record, taken off the stack.
    pub(in crate::app) fn pop(&mut self) -> Option<PutBackRecord> {
        self.records.pop()
    }

    /// The record of switch `number`, taken off the stack, while it is kept.
    pub(in crate::app) fn take(&mut self, number: u64) -> Option<PutBackRecord> {
        let at = self
            .records
            .iter()
            .position(|record| record.number == number)?;
        Some(self.records.remove(at))
    }

    pub(in crate::app) fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

/// How one window goes back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) enum Return {
    Minimize,
    /// To this visible frame on the screen `screen`, in its normal state.
    Frame {
        screen: String,
        frame: ScreenRectangle,
    },
    /// Maximized again on the screen `screen`.
    Maximize {
        screen: String,
        placement: Option<SavedPlacement>,
    },
    /// Back from minimized where it is: where it was is not known.
    Restore,
}

/// What putting one record back does.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct ReplayPlan {
    /// Comes forward first.
    pub(in crate::app) front: Option<ForeignWindow>,
    /// Each window not as it was and how it goes back, back to front.
    pub(in crate::app) returns: Vec<(ForeignWindow, Return)>,
    /// What the first of `chain` goes behind: the front window, a window
    /// opened since, or the top when there is neither. Never a window that
    /// stays on top.
    pub(in crate::app) chain_after: Option<ForeignWindow>,
    /// Each goes directly behind the one before it.
    pub(in crate::app) chain: Vec<ForeignWindow>,
    pub(in crate::app) skipped: Vec<(ForeignWindow, MemberSkip)>,
}

/// Put `record` back over what `now` shows, top of the z-order first, on the
/// screens `connected` by device name.
pub(in crate::app) fn replay_plan(
    record: &PutBackRecord,
    now: &[WindowSnapshot],
    connected: &[String],
) -> ReplayPlan {
    let mut plan = ReplayPlan::default();
    let mut kept: Vec<(&RecordedWindow, &WindowSnapshot)> = Vec::new();
    for recorded in &record.windows {
        let Some(state) = now.iter().find(|window| window.window == recorded.window) else {
            continue;
        };
        let skip = if state.cloaked {
            Some(MemberSkip::OtherDesktop)
        } else if state.hung {
            Some(MemberSkip::NotResponding)
        } else {
            None
        };
        match skip {
            Some(skip) => plan.skipped.push((recorded.window, skip)),
            None => kept.push((recorded, state)),
        }
    }
    // A window opened since that stays on top needs no room kept above it.
    let lowest_opened_since = now
        .iter()
        .filter(|window| {
            !record.known.contains(&window.window)
                && !window.minimized
                && !window.cloaked
                && !window.topmost
        })
        .map(|window| window.window)
        .next_back();
    let stays_on_top =
        |recorded: &RecordedWindow, state: &WindowSnapshot| recorded.topmost || state.topmost;
    let front = kept
        .iter()
        .find(|(recorded, _)| Some(recorded.window) == record.front);
    plan.front = front
        .filter(|_| lowest_opened_since.is_none())
        .map(|(recorded, _)| recorded.window);
    plan.chain_after = front
        .filter(|(recorded, state)| plan.front.is_some() && !stays_on_top(recorded, state))
        .map(|(recorded, _)| recorded.window)
        .or(lowest_opened_since);
    let returns: Vec<(ForeignWindow, Option<Return>)> = kept
        .iter()
        .map(|(recorded, state)| (recorded.window, return_of(recorded, state, connected)))
        .collect();
    plan.returns = returns
        .iter()
        .rev()
        .filter_map(|(window, back)| Some((*window, back.clone()?)))
        .collect();
    let held_back = front
        .map(|(recorded, _)| recorded.window)
        .filter(|_| plan.front.is_none());
    plan.chain = kept
        .iter()
        .zip(&returns)
        .filter(|((recorded, state), (_, back))| {
            !stays_on_top(recorded, state)
                && Some(recorded.window) != plan.front
                && (Some(recorded.window) == held_back
                    || back.as_ref().is_some_and(|back| *back != Return::Minimize))
        })
        .map(|((recorded, _), _)| recorded.window)
        .collect();
    plan
}

/// How `recorded` goes back from `now`, or `None` when the switch did not
/// change it or it is as it was. A window whose screen is not `connected` now
/// gets its state back where it is, never a place.
fn return_of(
    recorded: &RecordedWindow,
    now: &WindowSnapshot,
    connected: &[String],
) -> Option<Return> {
    let as_it_was = now.minimized == recorded.minimized
        && now.maximized == recorded.maximized
        && (recorded.minimized || now.frame == recorded.frame);
    if !recorded.changed || as_it_was {
        return None;
    }
    let restore = now.minimized.then_some(Return::Restore);
    if recorded.minimized {
        return Some(Return::Minimize);
    }
    let shown = recorded.screen.clone().filter(|screen| {
        connected
            .iter()
            .any(|connected| connected.eq_ignore_ascii_case(screen))
    });
    let Some(screen) = shown else {
        return match (recorded.maximized, now.screen.clone()) {
            (true, Some(screen)) => Some(Return::Maximize {
                screen,
                placement: None,
            }),
            _ => restore,
        };
    };
    if recorded.maximized {
        return Some(Return::Maximize {
            screen,
            placement: recorded.placement,
        });
    }
    match recorded.frame {
        Some(frame) => Some(Return::Frame { screen, frame }),
        None => restore,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PutBackRecord, PutBackStack, ReplayPlan, Return, replay_plan};
    use crate::app::hives::switch_plan::MemberSkip;
    use crate::platform::{ForeignWindow, SavedPlacement, ScreenRectangle, WindowSnapshot};

    const SCREEN: &str = "\\\\.\\DISPLAY1";

    fn window(bits: isize) -> ForeignWindow {
        ForeignWindow::for_test(bits, 7)
    }

    fn frame(left: i32, right: i32) -> Option<ScreenRectangle> {
        Some(ScreenRectangle {
            left,
            top: 0,
            right,
            bottom: 1040,
        })
    }

    fn shown(bits: isize) -> WindowSnapshot {
        WindowSnapshot {
            window: window(bits),
            minimized: false,
            maximized: false,
            topmost: false,
            cloaked: false,
            hung: false,
            frame: frame(100, 900),
            screen: Some(SCREEN.to_owned()),
            placement: None,
        }
    }

    fn moved(bits: isize) -> WindowSnapshot {
        WindowSnapshot {
            frame: frame(0, 960),
            ..shown(bits)
        }
    }

    fn record(front: isize, changed: &[isize], desktop: &[WindowSnapshot]) -> PutBackRecord {
        let changed: Vec<ForeignWindow> = changed.iter().map(|bits| window(*bits)).collect();
        PutBackRecord::of(1, desktop, Some(window(front)), &changed)
    }

    fn returned(plan: &ReplayPlan) -> Vec<ForeignWindow> {
        plan.returns.iter().map(|(window, _)| *window).collect()
    }

    /// The plan with only `SCREEN` connected.
    fn replay(record: &PutBackRecord, now: &[WindowSnapshot]) -> ReplayPlan {
        replay_plan(record, now, &[SCREEN.to_owned()])
    }

    #[test]
    fn nothing_goes_behind_a_front_window_that_stays_on_top() {
        let mut first = shown(1);
        first.topmost = true;
        let before = [first.clone(), shown(2)];
        let plan = replay(&record(1, &[2], &before), &[first, moved(2)]);
        assert_eq!(plan.front, Some(window(1)), "it still comes forward");
        assert_eq!(
            plan.chain_after, None,
            "the chain is lifted instead of going behind it"
        );
        assert_eq!(plan.chain, [window(2)]);
    }

    #[test]
    fn a_window_opened_since_that_stays_on_top_holds_nothing_back() {
        let before = [shown(1), shown(2)];
        let mut on_top = shown(9);
        on_top.topmost = true;
        let mut minimized = shown(8);
        minimized.minimized = true;
        let plan = replay(
            &record(1, &[2], &before),
            &[on_top, minimized, shown(1), moved(2)],
        );
        assert_eq!(
            plan.front,
            Some(window(1)),
            "neither an on-top nor a minimized new window keeps it back"
        );
        assert_eq!(plan.chain_after, Some(window(1)));
        assert_eq!(plan.chain, [window(2)]);
    }

    #[test]
    fn the_front_window_is_only_brought_forward_unless_the_switch_moved_it() {
        let before = [shown(1), shown(2)];
        let plan = replay(&record(1, &[2], &before), &[moved(1), moved(2)]);
        assert_eq!(plan.front, Some(window(1)));
        assert_eq!(
            returned(&plan),
            [window(2)],
            "the person moved the front window since: it keeps its place"
        );
        let plan = replay(&record(1, &[1, 2], &before), &[moved(1), moved(2)]);
        assert_eq!(returned(&plan), [window(2), window(1)]);
    }

    #[test]
    fn a_window_whose_screen_is_gone_gets_its_state_back_where_it_is() {
        let away = |bits: isize| WindowSnapshot {
            screen: Some("\\\\.\\DISPLAY9".to_owned()),
            ..shown(bits)
        };
        let mut was_maximized = away(3);
        was_maximized.maximized = true;
        was_maximized.placement = Some(SavedPlacement::for_test());
        let before = [shown(1), away(2), was_maximized, away(4)];
        let mut minimized = shown(2);
        minimized.minimized = true;
        let plan = replay(
            &record(1, &[2, 3, 4], &before),
            &[shown(1), minimized, moved(3), moved(4)],
        );
        assert_eq!(
            plan.returns,
            [
                (
                    window(3),
                    Return::Maximize {
                        screen: SCREEN.to_owned(),
                        placement: None,
                    }
                ),
                (window(2), Return::Restore),
            ],
            "maximized again and back from minimized, where they are; 4 stays"
        );
    }

    #[test]
    fn only_what_the_switch_changed_goes_back_and_an_untouched_window_never_does() {
        let before = [shown(1), shown(2), shown(3)];
        let record = record(1, &[2], &before);
        assert_eq!(record.windows.len(), 2, "the member and the front window");
        let plan = replay(&record, &[shown(1), moved(2), moved(3)]);
        assert_eq!(plan.front, Some(window(1)));
        assert_eq!(
            returned(&plan),
            [window(2)],
            "3 was snapped by the person, not the switch: it stays"
        );
        assert_eq!(plan.chain_after, Some(window(1)));
        assert_eq!(plan.chain, [window(2)]);
    }

    #[test]
    fn a_member_as_it_was_is_not_touched_at_all() {
        let before = [shown(1), shown(2), shown(4)];
        let plan = replay(
            &record(1, &[2, 4], &before),
            &[shown(1), moved(2), shown(4)],
        );
        assert_eq!(returned(&plan), [window(2)]);
        assert_eq!(
            plan.chain,
            [window(2)],
            "4 keeps its place in the order too"
        );
    }

    #[test]
    fn a_snapped_member_returns_to_its_own_frame() {
        let before = [shown(1), moved(2)];
        let plan = replay(&record(1, &[2], &before), &[shown(1), shown(2)]);
        assert_eq!(
            plan.returns,
            [(
                window(2),
                Return::Frame {
                    screen: SCREEN.to_owned(),
                    frame: frame(0, 960).unwrap(),
                }
            )],
            "its visible frame, not the size it had before it was snapped"
        );
    }

    #[test]
    fn minimized_and_maximized_windows_go_back_to_their_state() {
        let mut was_minimized = shown(5);
        was_minimized.minimized = true;
        let mut was_maximized = shown(7);
        was_maximized.maximized = true;
        was_maximized.placement = Some(SavedPlacement::for_test());
        let before = [shown(1), was_minimized, shown(6), was_maximized];
        let mut minimized_now = shown(6);
        minimized_now.minimized = true;
        let plan = replay(
            &record(1, &[5, 6, 7], &before),
            &[shown(1), shown(5), minimized_now, moved(7)],
        );
        assert_eq!(
            plan.returns,
            [
                (
                    window(7),
                    Return::Maximize {
                        screen: SCREEN.to_owned(),
                        placement: Some(SavedPlacement::for_test()),
                    }
                ),
                (
                    window(6),
                    Return::Frame {
                        screen: SCREEN.to_owned(),
                        frame: frame(100, 900).unwrap(),
                    }
                ),
                (window(5), Return::Minimize),
            ]
        );
        assert_eq!(
            plan.chain,
            [window(6), window(7)],
            "a window going back down takes no place in the order"
        );
    }

    #[test]
    fn an_on_top_window_stays_out_of_the_order_and_a_hung_one_is_skipped() {
        let mut on_top = shown(2);
        on_top.topmost = true;
        let before = [shown(1), on_top.clone(), shown(3), shown(4)];
        let mut hung = moved(4);
        hung.hung = true;
        let mut away = moved(3);
        away.cloaked = true;
        let now = [
            shown(1),
            WindowSnapshot {
                frame: frame(0, 960),
                ..on_top
            },
            away,
            hung,
        ];
        let plan = replay(&record(1, &[2, 3, 4], &before), &now);
        assert_eq!(returned(&plan), [window(2)]);
        assert!(
            plan.chain.is_empty(),
            "the on-top window keeps its own band"
        );
        assert_eq!(
            plan.skipped,
            [
                (window(3), MemberSkip::OtherDesktop),
                (window(4), MemberSkip::NotResponding)
            ]
        );
    }

    #[test]
    fn a_window_away_at_the_record_is_never_kept_and_a_hung_one_is() {
        let mut away = shown(2);
        away.cloaked = true;
        let mut hung = shown(3);
        hung.hung = true;
        let record = record(1, &[2, 3], &[shown(1), away, hung]);
        let kept: Vec<ForeignWindow> = record.windows.iter().map(|kept| kept.window).collect();
        assert_eq!(kept, [window(1), window(3)]);
        assert_eq!(record.known.len(), 3);
    }

    #[test]
    fn a_window_opened_since_stays_on_top_and_the_front_one_goes_behind_it() {
        let before = [shown(1), shown(2)];
        let plan = replay(
            &record(1, &[2], &before),
            &[shown(9), shown(8), shown(1), moved(2)],
        );
        assert_eq!(plan.front, None, "nothing comes over the new windows");
        assert_eq!(plan.chain_after, Some(window(8)), "the lowest new one");
        assert_eq!(plan.chain, [window(1), window(2)]);
    }

    #[test]
    fn a_closed_front_window_leaves_the_first_to_be_lifted() {
        let before = [shown(1), shown(2)];
        let plan = replay(&record(1, &[2], &before), &[moved(2)]);
        assert_eq!(plan.front, None);
        assert_eq!(plan.chain_after, None);
        assert_eq!(plan.chain, [window(2)]);
    }

    #[test]
    fn the_stack_keeps_the_newest_five_and_gives_one_up_by_its_number() {
        let mut stack = PutBackStack::default();
        for number in 1..=7 {
            stack.push(PutBackRecord {
                number,
                front: None,
                windows: Vec::new(),
                known: Vec::new(),
            });
        }
        assert!(stack.take(2).is_none(), "the oldest two went");
        assert_eq!(stack.take(5).map(|record| record.number), Some(5));
        let numbers: Vec<u64> = std::iter::from_fn(|| stack.pop())
            .map(|record| record.number)
            .collect();
        assert_eq!(numbers, [7, 6, 4, 3]);
        assert!(stack.is_empty());
    }
}
