//! What a hive switch does, decided at the click from what the desktop
//! looked like then: the lead comes to the front, the other members come
//! back from minimized, go to their places and stack directly behind it, and
//! in "Only this hive" every other window on the hive's screens minimizes,
//! last and back to front, so the screen is never empty while members land.
//! A member on another virtual desktop or not responding is skipped and
//! named; a member with no place on a connected screen comes forward where it
//! is. Never touched: always-on-top windows, windows already minimized,
//! windows not responding, windows on another desktop, Hexway's own. Pure.

// -- Crate Imports --
use crate::config::{HiveMode, PlacementRect};
use crate::platform::{ForeignWindow, WindowSnapshot};

/// One window as the switch saw it at the click.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct SeenWindow {
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) minimized: bool,
    pub(in crate::app) topmost: bool,
    /// On another virtual desktop.
    pub(in crate::app) cloaked: bool,
    pub(in crate::app) hung: bool,
    /// The device name of the screen holding most of it.
    pub(in crate::app) screen: Option<String>,
}

impl SeenWindow {
    /// A snapshot entry as a switch plan reads it.
    pub(in crate::app) fn of(snapshot: &WindowSnapshot) -> SeenWindow {
        SeenWindow {
            window: snapshot.window,
            minimized: snapshot.minimized,
            topmost: snapshot.topmost,
            cloaked: snapshot.cloaked,
            hung: snapshot.hung,
            screen: snapshot.screen.clone(),
        }
    }
}

/// Where a member goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct MemberTarget {
    /// The screen, by device name.
    pub(in crate::app) screen: String,
    pub(in crate::app) rect: PlacementRect,
    pub(in crate::app) maximized: bool,
}

/// A member with its window, in the order it stacks: the lead first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct SwitchMember {
    pub(in crate::app) member: String,
    pub(in crate::app) window: ForeignWindow,
    /// `None`: it comes forward where it is.
    pub(in crate::app) target: Option<MemberTarget>,
}

/// Why a member is left as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum MemberSkip {
    OtherDesktop,
    NotResponding,
}

/// A member the switch moves.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct PlannedMember {
    pub(in crate::app) member: String,
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) restore: bool,
    pub(in crate::app) target: Option<MemberTarget>,
}

/// The switch.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct SwitchPlan {
    /// The window that comes to the front.
    pub(in crate::app) lead: Option<ForeignWindow>,
    /// Every member that moves, the lead first.
    pub(in crate::app) members: Vec<PlannedMember>,
    /// What the first of `chain` goes behind: the lead, or the top when the
    /// lead stays above everything anyway.
    pub(in crate::app) chain_after: Option<ForeignWindow>,
    /// Each goes directly behind the one before it.
    pub(in crate::app) chain: Vec<ForeignWindow>,
    /// Back to front.
    pub(in crate::app) minimize: Vec<ForeignWindow>,
    pub(in crate::app) skipped: Vec<(String, MemberSkip)>,
    /// The screens the hive uses, by device name.
    pub(in crate::app) screens: Vec<String>,
}

impl SwitchPlan {
    /// The windows the switch changes, which put back may return: members
    /// it restores or places, and windows it minimizes. A member only
    /// brought forward or stacked is not among them.
    pub(in crate::app) fn changed(&self) -> Vec<ForeignWindow> {
        self.members
            .iter()
            .filter(|member| member.restore || member.target.is_some())
            .map(|member| member.window)
            .chain(self.minimize.iter().copied())
            .collect()
    }
}

