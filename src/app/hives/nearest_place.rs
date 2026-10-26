//! Which of a hive's equal members takes which window: each takes the window
//! nearest the place it was saved at in the hive's arrangement. A spot is a
//! centre in one screen's physical pixels; two spots compare only on the same
//! screen. The pairs go greedily, the smallest first, by: a window on the
//! member's own screen before any other, then the shorter distance, then the
//! window used more lately, then the earlier window, then the earlier member.
//! With no spot anywhere, that is exactly the rule of most recent use: the
//! earliest member takes the window used last. Members are equal when their
//! rules are the same, ignoring case; a member is of a window's app by its
//! AppUserModelID, else its program.

// -- Std Imports --
use std::cmp::Reverse;

// -- Crate Imports --
use crate::app::windows::matcher::WindowFacts;
use crate::config::{HiveMember, PlacementRect, TitleRule, WHOLE};

/// A centre in one screen's physical pixels, that screen by its place among
/// the screens connected now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) struct Spot {
    pub(in crate::app) screen: usize,
    pub(in crate::app) x: i64,
    pub(in crate::app) y: i64,
}

/// A rectangle in physical pixels: left, top, right, bottom.
pub(in crate::app) type PixelEdges = (i32, i32, i32, i32);

/// Where the members of a hive's competing equal groups were saved, by
/// member id, and where the windows they compete for stand, by candidate
/// index. Empty when no group competes or no place could be read.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct PlaceSpots {
    pub(in crate::app) members: Vec<(String, Spot)>,
    pub(in crate::app) candidates: Vec<(usize, Spot)>,
}

impl PlaceSpots {
    /// Where the member `id` was saved.
    pub(in crate::app) fn member(&self, id: &str) -> Option<Spot> {
        self.members.iter().find(|(member, _)| member == id).map(|(_, spot)| *spot)
    }

    /// Where the candidate at `index` stands.
    pub(in crate::app) fn candidate(&self, index: usize) -> Option<Spot> {
        self.candidates.iter().find(|(at, _)| *at == index).map(|(_, spot)| *spot)
    }
}

/// Whether two members find windows by the same rule, compared ignoring
/// case: then they are equal, and compete for the same windows.
pub(in crate::app) fn same_rule(first: &HiveMember, second: &HiveMember) -> bool {
    let (Some(first), Some(second)) = (&first.matcher, &second.matcher) else {
        return false;
    };
    let text = |one: &Option<String>, other: &Option<String>| match (one, other) {
        (Some(one), Some(other)) => one.to_lowercase() == other.to_lowercase(),
        (None, None) => true,
        _ => false,
    };
    let title = match (&first.title, &second.title) {
        (Some(TitleRule::Contains(one)), Some(TitleRule::Contains(other)))
        | (Some(TitleRule::StartsWith(one)), Some(TitleRule::StartsWith(other)))
        | (Some(TitleRule::Exactly(one)), Some(TitleRule::Exactly(other))) => one.to_lowercase() == other.to_lowercase(),
        (None | Some(TitleRule::Any), None | Some(TitleRule::Any)) => true,
        _ => false,
    };
    title
        && text(&first.app_user_model_id, &second.app_user_model_id)
        && text(&first.process, &second.process)
        && text(&first.process_path, &second.process_path)
        && text(&first.class, &second.class)
        && text(&first.explorer_folder, &second.explorer_folder)
}

/// Whether `member` is of the app the window `facts` describes: by its
/// AppUserModelID when both name one, else by its program's file name.
pub(in crate::app) fn same_app(member: &HiveMember, facts: &WindowFacts<'_>) -> bool {
    let Some(matcher) = &member.matcher else {
        return false;
    };
    if let (Some(written), Some(window)) = (&matcher.app_user_model_id, facts.app_user_model_id) {
        return written.eq_ignore_ascii_case(window);
    }
    let program = facts.image_path.rsplit(['\\', '/']).next().unwrap_or(facts.image_path);
    let written = matcher.process.as_deref().or(matcher.process_path.as_deref().map(|path| path.rsplit(['\\', '/']).next().unwrap_or(path)));
    written.is_some_and(|written| written.eq_ignore_ascii_case(program))
}

/// The centre of `rect`, in ten-thousandths of the work area `work` of the
/// screen `screen`, in that screen's pixels.
pub(in crate::app) fn saved_spot(screen: usize, rect: PlacementRect, work: PixelEdges) -> Spot {
    let (left, top, right, bottom) = work;
    let along = |start: i32, end: i32, offset: u16, length: u16| {
        let span = i64::from(end) - i64::from(start);
        i64::from(start) + span * (2 * i64::from(offset) + i64::from(length)) / (2 * i64::from(WHOLE))
    };
    Spot {
        screen,
        x: along(left, right, rect.left, rect.width),
        y: along(top, bottom, rect.top, rect.height),
    }
}

