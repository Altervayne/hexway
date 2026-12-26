//! The bar's pointer handling: events in bar-local DIPs folded into hover and
//! press, a click as a press and release on the same element, and Start
//! anchor a Start click hands up. Hit-testing reads the last frame's layout,
//! so it always matches what is on screen. A click on the far corner's sliver
//! shows the desktop, as Windows' own does.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::Bar;
use super::layout::WidgetPath;
use super::window_list_bar::WindowButtonHit;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::widget::{QuickAction, WidgetAction};
use crate::ui::widgets::MediaPart;

// #################
// # Pointer event #
// #################

/// A pointer interaction in bar-local logical pixels.
pub enum PointerEvent {
    Moved { position: LogicalPoint },
    Exited,
    Pressed { position: LogicalPoint },
    Released { position: LogicalPoint },
}

// #################
// # Input outcome #
// #################

/// Where Start opens from: the rect it opens against, in bar-local DIPs, and
/// on a docked bar the logo's centre, which Start's seam lines up with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StartAnchor {
    pub rect: LogicalRect,
    pub seam_center: Option<LogicalPoint>,
}

/// What one pointer event asks of the application.
pub struct InputOutcome {
    pub needs_redraw: bool,
    pub action: WidgetAction,
    /// Where a click that opens Start opens from.
    pub anchor: Option<StartAnchor>,
    /// The event was a press anywhere on the bar.
    pub pressed: bool,
    /// The press landed on an element whose click opens Start.
    pub pressed_start_toggle: bool,
    /// The press landed on an element whose click opens a status panel, or
    /// whose press opens the app's menu: the action that opens it.
    pub pressed_opens: Option<WidgetAction>,
    /// A left press went down on a window button.
    pub window_press: Option<WindowButtonHit>,
    /// A left press and release on the same window button: a click on it. A
    /// placeholder's click does nothing.
    pub window_click: Option<WindowButtonHit>,
    /// A window button dragged to a new place: its slot's key and its index
    /// in the new order.
    pub reorder: Option<(u64, usize)>,
    /// Dragged buttons began flying home: `end_flight` lets them rest once
    /// the flight is over.
    pub flying_home: bool,
    /// The dock's row shows otherwise than its last frame drew it.
    pub magnified: bool,
    /// The dragged button began resting over another or a hive: the rest
    /// arms it after its time (`arm_merge`).
    pub merge_rest: bool,
    /// A release on an armed target, and what it makes.
    pub merge: Option<super::MergeDrop>,
}

/// The bar's transient pointer state: the element under the pointer, and the
/// one a left press went down on, held until its release.
#[derive(Clone, Copy, Default)]
pub(super) struct InteractionState {
    pub(super) hovered: Option<WidgetPath>,
    pub(super) pressed: Option<WidgetPath>,
    /// A left press went down on the Show desktop sliver.
    pub(super) sliver_pressed: bool,
    /// The pointer is on the Show desktop sliver.
    pub(super) sliver_hovered: bool,
    /// The last pointer position lies in the tray grid's box.
    pub(super) in_tray_grid: bool,
    /// The person's own drop is landing in the tray: nothing holds it back.
    pub(super) drop_lands: bool,
}

impl Bar {
    /// Whether a left press on one of its elements has not been let go; one
    /// whose release another window took still counts.
    pub fn is_pressed(&self) -> bool {
        self.interaction.pressed.is_some()
    }

