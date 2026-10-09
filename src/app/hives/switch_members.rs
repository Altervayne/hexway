//! Which of a hive's members a switch moves, and where: each member bound to
//! an open window, the lead first, then by its rank in the arrangement the
//! connected screens choose, then in member order. A member placed on a
//! connected screen goes to its place there; one placed only on a screen not
//! connected, or not placed at all, comes forward where it is. Also what a
//! switch tells the arranger, and the words for a member it skips. Pure.

// -- Crate Imports --
use super::binding::{BoundMembers, Candidate};
use super::switch_plan::{MemberSkip, MemberTarget, SwitchMember, SwitchPlan};
use crate::config::{HiveRecord, choose_arrangement};
use crate::platform::{ForeignWindow, PlaceFrame, PlaceState, PlaceTarget};

/// A connected screen: the screen record it matches, and its device name.
pub(in crate::app) type ConnectedRecord = (Option<String>, String);

/// The members a switch moves, in the order they stack, and how many have a
/// place only on a screen not connected.
pub(in crate::app) fn switch_members(
    hive: &HiveRecord,
    bound: &BoundMembers,
    candidates: &[Candidate<'_>],
    screens: &[ConnectedRecord],
) -> (Vec<SwitchMember>, usize) {
    let connected: Vec<String> = screens
        .iter()
        .filter_map(|(record, _)| record.clone())
        .collect();
    let arrangement = choose_arrangement(&hive.arrangements, &connected);
    let lead = hive.lead_member().map(|member| member.id.clone());
    let mut away = 0;
    let mut members: Vec<(u32, usize, SwitchMember)> = Vec::new();
    for (index, (id, at)) in bound.iter().enumerate() {
        let Some(at) = at else {
            continue;
        };
        let placement = arrangement.and_then(|arrangement| arrangement.placement_of(id));
        let device = placement.and_then(|placement| {
            screens
                .iter()
                .find(|(record, _)| record.as_deref() == Some(placement.screen.as_str()))
                .map(|(_, device)| device.clone())
        });
        if placement.is_some() && device.is_none() {
            away += 1;
        }
        let target = placement
            .zip(device)
            .map(|(placement, screen)| MemberTarget {
                screen,
                rect: placement.rect,
                maximized: placement.maximized,
            });
        let rank = if lead.as_deref() == Some(id.as_str()) {
            0
        } else {
            placement
                .and_then(|placement| placement.rank)
                .unwrap_or(u32::MAX)
        };
        members.push((
            rank,
            index,
            SwitchMember {
                member: id.clone(),
                window: candidates[*at].window,
                target,
            },
        ));
    }
    members.sort_by_key(|(rank, index, _)| (*rank, *index));
    (
        members.into_iter().map(|(_, _, member)| member).collect(),
        away,
    )
}

/// Where the arranger sends a member.
pub(in crate::app) fn place_target(target: &MemberTarget) -> PlaceTarget {
    let rect = target.rect;
    PlaceTarget {
        screen: target.screen.clone(),
        frame: PlaceFrame::Fractions([rect.left, rect.top, rect.width, rect.height]),
        state: if target.maximized {
            PlaceState::Maximized
        } else {
            PlaceState::Normal
        },
    }
}

/// `plan` landing behind `in_use`, the window the person is in: nothing
/// comes to the front and nothing minimizes over it.
pub(in crate::app) fn behind_window_in_use(
    mut plan: SwitchPlan,
    in_use: Option<ForeignWindow>,
) -> SwitchPlan {
    if let Some(lead) = plan.lead.take() {
        plan.chain.insert(0, lead);
    }
    plan.chain_after = in_use;
    plan.minimize.clear();
    plan
}

/// What a line says of a member left as it was.
pub(in crate::app) fn skip_note(title: &str, skip: MemberSkip) -> String {
    match skip {
        MemberSkip::OtherDesktop => format!("{title} skipped: on another desktop"),
        MemberSkip::NotResponding => format!("{title} skipped: not responding"),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{behind_window_in_use, switch_members};
    use crate::app::hives::binding::{Candidate, HiveBindings};
    use crate::app::hives::switch_plan::{SeenWindow, plan_switch};
    use crate::app::windows::matcher::WindowFacts;
    use crate::config::{HiveMode, store_from_text};
    use crate::platform::ForeignWindow;

    fn candidate(bits: isize, process: &'static str, last_active: u64) -> Candidate<'static> {
        Candidate {
            window: ForeignWindow::for_test(bits, 9),
            generation: 1,
            facts: WindowFacts {
                app_user_model_id: None,
                image_path: process,
                class: "Window",
                title: "untitled",
                explorer_folder: None,
                process_id: 9,
            },
            last_active,
            listed: true,
        }
    }

    const HIVE: &str = "[screen.a]\nedid_product = AAAA\n[screen.b]\nedid_product = BBBB\n\
        [hive.h]\nlead = notes\n\
        [hive_member.h.code]\norder = 1\nmatch_process = code.exe\n\
        [hive_member.h.notes]\norder = 2\nmatch_process = notepad.exe\n\
        [hive_member.h.calc]\norder = 3\nmatch_process = calc.exe\n\
        [hive_arrangement.h.x]\nsetup = screen.a, screen.b\n\
        member.code.screen = screen.b\nmember.code.rect = 0, 0, 0.5, 1\nmember.code.rank = 2\n\
        member.notes.screen = screen.a\nmember.notes.rect = 0.5, 0, 0.5, 1\nmember.notes.rank = 3\n";

    #[test]
    fn the_lead_stacks_first_then_rank_and_a_missing_screen_keeps_its_window_where_it_is() {
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let candidates = [
            candidate(1, "C:\\code.exe", 3),
            candidate(2, "C:\\Windows\\notepad.exe", 1),
            candidate(3, "C:\\calc.exe", 2),
        ];
        let bound = HiveBindings::default().bind(hive, &candidates, &|path| path.to_owned());
        let screens = [(Some("a".to_owned()), "\\\\.\\DISPLAY1".to_owned())];
        let (members, away) = switch_members(hive, &bound, &candidates, &screens);
        let order: Vec<&str> = members
            .iter()
            .map(|member| member.member.as_str())
            .collect();
        assert_eq!(order, ["notes", "code", "calc"]);
        assert_eq!(away, 1, "screen b is not connected");
        assert!(members[0].target.is_some());
        assert!(
            members[1].target.is_none(),
            "code comes forward where it is"
        );
        assert!(members[2].target.is_none(), "calc has no place");
    }

    #[test]
    fn a_rebuild_the_person_left_lands_its_hive_behind_their_window() {
        let seen = |bits: isize| SeenWindow {
            window: ForeignWindow::for_test(bits, 9),
            minimized: false,
            topmost: false,
            cloaked: false,
            hung: false,
            screen: Some("A".to_owned()),
        };
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let candidates = [
            candidate(1, "C:\\code.exe", 3),
            candidate(2, "C:\\notepad.exe", 1),
        ];
        let bound = HiveBindings::default().bind(hive, &candidates, &|path| path.to_owned());
        let (members, _) = switch_members(hive, &bound, &candidates, &[]);
        let plan = plan_switch(&[seen(1), seen(2), seen(7)], &members, HiveMode::OnlyThis);
        assert_eq!(plan.minimize.len(), 1);
        let in_use = ForeignWindow::for_test(7, 9);
        let quiet = behind_window_in_use(plan, Some(in_use));
        assert_eq!(quiet.lead, None);
        assert_eq!(quiet.chain_after, Some(in_use));
        assert_eq!(quiet.chain.len(), 2);
        assert!(quiet.minimize.is_empty());
    }
}
