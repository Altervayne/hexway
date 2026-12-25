//! What a hover card belongs to and stands on: an element of a bar, a
//! hidden icon's cell on the tray's open face, or a toolbar button on the
//! window list's preview; what is up that holds a card off; where its
//! element is now, and whether the card goes because it moved, or slides along
//! with a dock's icon growing under the pointer; and the bar edge, DPI, window
//! and work area it is placed against. A face's or a preview's card stands off
//! the bar the surface opened from.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_stand::clear_of_docks;
use super::placement::card_placement;
use super::hover_card::OFF_BAR;
use crate::app::status::CardBlockers;
use crate::config::{BarPart, DockEdge};
use crate::platform::{ScreenRectangle, WindowHandle};
use crate::render::{DpiScale, LogicalRect};
use crate::ui::{CARD_MARGIN, CardTarget};

/// What a card belongs to: its bar, or the tray's face, and its element.
pub(super) type CardOwner = (WindowHandle, CardTarget);

impl AppState {
    /// What is up that a card may not show over: Start, a menu or the window
    /// list's surface, a status panel, a drag, or a lost render device.
    pub(super) fn card_blockers(&self) -> CardBlockers {
        CardBlockers {
            start: self.start.visible,
            menu: self.flyout.visible,
            panel: self.status_flyout.visible.then(|| self.tray_panel_open() || self.history_panel_open()),
            drag: self.bars.iter().any(|instance| instance.bar.is_dragging()) || self.tray_dragging(),
            device_lost: self.render_device_lost,
        }
    }

    /// After a frame of the bar `window`: a card on one of its elements goes
    /// once the element moved, and a window button's once the list that
    /// landed took the pointer's hover off it. A pointer that left an element
    /// is the card's own timing to follow.
    pub(in crate::app::state) fn follow_card_anchor(&mut self, window: WindowHandle) {
        let Some((owner, anchor, _)) = self.status.card.showing else {
            return;
        };
        if owner.0 != window || self.on_face(owner) || self.on_preview(owner) {
            return;
        }
        let now = self.card_anchor(owner);
        let on_dock = self.bars.iter().any(|bar| bar.handle == window && bar.spec.part == BarPart::Dock);
        match card_follow(on_dock, anchor, now, matches!(owner.1, CardTarget::PinnedApp(_))) {
            CardFollow::Stay => {}
            CardFollow::Slide(now) => self.slide_card(owner, now),
            CardFollow::Hide => self.hide_hover_card(),
        }
    }

    /// Move the card over its element, now at `anchor`; nothing is drawn again.
    fn slide_card(&mut self, owner: CardOwner, anchor: LogicalRect) {
        let Some(card) = self.status.card.window.as_ref() else {
            return;
        };
        let (handle, bounds) = (card.handle, card.handle.screen_bounds());
        let Some((_, placed)) = self.card_place(owner, anchor, |_| (bounds.width(), bounds.height())) else {
            return;
        };
        if placed != bounds {
            handle.move_keeping_order(placed);
        }
        if let Some((_, at, _)) = self.status.card.showing.as_mut() {
            *at = anchor;
        }
    }

    /// Whether `owner` is an element of the tray's face.
    pub(super) fn on_face(&self, owner: CardOwner) -> bool {
        owner.0 == self.status_flyout.handle
    }

    /// Whether `owner` is a toolbar button on the window list's preview.
    pub(super) fn on_preview(&self, owner: CardOwner) -> bool {
        owner.0 == self.flyout.handle
    }

    /// Whether no card may show for `owner` now: a toolbar button's shows
    /// over its own preview, where any other is held off.
    pub(super) fn card_busy(&self, owner: Option<CardOwner>) -> bool {
        let mut blockers = self.card_blockers();
        blockers.menu &= !owner.is_some_and(|owner| self.on_preview(owner));
        blockers.block(owner.is_some_and(|owner| self.on_face(owner)))
    }

    /// Where `owner`'s element is now, in its window's DIPs; `None` once the
    /// pointer is off it.
    pub(super) fn card_anchor(&self, (window, target): CardOwner) -> Option<LogicalRect> {
        if self.on_face((window, target)) {
            if let CardTarget::HistoryAction(act) = target {
                return self.history_action_hovered().filter(|(hovered, _)| *hovered == act).map(|(_, rect)| rect);
            }
            let (id, rect) = self.tray_face_hovered()?;
            return (CardTarget::TrayIcon(id) == target).then_some(rect);
        }
        if self.on_preview((window, target)) {
            let (rect, shown, id) = self.flyout.flyout.as_ref()?.hovered_toolbar_button()?;
            return (CardTarget::ThumbButton { window: shown, id } == target).then_some(rect);
        }
        let instance = self.bars.iter().find(|instance| instance.handle == window)?;
        instance.bar.hovered_card().filter(|(hovered, _)| *hovered == target).map(|(_, rect)| rect)
    }

