//! What a click would bind, asked without binding: which window each hive
//! member would take among the candidates, the equal groups that compete for
//! windows, the members bound by guess, and the windows one member could be.

// -- Crate Imports --
use super::binding::{BoundMembers, Candidate, Contest, HiveBindings, member_matches};
use super::nearest_place::{PlaceSpots, Spot, pair_by_place, same_rule};
use crate::config::HiveRecord;

impl HiveBindings {
    /// What a click binds of `hive` among `candidates`, binding nothing:
    /// still-bound members keep their windows; the most specific choose
    /// first; an equal group that competes pairs by place (`spots`); any
    /// other member takes the window used last. `contest` gathers the groups
    /// that compete.
    pub(super) fn choose(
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
}