/// Plan a switch of `members` (the lead first, then by rank) in `mode` over
/// what `seen` shows, top of the z-order first.
pub(in crate::app) fn plan_switch(
    seen: &[SeenWindow],
    members: &[SwitchMember],
    mode: HiveMode,
) -> SwitchPlan {
    let mut plan = SwitchPlan::default();
    let mut topmost_lead = false;
    for member in members {
        let state = seen.iter().find(|window| window.window == member.window);
        let skip = match state {
            Some(window) if window.cloaked => Some(MemberSkip::OtherDesktop),
            Some(window) if window.hung => Some(MemberSkip::NotResponding),
            _ => None,
        };
        if let Some(skip) = skip {
            plan.skipped.push((member.member.clone(), skip));
            continue;
        }
        let topmost = state.is_some_and(|window| window.topmost);
        if plan.lead.is_none() {
            plan.lead = Some(member.window);
            topmost_lead = topmost;
        } else if !topmost {
            plan.chain.push(member.window);
        }
        let screen = match &member.target {
            Some(target) => Some(target.screen.clone()),
            None => state.and_then(|window| window.screen.clone()),
        };
        if let Some(screen) = screen.filter(|screen| !plan.screens.contains(screen)) {
            plan.screens.push(screen);
        }
        plan.members.push(PlannedMember {
            member: member.member.clone(),
            window: member.window,
            restore: state.is_some_and(|window| window.minimized),
            target: member.target.clone(),
        });
    }
    plan.chain_after = plan.lead.filter(|_| !topmost_lead);
    if mode == HiveMode::OnlyThis {
        plan.minimize = seen
            .iter()
            .rev()
            .filter(|window| {
                !window.minimized
                    && !window.topmost
                    && !window.hung
                    && !window.cloaked
                    && !members.iter().any(|member| member.window == window.window)
                    && window
                        .screen
                        .as_ref()
                        .is_some_and(|screen| plan.screens.contains(screen))
            })
            .map(|window| window.window)
            .collect();
    }
    plan
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MemberSkip, MemberTarget, SeenWindow, SwitchMember, plan_switch};
    use crate::config::{HiveMode, PlacementRect};
    use crate::platform::ForeignWindow;

    fn window(bits: isize) -> ForeignWindow {
        ForeignWindow::for_test(bits, 40)
    }

    fn seen(bits: isize, screen: &str) -> SeenWindow {
        SeenWindow {
            window: window(bits),
            minimized: false,
            topmost: false,
            cloaked: false,
            hung: false,
            screen: Some(screen.to_owned()),
        }
    }

    fn member(bits: isize, screen: Option<&str>) -> SwitchMember {
        SwitchMember {
            member: format!("m{bits}"),
            window: window(bits),
            target: screen.map(|screen| MemberTarget {
                screen: screen.to_owned(),
                rect: PlacementRect {
                    left: 0,
                    top: 0,
                    width: 5000,
                    height: 10000,
                },
                maximized: false,
            }),
        }
    }

    #[test]
    fn only_this_hive_minimizes_the_rest_of_its_screens_back_to_front_and_nothing_else() {
        let mut desktop = vec![
            seen(1, "A"),
            seen(2, "A"),
            seen(3, "B"),
            seen(4, "A"),
            seen(5, "A"),
            seen(6, "A"),
            seen(7, "A"),
        ];
        desktop[3].topmost = true;
        desktop[4].minimized = true;
        desktop[5].hung = true;
        desktop[6].cloaked = true;
        let members = [member(2, Some("A")), member(1, None)];
        let plan = plan_switch(&desktop, &members, HiveMode::OnlyThis);
        assert_eq!(plan.lead, Some(window(2)));
        assert_eq!(plan.chain, [window(1)]);
        assert_eq!(plan.chain_after, Some(window(2)));
        assert!(
            plan.minimize.is_empty(),
            "screen B is not the hive's; the rest are spared"
        );
        let mut busy = desktop.clone();
        busy.push(seen(8, "A"));
        busy.insert(0, seen(9, "A"));
        let plan = plan_switch(&busy, &members, HiveMode::OnlyThis);
        assert_eq!(plan.minimize, [window(8), window(9)], "back to front");
        let on_top = plan_switch(&busy, &members, HiveMode::OnTop);
        assert!(on_top.minimize.is_empty());
    }

    #[test]
    fn only_members_restored_or_placed_and_windows_minimized_count_as_changed() {
        let mut desktop = vec![seen(1, "A"), seen(2, "A"), seen(3, "A"), seen(4, "A")];
        desktop[2].minimized = true;
        let members = [member(1, None), member(2, Some("A")), member(3, None)];
        let plan = plan_switch(&desktop, &members, HiveMode::OnlyThis);
        assert_eq!(
            plan.changed(),
            [window(2), window(3), window(4)],
            "1 only comes forward; 2 is placed, 3 restored, 4 minimized"
        );
    }

    #[test]
    fn a_member_away_or_hung_is_skipped_and_the_next_one_leads() {
        let mut desktop = vec![seen(1, "A"), seen(2, "A"), seen(3, "A")];
        desktop[0].cloaked = true;
        desktop[1].hung = true;
        desktop[2].minimized = true;
        let members = [member(1, None), member(2, None), member(3, None)];
        let plan = plan_switch(&desktop, &members, HiveMode::OnlyThis);
        assert_eq!(
            plan.skipped,
            [
                ("m1".to_owned(), MemberSkip::OtherDesktop),
                ("m2".to_owned(), MemberSkip::NotResponding)
            ]
        );
        assert_eq!(plan.lead, Some(window(3)));
        assert!(plan.members[0].restore);
        assert_eq!(plan.screens, ["A"]);
    }

    #[test]
    fn a_topmost_member_never_enters_the_chain_and_a_topmost_lead_sends_it_to_the_top() {
        let mut desktop = vec![seen(1, "A"), seen(2, "A"), seen(3, "A")];
        desktop[0].topmost = true;
        desktop[2].topmost = true;
        let plan = plan_switch(
            &desktop,
            &[member(1, None), member(2, None), member(3, None)],
            HiveMode::OnTop,
        );
        assert_eq!(plan.chain, [window(2)]);
        assert_eq!(plan.chain_after, None);
    }
}
