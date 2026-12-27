//! Dragging a window button onto another, or onto a hive. While the ridden
//! button's centre rests over the middle half of another app's button where
//! it stands now, or anywhere over a hive, it aims there; once the
//! application's timer arms the aim, the target wears the drop ring and a
//! release makes a new hive of the two, or adds the dragged windows to the
//! hive, the buttons flying home. A release before the arm, or off any
//! target, only reorders. A
//! button with no window, a pinned app not running, never aims nor is aimed
//! at, and neither does one of Hexway's own windows, which no hive holds.

// -- Crate Imports --
use super::Bar;
use super::dock::{back_plate_rect, dock_shape};
use super::spec::Orientation;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalPoint, LogicalRect, RenderContext, Shape};

/// The drop ring's width, and how far inside the target it runs.
const RING_WIDTH: f32 = 2.0;
const RING_INSET: f32 = 2.0;
/// The ring's corners round an icon of the dock.
const DOCK_RING_RADIUS: f32 = 12.0;

/// What a dragged button aims at: another app's button, or a hive, by key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeTarget {
    Button(u64),
    Hive(u64),
}

/// The aim under way, and whether its rest has armed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct MergeAim {
    pub(super) target: MergeTarget,
    pub(super) armed: bool,
}

/// What a release on an armed target makes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MergeDrop {
    /// A new hive of the dragged button's windows and the target's.
    NewHive { dragged: u64, with: u64 },
    /// The dragged button's windows added to the hive.
    AddToHive { dragged: u64, hive: u64 },
}

impl Bar {
    /// What the ridden button at `ridden` aims at, among the shown buttons at
    /// `places` in the drag's order and the hives; the dragged one is `key`.
    pub(super) fn merge_target(&self, key: u64, ridden: LogicalRect, places: &[LogicalRect]) -> Option<MergeTarget> {
        let joins = |slot: u64| self.window_list.slot(slot).is_some_and(|slot| slot.windows > 0 && !slot.own);
        if !joins(key) {
            return None;
        }
        let centre = super::button_drag::centre(ridden);
        let hive = self.window_elements().find(|element| {
            self.window_list
                .slot(element.path.item)
                .is_some_and(|slot| slot.hive.is_some())
                && element.visual.contains(centre)
        });
        if let Some(hive) = hive {
            return Some(MergeTarget::Hive(hive.path.item));
        }
        self.drag
            .order
            .iter()
            .zip(places)
            .find(|(slot, place)| **slot != key && joins(**slot) && self.middle_half(**place, centre))
            .map(|(slot, _)| MergeTarget::Button(*slot))
    }

    /// Whether `point` is over the middle half of `place` along the bar.
    fn middle_half(&self, place: LogicalRect, point: LogicalPoint) -> bool {
        let (start, end, main) = match self.spec.orientation() {
            Orientation::Horizontal => (place.left, place.right, point.x),
            Orientation::Vertical => (place.top, place.bottom, point.y),
        };
        let quarter = (end - start) / 4.0;
        place.contains(point) && main >= start + quarter && main <= end - quarter
    }

    /// Aim at `target`, or at nothing. Returns whether a new aim began, so
    /// its rest starts timing.
    pub(super) fn aim_merge(&mut self, target: Option<MergeTarget>) -> bool {
        let kept = self.drag.merge.filter(|aim| Some(aim.target) == target);
        let began = kept.is_none() && target.is_some();
        self.drag.merge = kept.or(target.map(|target| MergeAim { target, armed: false }));
        began
    }

    /// The rest over the aimed target was long enough: it arms. Returns
    /// whether the bar repaints.
    pub fn arm_merge(&mut self) -> bool {
        match self.drag.merge.as_mut() {
            Some(aim) if !aim.armed && self.drag.lifted && !self.drag.returning => {
                aim.armed = true;
                true
            }
            _ => false,
        }
    }

    /// The drag ends with nothing made or moved, its buttons flying home:
    /// Esc. Returns whether one was under way.
    pub fn cancel_drag(&mut self) -> bool {
        self.drag_cancel()
    }

    /// The button being dragged, by key.
    pub fn dragged_slot(&self) -> Option<u64> {
        self.drag.pressed.map(|(key, _)| key)
    }

    /// The aimed target, and whether it is armed.
    pub fn merge_aim(&self) -> Option<(MergeTarget, bool)> {
        self.drag.merge.map(|aim| (aim.target, aim.armed))
    }

    /// A release with an armed aim: what it makes, the buttons flying home.
    pub(super) fn merge_release(&mut self) -> Option<MergeDrop> {
        let aim = self.drag.merge.filter(|aim| aim.armed && self.drag.lifted && !self.drag.returning)?;
        let (dragged, _) = self.drag.pressed?;
        self.fly_home();
        Some(match aim.target {
            MergeTarget::Button(with) => MergeDrop::NewHive { dragged, with },
            MergeTarget::Hive(hive) => MergeDrop::AddToHive { dragged, hive },
        })
    }

    /// The drop ring on an armed target.
    pub(super) fn draw_merge_ring(
        &self,
        context: &mut RenderContext<'_>,
        layout: &super::layout::BarLayout,
        palette: &Palette,
    ) -> Result<(), RenderError> {
        let Some(MergeAim { target, armed: true }) = self.drag.merge else {
            return Ok(());
        };
        let key = match target {
            MergeTarget::Button(key) | MergeTarget::Hive(key) => key,
        };
        let Some(element) = layout.elements.iter().find(|element| {
            element.kind == super::spec::ModuleKind::WindowList && element.path.item == key
        }) else {
            return Ok(());
        };
        let around = match layout.dock_plate() {
            Some((_, step)) => back_plate_rect(element.visual, step),
            None => element.visual,
        };
        let bounds = LogicalRect {
            left: around.left + RING_INSET,
            top: around.top + RING_INSET,
            right: around.right - RING_INSET,
            bottom: around.bottom - RING_INSET,
        };
        let shape = match (self.spec.is_dock(), self.spec.is_console()) {
            (true, console) => dock_shape(bounds, DOCK_RING_RADIUS, console),
            (false, true) => Shape::Chamfer { bounds, cut: 2.0 },
            (false, false) => Shape::RoundedRect { bounds, radius: 4.0 },
        };
        context.stroke_shape(&shape, RING_WIDTH, palette.accent)
    }
}
