//! Which steps of a hive's rebuild routine run, and which member each
//! step's window is. A rebuild runs only the steps that name a closed member
//! of its hive, in routine order; each window a step takes is bound to that
//! step's member at once, so two members of one app each keep the window
//! their own step opened, whatever their places.

/// The steps that reopen a closed member: each step's index in the routine
/// with the member's id, in step order. `step_members` holds each step's
/// member reference (`hive_member.<hive>.<member>`), `closed` the references
/// of the hive's closed members.
pub(in crate::app) fn rebuild_members(step_members: &[Option<&str>], closed: &[String]) -> Vec<(usize, String)> {
    step_members
        .iter()
        .enumerate()
        .filter_map(|(index, member)| {
            let member = member.filter(|member| closed.iter().any(|known| known == member))?;
            Some((index, member.rsplit('.').next().unwrap_or_default().to_owned()))
        })
        .collect()
}

/// The member a window claimed by the rebuild's step at `index` is: that
/// step's, `members` holding each step's member in step order.
pub(in crate::app) fn member_of_claim(members: &[String], index: Option<usize>) -> Option<&str> {
    members.get(index?).map(String::as_str)
}

/// Whether a rebuild may start its run: no routine runs, or the one that
/// does is its own routine still starting, which the rebuild takes over.
/// When it may not, no run or rebuild state is touched and the hive only
/// comes forward.
pub(in crate::app) fn rebuild_may_start(running: bool, starting_its_routine: bool) -> bool {
    !running || starting_its_routine
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{member_of_claim, rebuild_may_start, rebuild_members};

    #[test]
    fn a_rebuild_starts_only_while_no_other_routine_runs() {
        assert!(rebuild_may_start(false, false));
        assert!(!rebuild_may_start(true, false), "another routine runs: its windows are left alone");
        assert!(rebuild_may_start(true, true), "its own routine still starting is taken over");
    }

    #[test]
    fn only_steps_naming_a_closed_member_run_in_routine_order() {
        let steps = [
            Some("hive_member.h.one"),
            None,
            Some("hive_member.h.open"),
            Some("hive_member.h.two"),
            Some("hive_member.other.one"),
        ];
        let closed = ["hive_member.h.one".to_owned(), "hive_member.h.two".to_owned()];
        assert_eq!(rebuild_members(&steps, &closed), [(0, "one".to_owned()), (3, "two".to_owned())]);
        assert_eq!(rebuild_members(&steps, &[]), []);
    }

    #[test]
    fn two_steps_of_one_app_each_bind_their_own_member_one_at_a_time() {
        let members = ["first".to_owned(), "second".to_owned()];
        assert_eq!(member_of_claim(&members, Some(0)), Some("first"), "the first step's window");
        assert_eq!(member_of_claim(&members, Some(1)), Some("second"), "then the second's");
        assert_eq!(member_of_claim(&members, Some(2)), None);
        assert_eq!(member_of_claim(&members, None), None, "no step running");
    }
}
