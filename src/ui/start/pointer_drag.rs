//! The pointer's side of arranging: a primary press on a tile, a group, a
//! label in edit mode, a group's tile, an item in a tab, a size handle (on
//! the page or in a tab) or a panel's grip arms; 8 DIP of movement lifts it into a drag; the drag
//! follows every move and wakes on its deadlines; the release ends it
//! (`pointer_drop`). A group's, a label's or a panel's handle sizes it a cell
//! at a time. Out of edit mode a label never arms, in a tab as on the page;
//! in it a side panel item or icon arms too, and moves in the panel
//! (`side::drag`).
//! In edit mode a press on a tab's pill that moves drags the tab along its
//! strip instead. A capture lost mid-drag (Alt+Tab, an elevation prompt, a
//! display change) cancels like Esc does.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::drag::{DragSession, DragSource, LIFT_DISTANCE, Press, PressTarget};
use super::side::SideHold;
use super::{Start, StartAction, StartOutcome, Target};
use super::tiles::plate_of;
use crate::config::{
    FootprintBounds, GROUP_FOOTPRINTS, LABEL_FOOTPRINTS, PANEL_FOOTPRINTS, StartItem, StartPage, TileSize,
};
use crate::render::LogicalPoint;

/// The bounds a freeform item's handle sizes it within: `None` for a tile,
/// which keeps its four sizes.
fn freeform_of(item: &StartItem) -> Option<FootprintBounds> {
    match item {
        StartItem::Folder { .. } => Some(GROUP_FOOTPRINTS),
        StartItem::Label(_) => Some(LABEL_FOOTPRINTS),
        StartItem::Panel(_) => Some(PANEL_FOOTPRINTS),
        StartItem::Tile(_) => None,
    }
}

impl Start {
    /// A primary press on `target`: arm it when it can lift.
    pub(super) fn arm_press(
        &mut self,
        target: Target,
        position: LogicalPoint,
        touch: bool,
        shift: bool,
        control: bool,
        now: Instant,
    ) {
        // Out of edit mode a label in a tab is a heading, as on the page.
        let heading = |index: usize, inner: usize| {
            !self.arrange.editing && matches!(self.inner_items(index).0.get(inner), Some(StartItem::Label(_)))
        };
        let press_target = match target {
            Target::Tile(index) => PressTarget::Tile(index),
            Target::FolderItem(index) => PressTarget::FolderItem(index),
            Target::ResizeHandle(index) | Target::Grip(index) => PressTarget::Handle(index),
            Target::Inner(index, inner) if !heading(index, inner) => PressTarget::Inner(index, inner),
            Target::InnerHandle(index, inner) => PressTarget::InnerHandle(index, inner),
            Target::Pill(index, tab) => PressTarget::Pill(index, tab),
            Target::SideItem(index) if self.side_editable() => PressTarget::Side(index, None),
            Target::SideIcon(index, entry) if self.side_editable() => PressTarget::Side(index, Some(entry)),
            _ => return,
        };
        self.arrange.press = Some(Press {
            target: press_target,
            start: position,
            at: now,
            touch,
            shift,
            control,
            moved: false,
            held: false,
        });
    }

    /// Whether `press`, armed on a size handle on the page `before` showed,
    /// holds once the layout changed: the same item is still under it, so a
    /// name its own press committed lands without letting the handle go.
    pub(super) fn handle_press_holds(&self, press: &Press, before: Option<&StartPage>) -> bool {
        let record = |item: Option<&StartItem>| item.and_then(StartItem::record).map(str::to_owned);
        let (was, is) = match press.target {
            PressTarget::Handle(index) => (
                record(before.and_then(|page| page.items.get(index))),
                record(self.current_items().get(index)),
            ),
            PressTarget::InnerHandle(index, inner) => {
                let held = match before.and_then(|page| page.items.get(index)) {
                    Some(StartItem::Panel(panel)) => panel.tabs.get(self.shown_tab_of(panel)),
                    _ => None,
                };
                let was = record(held.and_then(|tab| tab.items.get(inner)));
                (was, record(self.inner_items(index).0.get(inner)))
            }
            _ => return false,
        };
        was.is_some() && was == is
    }

