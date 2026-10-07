//! The bar's pointer handling: events in bar-local DIPs folded into hover and
//! press, a click as a press and release on the same element, and Start
//! anchor a Start click hands up. Hit-testing reads the last frame's layout,
//! so it always matches what is on screen.

// -- Crate Imports --
use super::Bar;
use super::layout::{ContainerKind, WidgetPath};
use super::spec::Orientation;
use crate::config::DockEdge;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::widget::WidgetAction;
use crate::ui::widgets::mark_center;

/// How far Start stands off an island it opens from.
const START_ISLAND_GAP: f32 = 8.0;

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
/// on a docked bar the mark's centre, which Start's seam lines up with.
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
}

/// The bar's transient pointer state: the element under the pointer, and the
/// one a left press went down on, held until its release.
#[derive(Clone, Copy, Default)]
pub(super) struct InteractionState {
    pub(super) hovered: Option<WidgetPath>,
    pub(super) pressed: Option<WidgetPath>,
}

impl Bar {
    /// Fold one pointer event into the interaction state. A repaint is asked
    /// for only when hover or press changed.
    pub fn on_mouse(&mut self, event: PointerEvent) -> InputOutcome {
        let previous = self.interaction;
        let mut outcome = InputOutcome {
            needs_redraw: false,
            action: WidgetAction::None,
            anchor: None,
            pressed: false,
            pressed_start_toggle: false,
        };
        match event {
            PointerEvent::Moved { position } => self.interaction.hovered = self.hit_test(position),
            // A capture-drag keeps delivering moves, so a leave means the
            // pointer truly left the bar; a press in flight is kept.
            PointerEvent::Exited => self.interaction.hovered = None,
            PointerEvent::Pressed { position } => {
                let hit = self.hit_test(position);
                self.interaction.hovered = hit;
                self.interaction.pressed = hit;
                outcome.pressed = true;
                outcome.pressed_start_toggle = hit
                    .and_then(|path| self.widget_at(path))
                    .is_some_and(|widget| widget.on_click() == WidgetAction::OpenStart);
            }
            PointerEvent::Released { position } => {
                let hit = self.hit_test(position);
                // A click is a press and a release landing on the same element.
                if let Some(path) = hit.filter(|path| previous.pressed == Some(*path)) {
                    if let Some(widget) = self.widget_at(path) {
                        outcome.action = widget.on_click();
                        outcome.anchor = self.start_anchor(path);
                    }
                }
                self.interaction.hovered = hit;
                self.interaction.pressed = None;
            }
        }
        outcome.needs_redraw = self.interaction.hovered != previous.hovered
            || self.interaction.pressed != previous.pressed;
        outcome
    }

    /// Where Start opens from this bar's Start button, from the last frame.
    pub fn start_button_anchor(&self) -> Option<StartAnchor> {
        let path = self
            .layout
            .elements
            .iter()
            .find(|element| element.kind == super::spec::ModuleKind::StartButton)?
            .path;
        self.start_anchor(path)
    }

    /// Where Start opens from the element at `path`: an island's own outline,
    /// standing off it toward the work area; on a docked bar the element's
    /// span across the whole band, so Start sits flush on the band's edge.
    fn start_anchor(&self, path: WidgetPath) -> Option<StartAnchor> {
        let element = self
            .layout
            .elements
            .iter()
            .find(|element| element.path == path)?;
        let container = self.layout.containers.get(element.container)?;
        if let ContainerKind::Island { .. } = container.kind {
            let mut rect = container.bounds;
            match self.spec.edge {
                DockEdge::Bottom => rect.top -= START_ISLAND_GAP,
                DockEdge::Top => rect.bottom += START_ISLAND_GAP,
                DockEdge::Left => rect.right += START_ISLAND_GAP,
                DockEdge::Right => rect.left -= START_ISLAND_GAP,
            }
            return Some(StartAnchor {
                rect,
                seam_center: None,
            });
        }
        let visual = element.visual;
        let rect = match self.spec.orientation() {
            Orientation::Horizontal => LogicalRect {
                top: 0.0,
                bottom: self.bar_size.height,
                ..visual
            },
            Orientation::Vertical => LogicalRect {
                left: 0.0,
                right: self.bar_size.width,
                ..visual
            },
        };
        Some(StartAnchor {
            rect,
            seam_center: Some(mark_center(visual, element.compact, false)),
        })
    }

    /// The element whose hit area holds `position`, from the last frame. The
    /// half-open `contains` keeps a shared boundary unambiguous.
    fn hit_test(&self, position: LogicalPoint) -> Option<WidgetPath> {
        self.layout
            .elements
            .iter()
            .find(|element| element.hit.is_some_and(|hit| hit.contains(position)))
            .map(|element| element.path)
    }
}
