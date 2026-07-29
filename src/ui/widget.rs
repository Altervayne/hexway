//! The widget contract every bar element implements: report a desired size, draw
//! within the bounds the layout assigns (rendering the interaction state the bar
//! owns), and report what a click on it should do.

// -- Crate Imports --
use crate::render::{Error as RenderError, LogicalRect, LogicalSize, MeasureContext, RenderContext};

// ################
// # Widget state #
// ################

/// The transient interaction state the bar hands a widget at draw time. The bar
/// owns hover/press; a widget only renders what it is told, staying a pure
/// `&self` drawer with no interior mutability.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WidgetState {
    pub hovered: bool,
    pub pressed: bool,
}

// #################
// # Widget action #
// #################

/// What a completed click on a widget asks the application to do. The widget only
/// describes the intent; `app` performs it and `platform` holds the actual call,
/// so `ui` stays side-effect-free. The launch target is an owned `String`: it
/// comes from the user's config, not a compile-time literal, and `app` consumes
/// it after the widget borrow ends — hence not `Copy`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WidgetAction {
    None,
    LaunchApplication { target: String },
}

// ##########
// # Widget #
// ##########

pub trait Widget {
    /// The widget's desired size in DIPs. `available_thickness` is the bar's
    /// cross-axis extent, so a widget can fill or adapt to it; `context` offers
    /// text measurement for content-sized widgets.
    fn measure(&self, context: &MeasureContext<'_>, available_thickness: f32) -> LogicalSize;

    /// Draw within `bounds` (bar-local DIPs), assigned by the zone layout,
    /// reflecting `state` (whether the pointer hovers or presses this widget).
    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        bounds: LogicalRect,
        state: WidgetState,
    ) -> Result<(), RenderError>;

    /// What a completed click on this widget should do. Non-interactive widgets
    /// inherit the default and report nothing.
    fn on_click(&self) -> WidgetAction {
        WidgetAction::None
    }
}
