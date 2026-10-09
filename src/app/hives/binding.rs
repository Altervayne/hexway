//! Which open window each hive member is: a binding, held in memory only and
//! rebuilt after a restart. The bound window wins while it lives, whatever
//! its title does. A member whose window is gone binds again only on a
//! click, never in the background: the most specific members choose first,
//! so a broad member never takes the window a precise one needs, and each
//! takes the most recently used window its rule matches that no other member
//! of the same hive holds. A window may belong to members of several hives.
//! What a click would bind can be asked without binding, for the count a hive
//! shows after a restart.

// -- Crate Imports --
use crate::app::windows::matcher::{StepMatcher, WindowFacts};
use crate::config::{HiveMember, HiveRecord};
use crate::platform::ForeignWindow;

/// A window a member may bind to.
#[derive(Clone, Copy, Debug)]
pub(in crate::app) struct Candidate<'facts> {
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) generation: u32,
    pub(in crate::app) facts: WindowFacts<'facts>,
    /// When it last came forward, on the window model's clock.
    pub(in crate::app) last_active: u64,
    /// On this virtual desktop: only such a window binds afresh.
    pub(in crate::app) listed: bool,
}

/// One member held by one window.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Binding {
    hive: String,
    member: String,
    window: ForeignWindow,
    generation: u32,
}

/// Every binding.
#[derive(Clone, Debug, Default)]
pub(in crate::app) struct HiveBindings {
    bindings: Vec<Binding>,
}

/// Each member of a hive with the candidate it is bound to, by index, in the
/// hive's member order. A member not used, or with no window, holds `None`.
pub(in crate::app) type BoundMembers = Vec<(String, Option<usize>)>;

