//! Which open window each hive member is: a binding, held in memory only and
//! rebuilt after a restart. The bound window wins while it lives, whatever
//! its title does. A member whose window is gone binds again only on a
//! click, never in the background: the most specific members choose first,
//! so a broad member never takes the window a precise one needs, and each
//! takes the most recently used window its rule matches that no other member
//! of the same hive holds; members with the same rule that compete for two or
//! more windows each take the one nearest their saved place
//! (`nearest_place`). A window may belong to members of several hives.
//! What a click would bind can be asked without binding, for the count a hive
//! shows after a restart.

// -- Crate Imports --
use super::nearest_place::{PlaceSpots, Spot, pair_by_place, same_rule};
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

/// The members and windows of a hive's equal groups that compete: two or
/// more unbound equal members, two or more windows they could take.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct Contest {
    pub(in crate::app) members: Vec<String>,
    pub(in crate::app) candidates: Vec<usize>,
}

impl HiveBindings {
    /// What a click binds of `hive` among `candidates`, binding nothing:
    /// still-bound members keep their windows; the most specific choose
    /// first; an equal group that competes pairs by place (`spots`); any
    /// other member takes the window used last. `contest` gathers the groups
    /// that compete.
    fn choose(
        &self,
        hive: &HiveRecord,
        candidates: &[Candidate<'_>],
        (expand, spots): (&dyn Fn(&str) -> String, &PlaceSpots),
        contest: &mut Contest,
    ) -> BoundMembers {
        let members = &hive.members;
        let mut chosen: BoundMembers = members
            .iter()
            .map(|member| (member.id.clone(), self.still_bound(&hive.id, member, candidates)))
            .collect();
        let mut done: Vec<bool> = chosen.iter().map(|(_, bound)| bound.is_some()).collect();
        let mut order: Vec<usize> = (0..members.len()).collect();
        order.sort_by_key(|index| members[*index].specificity());
        for index in order {
            let member = &members[index];
            if !member.is_usable() || done[index] {
                continue;
            }
            let taken: Vec<usize> = chosen.iter().filter_map(|(_, bound)| *bound).collect();
            let free: Vec<usize> = (0..candidates.len())
                .filter(|at| {
                    let candidate = &candidates[*at];
                    candidate.listed && !taken.contains(at) && member_matches(member, &candidate.facts, expand)
                })
                .collect();
            let group: Vec<usize> = (0..members.len())
                .filter(|other| !done[*other] && members[*other].is_usable() && same_rule(&members[*other], member))
                .collect();
            if group.len() < 2 || free.len() < 2 {
                done[index] = true;
                chosen[index].1 = free
                    .iter()
                    .max_by_key(|at| (candidates[**at].last_active, usize::MAX - **at))
                    .copied();
                continue;
            }
            contest.members.extend(group.iter().map(|at| members[*at].id.clone()));
            contest.candidates.extend(free.iter().copied());
            let placed: Vec<(usize, Option<Spot>)> = group.iter().map(|at| (*at, spots.member(&members[*at].id))).collect();
            let windows: Vec<(usize, Option<Spot>, u64)> =
                free.iter().map(|at| (*at, spots.candidate(*at), candidates[*at].last_active)).collect();
            for (member, at) in pair_by_place(&placed, &windows) {
                chosen[member].1 = Some(at);
            }
            group.iter().for_each(|at| done[*at] = true);
        }
        chosen
    }

    /// The equal groups of `hive` that compete among `candidates`: what a
    /// place is read for, and only then.
    pub(in crate::app) fn contest(
        &self,
        hive: &HiveRecord,
        candidates: &[Candidate<'_>],
        expand: &dyn Fn(&str) -> String,
    ) -> Contest {
        let mut contest = Contest::default();
        self.choose(hive, candidates, (expand, &PlaceSpots::default()), &mut contest);
        contest
    }

    /// Bind `hive`'s members among `candidates`, as a click does. `expand`
    /// turns a path's `%VAR%` into its value; `spots` places the equal
    /// members and the windows they compete for.
    pub(in crate::app) fn bind(
        &mut self,
        hive: &HiveRecord,
        candidates: &[Candidate<'_>],
        expand: &dyn Fn(&str) -> String,
        spots: &PlaceSpots,
    ) -> BoundMembers {
        let chosen = self.choose(hive, candidates, (expand, spots), &mut Contest::default());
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

    /// The members of `hive` a click would bind by guess: not bound to a
    /// window still there, and matching more than one window it could take.
    pub(in crate::app) fn guessed(
        &self,
        hive: &HiveRecord,
        candidates: &[Candidate<'_>],
        expand: &dyn Fn(&str) -> String,
        spots: &PlaceSpots,
    ) -> Vec<String> {
        let bound = self.tentative(hive, candidates, expand, spots);
        hive.members
            .iter()
            .filter(|member| self.still_bound(&hive.id, member, candidates).is_none())
            .filter(|member| self.choices(hive, &member.id, candidates, &bound, expand).len() > 1)
            .map(|member| member.id.clone())
            .collect()
    }

    /// The windows the member `member` of `hive` could be, by candidate:
    /// on this desktop, matching it, and held by no other member in `bound`.
    pub(in crate::app) fn choices(
        &self,
        hive: &HiveRecord,
        member: &str,
        candidates: &[Candidate<'_>],
        bound: &BoundMembers,
        expand: &dyn Fn(&str) -> String,
    ) -> Vec<usize> {
        let Some(record) = hive.members.iter().find(|known| known.id == member) else {
            return Vec::new();
        };
        let taken: Vec<usize> = bound
            .iter()
            .filter(|(other, _)| other != member)
            .filter_map(|(_, at)| *at)
            .collect();
        candidates
            .iter()
            .enumerate()
            .filter(|(at, candidate)| {
                candidate.listed && !taken.contains(at) && member_matches(record, &candidate.facts, expand)
            })
            .map(|(at, _)| at)
            .collect()
    }

    /// Bind the member `member` of the hive `hive` to `candidate`, which no
    /// other member of it holds afterwards. Memory only.
    pub(in crate::app) fn rebind(&mut self, hive: &str, member: &str, candidate: &Candidate<'_>) {
        self.bindings.retain(|binding| {
            binding.hive != hive || (binding.member != member && binding.window != candidate.window)
        });
        self.bindings.push(Binding {
            hive: hive.to_owned(),
            member: member.to_owned(),
            window: candidate.window,
            generation: candidate.generation,
        });
    }

    /// What a click would bind now, binding nothing.
    pub(in crate::app) fn tentative(
        &self,
        hive: &HiveRecord,
        candidates: &[Candidate<'_>],
        expand: &dyn Fn(&str) -> String,
        spots: &PlaceSpots,
    ) -> BoundMembers {
        self.choose(hive, candidates, (expand, spots), &mut Contest::default())
    }

    /// The member of `hive` the window `candidate` is bound to live: a
    /// binding of this very window, not a guess.
    pub(in crate::app) fn live_member(&self, hive: &str, candidate: &Candidate<'_>) -> Option<&str> {
        self.bindings
            .iter()
            .find(|binding| {
                binding.hive == hive && binding.window == candidate.window && binding.generation == candidate.generation
            })
            .map(|binding| binding.member.as_str())
    }

    /// Whether the member `member` of `hive` is bound live to one of
    /// `candidates`.
    pub(in crate::app) fn is_live(&self, hive: &str, member: &HiveMember, candidates: &[Candidate<'_>]) -> bool {
        self.still_bound(hive, member, candidates).is_some()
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
    written.app_user_model_id = written.app_user_model_id.map(|id| expand(&id));
    written.process_path = written.process_path.map(|path| expand(&path));
    written.explorer_folder = written.explorer_folder.map(|path| expand(&path));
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
    use crate::app::hives::nearest_place::{PlaceSpots, Spot};

    /// No place read: binding by most recent use alone.
    const NONE: PlaceSpots = PlaceSpots { members: Vec::new(), candidates: Vec::new() };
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
        let bound = HiveBindings::default().bind(hive, &candidates, &same, &NONE);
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
        let bound = HiveBindings::default().bind(hive, &lone, &same, &NONE);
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
        assert_eq!(bindings.bind(hive, &first, &same, &NONE)[0].1, Some(1));
        let retitled = [
            candidate(5, "renamed", 0, true),
            candidate(1, "notes.md - hexway", 2, true),
        ];
        assert_eq!(
            bindings.tentative(hive, &retitled, &same, &NONE)[0].1,
            Some(0),
            "still the bound window, though another was used later"
        );
        let away = [candidate(7, "elsewhere", 9, false)];
        assert_eq!(HiveBindings::default().bind(hive, &away, &same, &NONE)[0].1, None);
    }

    #[test]
    fn a_member_matching_several_windows_is_a_guess_until_one_is_picked() {
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let mut bindings = HiveBindings::default();
        let three = [
            candidate(1, "notes.md - hexway", 2, true),
            candidate(5, "main.rs - hexway", 9, true),
            candidate(2, "hub.rs - hexway", 1, true),
        ];
        assert_eq!(bindings.guessed(hive, &three, &same, &NONE), ["any"]);
        let bound = bindings.bind(hive, &three, &same, &NONE);
        assert_eq!(bound[0].1, Some(1), "the most recent binds");
        assert_eq!(bindings.choices(hive, "any", &three, &bound, &same), [0, 1]);
        bindings.rebind("h", "any", &three[0]);
        assert_eq!(bindings.tentative(hive, &three, &same, &NONE)[0].1, Some(0));
        assert!(bindings.guessed(hive, &three, &same, &NONE).is_empty(), "a pick is no guess");
        assert_eq!(bindings.tentative(hive, &three, &same, &NONE)[1].1, Some(2), "hub holds its window");
        bindings.rebind("h", "any", &three[2]);
        let bound = bindings.tentative(hive, &three, &same, &NONE);
        assert_eq!(bound[0].1, Some(2), "the pick holds");
        assert_eq!(bound[1].1, None, "no other member keeps the window picked");
    }

    #[test]
    fn a_handle_used_again_by_another_window_is_not_the_bound_one() {
        let store = store_from_text(HIVE);
        let hive = &store.hives()[0];
        let mut bindings = HiveBindings::default();
        let first = [candidate(1, "a", 2, true), candidate(5, "b", 9, true)];
        assert_eq!(bindings.bind(hive, &first, &same, &NONE)[0].1, Some(1));
        let mut reused = candidate(5, "b", 0, true);
        reused.generation = 2;
        let later = [candidate(1, "a", 2, true), reused];
        assert_eq!(
            bindings.tentative(hive, &later, &same, &NONE)[0].1,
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
            bindings.bind(hive, &[candidate(1, "a", 9, true)], &same, &NONE)[0].1,
            Some(0)
        );
        assert_eq!(
            bindings.bind(hive, &[candidate(2, "b", 5, true)], &same, &NONE)[0].1,
            Some(0)
        );
        let both = [candidate(1, "a", 1, true), candidate(2, "b", 0, true)];
        assert_eq!(
            bindings.tentative(hive, &both, &same, &NONE)[0].1,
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
        assert_eq!(bindings.tentative(hive, &candidates, &same, &NONE)[0].1, Some(0));
        let later = [candidate(2, "b", 0, true), candidate(1, "a", 5, true)];
        assert_eq!(
            bindings.tentative(hive, &later, &same, &NONE)[0].1,
            Some(1),
            "nothing was bound, so the most recent window is chosen afresh"
        );
    }

    #[test]
    fn a_members_app_id_and_folder_expand_before_they_match() {
        let store = store_from_text(
            "[hive.h]\n\
             [hive_member.h.docs]\norder = 1\nmatch_explorer_folder = %P%/Docs\n\
             [hive_member.h.app]\norder = 2\nmatch_aumid = %P%/Apps/x.exe\n",
        );
        let hive = &store.hives()[0];
        let expand = |text: &str| text.replace("%P%", "C:/Users/L");
        let mut folder = candidate(1, "Docs", 1, true);
        folder.facts.class = "CabinetWClass";
        folder.facts.explorer_folder = Some("C:/Users/L/Docs");
        let mut app = candidate(2, "X", 1, true);
        app.facts.app_user_model_id = Some("C:/Users/L/Apps/x.exe");
        assert!(super::member_matches(&hive.members[0], &folder.facts, &expand));
        assert!(super::member_matches(&hive.members[1], &app.facts, &expand));
        assert!(!super::member_matches(&hive.members[0], &folder.facts, &same));
        assert!(!super::member_matches(&hive.members[1], &app.facts, &same));
    }

    const EQUAL: &str = "[hive.h]\n\
        [hive_member.h.left]\norder = 1\nmatch_process = code.exe\n\
        [hive_member.h.right]\norder = 2\nmatch_process = CODE.EXE\n";

    fn at(x: i64) -> Spot {
        Spot { screen: 0, x, y: 500 }
    }

    /// The members saved at the left (400) and the right (1400), and the
    /// windows at `windows`, by candidate.
    fn spots(windows: &[i64]) -> PlaceSpots {
        PlaceSpots {
            members: vec![("left".to_owned(), at(400)), ("right".to_owned(), at(1400))],
            candidates: windows.iter().enumerate().map(|(index, x)| (index, at(*x))).collect(),
        }
    }

    #[test]
    fn equal_members_each_take_the_window_nearest_their_place_whatever_was_used_last() {
        let store = store_from_text(EQUAL);
        let hive = &store.hives()[0];
        let candidates = [candidate(1, "a", 9, true), candidate(2, "b", 1, true)];
        let placed = spots(&[1450, 380]);
        let bound = HiveBindings::default().bind(hive, &candidates, &same, &placed);
        assert_eq!(bound, [("left".to_owned(), Some(1)), ("right".to_owned(), Some(0))]);
        let contest = HiveBindings::default().contest(hive, &candidates, &same);
        assert_eq!((contest.members.len(), contest.candidates.len()), (2, 2), "rules equal ignoring case compete");
        let bound = HiveBindings::default().bind(hive, &candidates, &same, &NONE);
        assert_eq!(bound[0].1, Some(0), "no place read: the first member takes the window used last");
        let lone = [candidate(1, "a", 9, true)];
        assert!(HiveBindings::default().contest(hive, &lone, &same).members.is_empty(), "one window: no contest");
    }

    #[test]
    fn a_window_seeded_to_its_member_beats_the_nearest_place() {
        let store = store_from_text(EQUAL);
        let hive = &store.hives()[0];
        let candidates = [candidate(1, "a", 9, true), candidate(2, "b", 1, true)];
        let mut bindings = HiveBindings::default();
        bindings.rebind("h", "left", &candidates[0]);
        let bound = bindings.bind(hive, &candidates, &same, &spots(&[1450, 380]));
        assert_eq!(bound[0].1, Some(0), "the step's own window, though the other stands nearer");
        assert_eq!(bound[1].1, Some(1));
        assert_eq!(bindings.live_member("h", &candidates[0]), Some("left"));
        assert_eq!(HiveBindings::default().live_member("h", &candidates[0]), None, "a guess is not live");
    }
}
