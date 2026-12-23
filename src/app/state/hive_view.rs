//! What each hive's button shows: its monogram and colour, a segment per
//! member lit while that member's window is open (and, while the hive comes
//! forward, once it has landed), the "3/4" count while some are closed,
//! the held plate while it is the active hive, and a ring while an open
//! window stands elsewhere than the hive saved it. The count after a restart
//! comes from what a click would bind, binding nothing: rebinding happens
//! only on a click.

// -- Crate Imports --
use super::AppState;
use super::hive_capture::pixel_box;
use super::hive_screens::HiveScreen;
use super::hive_state::hive_key;
use super::hive_words::SUGGESTED_NAME;
use crate::app::hives::binding::{BoundMembers, Candidate};
use crate::config::{HiveRecord, TileIcon, capture_rect, choose_arrangement};
use crate::ui::{HiveFace, HiveSegment, IconOf, PictureFit, WindowSlot, hive_monograms};

/// The most segments a button shows.
const MOST_SEGMENTS: usize = 5;

impl AppState {
    /// The hive buttons every bar shows, in the hives' order, and the
    /// colour each member's window wears on its own button, by its handle
    /// bits, when `[hives] member_tabs` is on. `surface_in_front` keeps every
    /// hive from showing as active.
    pub(super) fn hive_slot_views(
        &self,
        surface_in_front: bool,
    ) -> (Vec<WindowSlot>, Vec<(isize, String)>) {
        let hives = self.settings.session.store().hives();
        if hives.is_empty() {
            return (Vec::new(), Vec::new());
        }
        let candidates = self.hive_candidates();
        let screens = self.hive_screens();
        let unnamed = self.catalog().text(SUGGESTED_NAME);
        let names: Vec<&str> = hives.iter().map(|hive| hive.name_or(unnamed)).collect();
        let mut tabs: Vec<(isize, String)> = Vec::new();
        let views = hives
            .iter()
            .zip(hive_monograms(&names))
            .map(|(hive, monogram)| {
                self.hive_slot_view(
                    hive,
                    monogram,
                    &candidates,
                    &screens,
                    surface_in_front,
                    &mut tabs,
                )
            })
            .collect();
        (views, tabs)
    }

    fn hive_slot_view(
        &self,
        hive: &HiveRecord,
        monogram: String,
        candidates: &[Candidate<'_>],
        screens: &[HiveScreen],
        surface_in_front: bool,
        tabs: &mut Vec<(isize, String)>,
    ) -> WindowSlot {
        let bound = self.hive_bound(hive, candidates);
        if let Some(color) = hive
            .appearance
            .color
            .as_ref()
            .filter(|_| self.settings.effective.hives.member_tabs)
        {
            for (_, at) in &bound {
                let bits = at.map(|at| candidates[at].window.bits());
                if let Some(bits) =
                    bits.filter(|bits| !tabs.iter().any(|(tabbed, _)| tabbed == bits))
                {
                    tabs.push((bits, color.clone()));
                }
            }
        }
        let usable: Vec<Option<usize>> = hive
            .members
            .iter()
            .zip(&bound)
            .filter(|(member, _)| member.is_usable())
            .map(|(_, (_, at))| *at)
            .collect();
        let open = usable.iter().filter(|at| at.is_some()).count();
        // While its windows move, a member's segment lights as it lands.
        let landing = self
            .hives
            .switch
            .as_ref()
            .filter(|switch| switch.hive.as_deref() == Some(hive.id.as_str()));
        let segments = usable
            .iter()
            .take(MOST_SEGMENTS)
            .map(|at| match at.map(|at| &candidates[at]) {
                None => HiveSegment::Closed,
                Some(candidate)
                    if !candidate.listed || self.windows.refused.contains(&candidate.window) =>
                {
                    HiveSegment::Unreachable
                }
                Some(candidate) => {
                    let hung = self
                        .windows
                        .model
                        .entry_of(candidate.window)
                        .is_some_and(|entry| entry.reading.flags.hung);
                    let landed =
                        landing.is_none_or(|switch| switch.landed.contains(&candidate.window));
                    match (hung, landed) {
                        (true, _) => HiveSegment::Unreachable,
                        (false, true) => HiveSegment::Open,
                        (false, false) => HiveSegment::Closed,
                    }
                }
            })
            .collect();
        let (icon, monogram, glyph) = hive_mark(hive, monogram);
        WindowSlot {
            key: hive_key(&hive.id),
            icon,
            initial: monogram.chars().next().unwrap_or('H'),
            label: hive.name_or(self.catalog().text(SUGGESTED_NAME)).to_owned(),
            windows: open,
            active: self.hives.active.as_deref() == Some(hive.id.as_str()) && !surface_in_front,
            front: self.hives.active.as_deref() == Some(hive.id.as_str()),
            pinned: false,
            attention: false,
            watched: false,
            hung: false,
            starting: landing.is_some(),
            children: self.hive_member_rows(hive, candidates),
            hive_tab: None,
            own: false,
            own_logo: None,
            face: None,
            badge: Default::default(),
            hive: Some(HiveFace {
                monogram,
                glyph,
                color: hive.appearance.color.clone(),
                segments,
                count: (open > 0 && open < usable.len()).then_some((open, usable.len())),
                changed: self.hive_changed(hive, &bound, candidates, screens),
            }),
        }
    }
}

impl AppState {
    /// Whether an open member of `hive` stands elsewhere than the
    /// arrangement for the screens connected now saves it: on another place
    /// or screen, or maximized where it was saved normal, or the reverse. A
    /// minimized member keeps its place.
    pub(super) fn hive_changed(
        &self,
        hive: &HiveRecord,
        bound: &BoundMembers,
        candidates: &[Candidate<'_>],
        screens: &[HiveScreen],
    ) -> bool {
        let connected: Vec<String> = screens
            .iter()
            .filter_map(|screen| screen.record.clone())
            .collect();
        let Some(arrangement) = choose_arrangement(&hive.arrangements, &connected) else {
            return false;
        };
        bound.iter().any(|(member, at)| {
            let Some(placement) = arrangement.placement_of(member) else {
                return false;
            };
            let (Some(at), Some(screen)) = (
                *at,
                screens
                    .iter()
                    .find(|screen| screen.record.as_deref() == Some(placement.screen.as_str())),
            ) else {
                return false;
            };
            let window = candidates[at].window;
            let Some(entry) = self.windows.model.entry_of(window) else {
                return false;
            };
            let flags = entry.reading.flags;
            if flags.minimized {
                return false;
            }
            if flags.maximized != placement.maximized {
                return true;
            }
            let Some(frame) = window.visible_frame() else {
                return false;
            };
            !flags.maximized
                && capture_rect(pixel_box(frame), pixel_box(screen.work_area)) != placement.rect
        })
    }
}

/// A hive's mark: its own picture, as an icon to ask for, its own letters
/// in place of the monogram, or its own glyph.
pub(super) fn hive_mark(hive: &HiveRecord, monogram: String) -> (Option<IconOf>, String, Option<String>) {
    match &hive.appearance.icon {
        Some(TileIcon::Image(name)) => {
            let fit = PictureFit::Contain;
            (Some(IconOf::AppPicture { name: name.clone(), fit }), monogram, None)
        }
        Some(TileIcon::Letters(letters)) => (None, letters.to_uppercase(), None),
        Some(TileIcon::Glyph(token)) => (None, monogram, Some(token.clone())),
        None => (None, monogram, None),
    }
}