impl HiveBindings {
    /// Bind `hive`'s members among `candidates`, as a click does. `expand`
    /// turns a path's `%VAR%` into its value.
    pub(in crate::app) fn bind(
        &mut self,
        hive: &HiveRecord,
        candidates: &[Candidate<'_>],
        expand: &dyn Fn(&str) -> String,
    ) -> BoundMembers {
        let mut chosen: Vec<(String, Option<usize>)> = hive
            .members
            .iter()
            .map(|member| {
                (
                    member.id.clone(),
                    self.still_bound(&hive.id, member, candidates),
                )
            })
            .collect();
        let mut order: Vec<usize> = (0..hive.members.len()).collect();
        order.sort_by_key(|index| hive.members[*index].specificity());
        for index in order {
            let member = &hive.members[index];
            if !member.is_usable() || chosen[index].1.is_some() {
                continue;
            }
            let taken: Vec<usize> = chosen.iter().filter_map(|(_, bound)| *bound).collect();
            let found = candidates
                .iter()
                .enumerate()
                .filter(|(at, candidate)| {
                    candidate.listed
                        && !taken.contains(at)
                        && member_matches(member, &candidate.facts, expand)
                })
                .max_by_key(|(at, candidate)| (candidate.last_active, usize::MAX - at))
                .map(|(at, _)| at);
            chosen[index].1 = found;
        }
        self.bindings.retain(|binding| binding.hive != hive.id);
        for (member, bound) in &chosen {
            if let Some(at) = bound {
                self.bindings.push(Binding {
                    hive: hive.id.clone(),
                    member: member.clone(),
                    window: candidates[*at].window,
                    generation: candidates[*at].generation,
                });
            }
        }
        chosen
    }

    /// What a click would bind now, binding nothing.
    pub(in crate::app) fn tentative(
        &self,
        hive: &HiveRecord,
        candidates: &[Candidate<'_>],
        expand: &dyn Fn(&str) -> String,
    ) -> BoundMembers {
        self.clone().bind(hive, candidates, expand)
    }

    /// The candidate a usable member's bound window still is.
    fn still_bound(
        &self,
        hive: &str,
        member: &HiveMember,
        candidates: &[Candidate<'_>],
    ) -> Option<usize> {
        if !member.is_usable() {
            return None;
        }
        let binding = self
            .bindings
            .iter()
            .find(|binding| binding.hive == hive && binding.member == member.id)?;
        candidates.iter().position(|candidate| {
            candidate.window == binding.window && candidate.generation == binding.generation
        })
    }

    /// Drop the bindings of a hive no longer in the file, or of its members
    /// no longer in it.
    pub(in crate::app) fn keep_only(&mut self, hives: &[HiveRecord]) {
        self.bindings.retain(|binding| {
            hives.iter().any(|hive| {
                hive.id == binding.hive
                    && hive
                        .members
                        .iter()
                        .any(|member| member.id == binding.member)
            })
        });
    }
}

/// Whether `member`'s rule takes the window `facts` describes: every clause
/// it writes must hold.
pub(in crate::app) fn member_matches(
    member: &HiveMember,
    facts: &WindowFacts<'_>,
    expand: &dyn Fn(&str) -> String,
) -> bool {
    let Some(matcher) = &member.matcher else {
        return false;
    };
    let mut written = matcher.clone();
    written.process_path = written.process_path.map(|path| expand(&path));
    StepMatcher {
        written,
        derived: Default::default(),
    }
    .matches(facts, None)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Candidate, HiveBindings};
    use crate::app::windows::matcher::WindowFacts;
    use crate::config::store_from_text;
    use crate::platform::ForeignWindow;

    fn candidate(
        bits: isize,
        title: &'static str,
        last_active: u64,
        listed: bool,
    ) -> Candidate<'static> {
        Candidate {
            window: ForeignWindow::for_test(bits, 3),
            generation: 1,
            facts: WindowFacts {
                app_user_model_id: None,
                image_path: "C:\\Tools\\Code.exe",
                class: "Window",
                title,
                explorer_folder: None,
                process_id: 3,
            },
            last_active,
            listed,
        }
    }

    fn same(path: &str) -> String {
        path.to_owned()
    }

    const HIVE: &str = "[hive.h]\n\
        [hive_member.h.any]\norder = 1\nmatch_process = code.exe\n\
        [hive_member.h.hub]\norder = 2\nmatch_process = code.exe\ntitle_rule = exactly\n\
        title = hub.rs - hexway\n\
        [hive_member.h.broken]\norder = 3\nmatch_process = C:\\code.exe\n";

    #[test]
    fn the_precise_member_chooses_first_and_no_window_is_taken_twice() {
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let candidates = [
            candidate(1, "notes.md - hexway", 9, true),
            candidate(2, "hub.rs - hexway", 1, true),
        ];
        let bound = HiveBindings::default().bind(hive, &candidates, &same);
        assert_eq!(
            bound,
            [
                ("any".to_owned(), Some(0)),
                ("hub".to_owned(), Some(1)),
                ("broken".to_owned(), None)
            ],
            "the broad member never takes the window the exact one names"
        );
        let lone = [candidate(2, "hub.rs - hexway", 1, true)];
        let bound = HiveBindings::default().bind(hive, &lone, &same);
        assert_eq!(
            bound[0].1, None,
            "the one window went to the precise member"
        );
        assert_eq!(bound[1].1, Some(0));
    }

    #[test]
    fn a_bound_window_holds_whatever_its_title_and_only_this_desktop_binds_afresh() {
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let mut bindings = HiveBindings::default();
        let first = [
            candidate(1, "notes.md - hexway", 2, true),
            candidate(5, "x", 9, true),
        ];
        assert_eq!(bindings.bind(hive, &first, &same)[0].1, Some(1));
        let retitled = [
            candidate(5, "renamed", 0, true),
            candidate(1, "notes.md - hexway", 2, true),
        ];
        assert_eq!(
            bindings.tentative(hive, &retitled, &same)[0].1,
            Some(0),
            "still the bound window, though another was used later"
        );
        let away = [candidate(7, "elsewhere", 9, false)];
        assert_eq!(HiveBindings::default().bind(hive, &away, &same)[0].1, None);
    }

    #[test]
    fn a_handle_used_again_by_another_window_is_not_the_bound_one() {
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let mut bindings = HiveBindings::default();
        let first = [candidate(1, "a", 2, true), candidate(5, "b", 9, true)];
        assert_eq!(bindings.bind(hive, &first, &same)[0].1, Some(1));
        let mut reused = candidate(5, "b", 0, true);
        reused.generation = 2;
        let later = [candidate(1, "a", 2, true), reused];
        assert_eq!(
            bindings.tentative(hive, &later, &same)[0].1,
            Some(0),
            "window 5 is a new window under an old handle: the member binds afresh"
        );
    }

    #[test]
    fn a_member_bound_afresh_forgets_its_old_window() {
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let mut bindings = HiveBindings::default();
        assert_eq!(
            bindings.bind(hive, &[candidate(1, "a", 9, true)], &same)[0].1,
            Some(0)
        );
        assert_eq!(
            bindings.bind(hive, &[candidate(2, "b", 5, true)], &same)[0].1,
            Some(0)
        );
        let both = [candidate(1, "a", 1, true), candidate(2, "b", 0, true)];
        assert_eq!(
            bindings.tentative(hive, &both, &same)[0].1,
            Some(1),
            "the window bound last holds, not the one before it"
        );
    }

    #[test]
    fn a_tentative_count_binds_nothing() {
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let bindings = HiveBindings::default();
        let candidates = [candidate(1, "a", 1, true)];
        assert_eq!(bindings.tentative(hive, &candidates, &same)[0].1, Some(0));
        let later = [candidate(2, "b", 0, true), candidate(1, "a", 5, true)];
        assert_eq!(
            bindings.tentative(hive, &later, &same)[0].1,
            Some(1),
            "nothing was bound, so the most recent window is chosen afresh"
        );
    }
}