    /// What `owner`'s card stands on: its bar's edge, the DPI and the screen
    /// rect of the window its element is in, that screen's work area, and
    /// what the card stands off: the bar's own ground, or `None` on a surface
    /// off the bar (the tray's face or the preview), whose card stands off its
    /// element over the rest.
    fn card_ground(&self, owner: CardOwner, anchor: LogicalRect) -> Option<(DockEdge, u32, ScreenRectangle, ScreenRectangle, Option<ScreenRectangle>)> {
        let surface = if self.on_face(owner) {
            Some((self.status_flyout.handle, self.status_flyout.opened_for?.0))
        } else if self.on_preview(owner) {
            Some((self.flyout.handle, self.flyout.opened_for?.0))
        } else {
            None
        };
        let bar_window = surface.map_or(owner.0, |(_, bar)| bar);
        let bar = self.bars.iter().find(|bar| bar.handle == bar_window)?;
        let (window, dpi) = surface.map_or((bar.handle, bar.dpi), |(window, _)| (window, window.dpi()));
        let stand = if surface.is_some() { bar.stand() } else { bar.stand_over(anchor) };
        let work_area = match surface {
            Some(_) => clear_of_docks(&self.bars, bar.monitor_bounds, bar.work_area_beside()),
            None => bar.stand_among(&self.bars).work_area,
        };
        Some((bar.spec.edge, dpi, window.screen_bounds(), work_area, surface.is_none().then_some(stand.bounds)))
    }

    /// Where `owner`'s card stands over its element at `anchor`, as large as
    /// `size` says at the scale it is drawn at, and that DPI.
    pub(super) fn card_place(
        &self,
        owner: CardOwner,
        anchor: LogicalRect,
        size: impl FnOnce(DpiScale) -> (i32, i32),
    ) -> Option<(u32, ScreenRectangle)> {
        let (edge, dpi, bounds, work_area, ground) = self.card_ground(owner, anchor)?;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let physical = |value: f32| scale.logical_to_physical(value);
        let anchor_screen = ScreenRectangle {
            left: bounds.left + physical(anchor.left),
            top: bounds.top + physical(anchor.top),
            right: bounds.left + physical(anchor.right),
            bottom: bounds.top + physical(anchor.bottom),
        };
        // A face's card stands off its cell, over the face's other cells.
        let inner = ground.unwrap_or(anchor_screen);
        Some((dpi, card_placement((edge, inner, anchor_screen), size(scale), (physical(OFF_BAR), physical(CARD_MARGIN)), work_area)))
    }
}

/// What a card does after a frame of its bar.
#[derive(Clone, Copy, Debug, PartialEq)]
enum CardFollow {
    Stay,
    /// Along with its icon, now there.
    Slide(LogicalRect),
    Hide,
}

/// A card standing on `anchor` slides along on a dock, whose icons grow under
/// the pointer, and goes elsewhere once its element moved.
fn card_follow(on_dock: bool, anchor: LogicalRect, now: Option<LogicalRect>, button: bool) -> CardFollow {
    match now {
        Some(now) if on_dock && now != anchor => CardFollow::Slide(now),
        _ if card_moved(anchor, now, button) => CardFollow::Hide,
        _ => CardFollow::Stay,
    }
}

/// Whether a card standing on `anchor` goes now that its element is at
/// `now`: it moved, or a window button's lost the hover to a list that
/// landed (`button`); an element the pointer left keeps the card's timing.
fn card_moved(anchor: LogicalRect, now: Option<LogicalRect>, button: bool) -> bool {
    match now {
        Some(now) => now != anchor,
        None => button,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CardFollow, card_follow, card_moved};
    use crate::render::LogicalRect;
    use crate::ui::Bar;

    #[test]
    fn a_card_slides_with_a_dock_s_icon_and_goes_with_any_other_bar_s() {
        let mut bar = Bar::dock_for_test(9, 1920.0);
        let first = bar.window_button_rect(crate::ui::WindowButtonHit::Slot(3)).expect("its button");
        bar.point_for_test(first.left + 10.0);
        let before = bar.hovered_card().expect("a card").1;
        assert!(before.top < first.top, "over the grown icon");
        assert_eq!(card_follow(true, before, Some(before), true), CardFollow::Stay);
        bar.point_for_test(first.left + 40.0);
        let after = bar.hovered_card().expect("the same icon's").1;
        assert!(after != before);
        assert_eq!(card_follow(true, before, Some(after), true), CardFollow::Slide(after));
        assert_eq!(card_follow(false, before, Some(after), true), CardFollow::Hide);
        assert_eq!(card_follow(true, before, None, true), CardFollow::Hide, "the pointer went off it");
        assert_eq!(card_follow(true, before, None, false), CardFollow::Stay);
    }

    #[test]
    fn a_card_goes_when_its_element_moves_and_a_button_s_when_it_lost_the_hover() {
        let at = |left: f32| LogicalRect { left, top: 0.0, right: left + 40.0, bottom: 40.0 };
        assert!(!card_moved(at(10.0), Some(at(10.0)), true), "still where it stands");
        assert!(card_moved(at(10.0), Some(at(54.0)), false), "the clock moved over");
        assert!(card_moved(at(10.0), None, true), "a window button the landed list took the hover off");
        assert!(!card_moved(at(10.0), None, false), "the pointer left: the card's timing decides");
    }
}