    /// The pointer moved with a press armed or a drag under way.
    pub(super) fn drag_moved(
        &mut self,
        position: LogicalPoint,
        now: Instant,
    ) -> Option<StartOutcome> {
        if self.arrange.tab_drag.is_some() {
            self.tab_drag_moved(position);
            return Some(StartOutcome::redraw(true));
        }
        if self.arrange.side_drag.is_some() {
            return Some(self.side_drag_moved(position));
        }
        // The open group's tiles as drawn before the move, the lifted one
        // still in its slot when it lifts now.
        let group_before = self.group_places();
        if self.arrange.drag.is_none() {
            let press = self.arrange.press.as_mut()?;
            let distance = (position.x - press.start.x).hypot(position.y - press.start.y);
            if distance < LIFT_DISTANCE || press.moved {
                return Some(StartOutcome::unchanged());
            }
            press.moved = true;
            let press = *press;
            if let PressTarget::Pill(panel, tab) = press.target {
                // Only edit mode moves a tab; a pill pressed outside it stays put.
                if !self.arrange.editing {
                    return Some(StartOutcome::unchanged());
                }
                self.begin_tab_drag(panel, tab);
                self.tab_drag_moved(position);
                return Some(StartOutcome::redraw(true));
            }
            if let PressTarget::Side(index, entry) = press.target {
                self.begin_side_drag(SideHold { index, entry }, position);
                return Some(StartOutcome::redraw(true));
            }
            // With Lock Start layout on, a drag outside edit mode does nothing.
            if self.arrange.layout_locked && !self.arrange.editing {
                return Some(StartOutcome::unchanged());
            }
            self.lift(press, position, now)?;
        }
        let before = self.spot_places();
        let mut session = self.arrange.drag.take()?;
        let effects = session.update(&self.drag_frame(), position, now);
        self.arrange.drag = Some(session);
        self.apply_drag_effects(effects, &before, now);
        self.reflow_group_from(&group_before, now);
        self.aim_tile_at_side(position);
        self.motion.page_changed_in_place();
        Some(StartOutcome {
            redraw: true,
            action: StartAction::None,
            deadline: self.deadline(),
        })
    }

    /// Lift what `press` armed on.
    fn lift(&mut self, press: Press, position: LogicalPoint, now: Instant) -> Option<()> {
        let places = self.item_places();
        let place = |index: usize| {
            places
                .iter()
                .find(|(item, _)| *item == index)
                .map(|(_, rect)| *rect)
        };
        let (source, address, item, origin) = match press.target {
            PressTarget::Tile(index) | PressTarget::Handle(index) => {
                let source = match press.target {
                    PressTarget::Handle(_) => DragSource::Resize,
                    _ => DragSource::Page,
                };
                let item = self.current_items().get(index)?;
                (source, self.address_of(index, None)?, Some(item), place(index)?)
            }
            PressTarget::Inner(index, inner) | PressTarget::InnerHandle(index, inner) => {
                let item = self.inner_items(index).0.get(inner)?;
                let source = match press.target {
                    PressTarget::InnerHandle(..) => DragSource::Resize,
                    _ => DragSource::Page,
                };
                (
                    source,
                    self.inner_address(index, inner, None)?,
                    Some(item),
                    self.inner_place(index, inner)?,
                )
            }
            PressTarget::FolderItem(inner) => (
                DragSource::Folder,
                self.open_folder_address(Some(inner))?,
                None,
                self.folder_item_rect(inner)?,
            ),
            PressTarget::Pill(..) | PressTarget::Side(..) => return None,
        };
        let freeform = item.and_then(freeform_of);
        let size = item.map_or(TileSize::Medium, plate_of);
        let footprint = item.map(|item| item.footprint().cells());
        let panel = matches!(item, Some(StartItem::Panel(_)));
        let mut session = DragSession::begin(source, address, freeform.is_some(), size, origin, (position, now));
        session.footprint = footprint.unwrap_or(session.footprint);
        session.freeform = freeform;
        session.panel = panel;
        self.arrange.drag = Some(session);
        self.arrange.menu = None;
        self.pressed = None;
        self.hover = None;
        Some(())
    }
}