/// The centre of a window's frame `frame` on the screen `screen`.
pub(in crate::app) fn frame_spot(screen: usize, frame: PixelEdges) -> Spot {
    let (left, top, right, bottom) = frame;
    Spot {
        screen,
        x: (i64::from(left) + i64::from(right)) / 2,
        y: (i64::from(top) + i64::from(bottom)) / 2,
    }
}

/// How a pair ranks, the smallest first: off the member's screen, squared
/// distance, most recent use, candidate index, member order.
type PairKey = (u8, i64, Reverse<u64>, usize, usize);

/// How near the window at `window` is to the member saved at `saved`: on its
/// own screen first, then by squared distance.
fn nearness(saved: Option<Spot>, window: Option<Spot>) -> (u8, i64) {
    match (saved, window) {
        (Some(saved), Some(window)) if saved.screen == window.screen => {
            let (across, down) = (saved.x - window.x, saved.y - window.y);
            (0, across * across + down * down)
        }
        _ => (1, 0),
    }
}

/// Pair `members` (each its place in the hive's member order and its saved
/// spot) with `candidates` (each its index, its spot and when it was last in
/// front), greedily, the smallest pair first. Returns each pair as (member
/// order, candidate index); a member left over takes nothing.
pub(in crate::app) fn pair_by_place(
    members: &[(usize, Option<Spot>)],
    candidates: &[(usize, Option<Spot>, u64)],
) -> Vec<(usize, usize)> {
    let mut members: Vec<(usize, Option<Spot>)> = members.to_vec();
    let mut candidates: Vec<(usize, Option<Spot>, u64)> = candidates.to_vec();
    let mut pairs = Vec::new();
    while !members.is_empty() && !candidates.is_empty() {
        let mut best: Option<(PairKey, usize, usize)> = None;
        for (at_member, (order, saved)) in members.iter().enumerate() {
            for (at_candidate, (index, spot, last_active)) in candidates.iter().enumerate() {
                let (class, distance) = nearness(*saved, *spot);
                let key = (class, distance, Reverse(*last_active), *index, *order);
                if best.as_ref().is_none_or(|(kept, ..)| key < *kept) {
                    best = Some((key, at_member, at_candidate));
                }
            }
        }
        let Some((_, at_member, at_candidate)) = best else {
            break;
        };
        let (order, _) = members.remove(at_member);
        let (index, _, _) = candidates.remove(at_candidate);
        pairs.push((order, index));
    }
    pairs
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Spot, frame_spot, pair_by_place, saved_spot};
    use crate::config::PlacementRect;

    fn at(screen: usize, x: i64, y: i64) -> Option<Spot> {
        Some(Spot { screen, x, y })
    }

    #[test]
    fn a_saved_rect_and_a_frame_centre_in_the_screen_s_pixels() {
        let right_half = PlacementRect { left: 5000, top: 0, width: 5000, height: 10000 };
        assert_eq!(saved_spot(1, right_half, (0, 0, 1920, 1040)), Spot { screen: 1, x: 1440, y: 520 });
        assert_eq!(frame_spot(0, (100, 50, 300, 250)), Spot { screen: 0, x: 200, y: 150 });
    }

    #[test]
    fn each_member_takes_the_window_nearest_its_place_whatever_was_used_last() {
        let members = [(0, at(0, 400, 500)), (1, at(0, 1400, 500))];
        let candidates = [(0, at(0, 1450, 520), 9), (1, at(0, 380, 480), 1)];
        assert_eq!(pair_by_place(&members, &candidates), [(0, 1), (1, 0)]);
    }

    #[test]
    fn a_window_on_the_member_s_screen_beats_a_nearer_number_on_another() {
        let members = [(0, at(1, 100, 100))];
        let candidates = [(0, at(0, 100, 100), 9), (1, at(1, 1800, 900), 1)];
        assert_eq!(pair_by_place(&members, &candidates), [(0, 1)]);
    }

    #[test]
    fn with_no_spots_the_earliest_member_takes_the_window_used_last() {
        let members = [(0, None), (1, None), (2, None)];
        let candidates = [(0, None, 3), (1, None, 7), (2, None, 7)];
        assert_eq!(pair_by_place(&members, &candidates), [(0, 1), (1, 2), (2, 0)]);
        assert_eq!(pair_by_place(&members[..1], &[]), [], "no window, nothing taken");
        assert_eq!(pair_by_place(&members[..1], &candidates), [(0, 1)], "a lone member takes the most recent");
    }

    #[test]
    fn equal_distances_go_to_the_window_used_later_then_the_earlier_member() {
        let members = [(0, at(0, 0, 0)), (1, at(0, 0, 0))];
        let candidates = [(0, at(0, 10, 0), 1), (1, at(0, 0, 10), 5)];
        assert_eq!(pair_by_place(&members, &candidates), [(0, 1), (1, 0)]);
    }
}