    /// Fold one pointer event into the interaction state. A repaint is asked
    /// for only when hover or press changed.
    pub fn on_mouse(&mut self, event: PointerEvent) -> InputOutcome {
        let (previous, now) = (self.interaction, Instant::now());
        let event_position = match event {
            PointerEvent::Moved { position } | PointerEvent::Pressed { position } | PointerEvent::Released { position } => {
                Some(position)
            }
            PointerEvent::Exited => None,
        };
        let was_returning = self.drag.returning;
        let mut outcome = InputOutcome {
            needs_redraw: false,
            action: WidgetAction::None,
            anchor: None,
            pressed: false,
            pressed_start_toggle: false,
            pressed_opens: None,
            window_press: None,
            window_click: None,
            reorder: None,
            flying_home: false,
            magnified: false,
            merge_rest: false,
            merge: None,
        };
        let mut dragged = false;
        match event {
            PointerEvent::Moved { position } => {
                dragged = self.interaction.pressed.is_some() && self.drag_move(position);
                if self.drag.lifted {
                    self.hold_magnify(false);
                }
                self.interaction.hovered = self.hover_at(position, now);
                outcome.merge_rest = std::mem::take(&mut self.drag.merge_began);
            }
            // A capture-drag keeps delivering moves, so a leave means the
            // pointer truly left the bar; a press in flight is kept, except
            // the sliver's, and a drag goes back. A lost capture leaves too.
            PointerEvent::Exited => {
                self.interaction.hovered = None;
                self.magnify_left();
                self.interaction.sliver_pressed = false;
                dragged = self.drag_cancel();
            }
            PointerEvent::Pressed { position } => {
                let hit = self.hit_test(position);
                self.hold_magnify(true);
                self.interaction.hovered = hit;
                self.interaction.pressed = hit;
                self.interaction.sliver_pressed = self.on_sliver(position);
                outcome.pressed = true;
                let click = hit.and_then(|path| self.widget_at(path)).map(|widget| widget.on_click());
                outcome.pressed_start_toggle = click == Some(WidgetAction::OpenStart);
                let media_part = if self.is_media_path(hit) { self.press_media_part(position) } else { None };
                outcome.pressed_opens = match click {
                    Some(
                        WidgetAction::OpenCalendar
                        | WidgetAction::OpenQuickSettings
                        | WidgetAction::OpenTray
                        | WidgetAction::OpenHistory
                        | WidgetAction::OpenAppMenu(_),
                    ) => click,
                    Some(WidgetAction::OpenMedia) => (media_part == Some(MediaPart::Title)).then_some(WidgetAction::OpenMedia),
                    _ => None,
                };
                outcome.window_press = hit.and_then(|path| self.window_hit(path));
                if let Some(WindowButtonHit::Slot(key)) = outcome.window_press {
                    self.drag_press(key, position);
                }
            }
            PointerEvent::Released { position } => {
                let was_dragging = self.is_dragging();
                outcome.merge = self.merge_release();
                if outcome.merge.is_none() {
                    outcome.reorder = self.drag_release(position);
                }
                if was_dragging {
                    self.interaction.hovered = self.hover_at(position, now);
                    self.interaction.pressed = None;
                    outcome.needs_redraw = true;
                    outcome.flying_home = self.drag.returning;
                    outcome.magnified = self.magnify_lags();
                    return outcome;
                }
                let hit = self.hit_test(position);
                if std::mem::take(&mut self.interaction.sliver_pressed) && self.on_sliver(position) {
                    outcome.action = WidgetAction::RunQuickAction(QuickAction::ShowDesktop);
                }
                // A click is a press and a release landing on the same element.
                if let Some(path) = hit.filter(|path| previous.pressed == Some(*path)) {
                    if let Some(widget) = self.widget_at(path) {
                        outcome.action = widget.on_click();
                        outcome.anchor = self.start_anchor(path);
                    }
                    if self.is_media_path(Some(path)) {
                        outcome.action = self.release_media_part(position).unwrap_or(WidgetAction::None);
                    }
                    outcome.window_click = self.window_hit(path).map(|hit| self.expand_hit(hit, position));
                }
                self.hold_magnify(false);
                self.interaction.hovered = self.hover_at(position, now);
                self.interaction.pressed = None;
            }
        }
        self.interaction.in_tray_grid = event_position.is_some_and(|position| self.over_tray_grid(position));
        // Only a docked bar draws the sliver's tones.
        self.interaction.sliver_hovered =
            !self.spec.is_islands() && event_position.is_some_and(|position| self.on_sliver(position));
        // A change the drag held lands once it is over; the media, tray and
        // indicators the pointer held land as it leaves them.
        let reflowed = self.follow_list_hold();
        let hovered_media = self.is_media_path(self.interaction.hovered);
        let media_hover = match event_position {
            Some(position) if hovered_media => self.hover_media_part(Some(position)),
            _ => self.hover_media_part(None),
        };
        outcome.flying_home = self.drag.returning && !was_returning;
        outcome.magnified = self.magnify_lags();
        outcome.needs_redraw = reflowed
            || media_hover
            || dragged
            || self.interaction.hovered != previous.hovered
            || self.interaction.pressed != previous.pressed
            || self.interaction.sliver_hovered != previous.sliver_hovered
            || (!self.spec.is_islands() && self.interaction.sliver_pressed != previous.sliver_pressed);
        outcome
    }

    /// Whether `path` names a window button.
    pub(super) fn is_window_path(&self, path: WidgetPath) -> bool {
        self.window_elements().any(|element| element.path == path)
    }

    /// The window button `path` names, unless it is a placeholder.
    pub(super) fn window_hit(&self, path: WidgetPath) -> Option<WindowButtonHit> {
        let item = path.item;
        (self.is_window_path(path) && !self.window_list.is_placeholder(item))
            .then(|| self.hit_of(item))
    }

    /// Whether `position` is on the Show desktop sliver of the last frame.
    fn on_sliver(&self, position: LogicalPoint) -> bool {
        self.layout
            .show_desktop
            .is_some_and(|sliver| sliver.contains(position))
    }

    /// The element whose hit area holds `position`, as the last frame
    /// drew it.
    pub(super) fn hit_test(&self, position: LogicalPoint) -> Option<WidgetPath> {
        self.hit_in(self.shown(), position)
    }
}
