//! Where a hive's competing equal members were saved and the windows they
//! compete for stand, for `nearest_place`. Nothing is read unless an equal
//! group competes (two or more unbound members with the same rule, two or
//! more windows they could take); then the screens, the hive's arrangement
//! and those windows' frames are read once, and kept until the window model
//! changes, so a bar drawn again reads nothing. A minimized window has no
//! spot.

// -- Std Imports --
use std::cell::RefCell;

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_screens::HiveScreen;
use super::super::hive_state::expanded_path;
use crate::app::hives::binding::{BoundMembers, Candidate};
use crate::app::hives::nearest_place::{PlaceSpots, Spot, frame_spot, saved_spot};
use crate::app::windows::model::WindowModel;
use crate::config::{HiveRecord, choose_arrangement};
use crate::platform::ScreenRectangle;

/// When the window model last changed: its windows, its newest serial and
/// the last time one came forward.
type ModelStamp = (usize, u64, u64);

/// The spots read for one state of the window model, by hive as it was
/// read: a hive edited since reads again.
type KeptSpots = (ModelStamp, Vec<(HiveRecord, PlaceSpots)>);

/// The spots kept, until the window model changes.
#[derive(Default)]
pub(in crate::app::state) struct SpotsMemo {
    kept: RefCell<Option<KeptSpots>>,
}

/// The stamp of `model` now.
fn stamp_of(model: &WindowModel) -> ModelStamp {
    let last_forward = model.entries().iter().map(|entry| entry.last_active).max().unwrap_or(0);
    (model.entries().len(), model.last_serial(), last_forward)
}

/// The edges of `rectangle`.
fn edges(rectangle: ScreenRectangle) -> (i32, i32, i32, i32) {
    (rectangle.left, rectangle.top, rectangle.right, rectangle.bottom)
}

impl AppState {
    /// The spots `hive`'s competing equal members and their windows among
    /// `candidates` take: kept per state of the window model, and empty
    /// with no group competing.
    pub(in crate::app::state) fn hive_spots(&self, hive: &HiveRecord, candidates: &[Candidate<'_>]) -> PlaceSpots {
        let stamp = stamp_of(&self.windows.model);
        let memo = &self.hives.spots;
        if let Some((kept, by_hive)) = memo.kept.borrow().as_ref() {
            if *kept == stamp {
                if let Some((_, spots)) = by_hive.iter().find(|(read, _)| read == hive) {
                    return spots.clone();
                }
            }
        }
        let spots = self.read_spots(hive, candidates);
        let mut kept = memo.kept.borrow_mut();
        let by_hive = match kept.as_mut() {
            Some((kept_stamp, by_hive)) if *kept_stamp == stamp => by_hive,
            _ => &mut kept.insert((stamp, Vec::new())).1,
        };
        by_hive.retain(|(read, _)| read.id != hive.id);
        by_hive.push((hive.clone(), spots.clone()));
        spots
    }

    /// What a click would bind of `hive` among `candidates` now, binding
    /// nothing.
    pub(in crate::app::state) fn hive_bound(&self, hive: &HiveRecord, candidates: &[Candidate<'_>]) -> BoundMembers {
        let spots = self.hive_spots(hive, candidates);
        self.hives.bindings.tentative(hive, candidates, &expanded_path, &spots)
    }

    /// Read the spots of the groups that compete, if any does.
    fn read_spots(&self, hive: &HiveRecord, candidates: &[Candidate<'_>]) -> PlaceSpots {
        let contest = self.hives.bindings.contest(hive, candidates, &expanded_path);
        if contest.members.is_empty() {
            return PlaceSpots::default();
        }
        let screens = self.hive_screens();
        let connected: Vec<String> = screens.iter().filter_map(|screen| screen.record.clone()).collect();
        let arrangement = choose_arrangement(&hive.arrangements, &connected);
        let members = contest
            .members
            .iter()
            .filter_map(|member| {
                let placement = arrangement?.placement_of(member)?;
                let screen = screens.iter().position(|screen| screen.record.as_deref() == Some(placement.screen.as_str()))?;
                let spot = saved_spot(screen, placement.rect, edges(screens[screen].work_area));
                Some((member.clone(), spot))
            })
            .collect();
        let candidates = contest
            .candidates
            .iter()
            .filter_map(|at| Some((*at, self.window_spot(candidates.get(*at)?, &screens)?)))
            .collect();
        PlaceSpots { members, candidates }
    }

    /// Where the window of `candidate` stands, unless it is minimized.
    fn window_spot(&self, candidate: &Candidate<'_>, screens: &[HiveScreen]) -> Option<Spot> {
        let entry = self.windows.model.entry_of(candidate.window)?;
        if entry.reading.flags.minimized {
            return None;
        }
        let screen_name = entry.reading.screen.as_deref()?;
        let screen = screens.iter().position(|screen| screen.device_name == screen_name)?;
        Some(frame_spot(screen, edges(candidate.window.visible_frame()?)))
    }
}
