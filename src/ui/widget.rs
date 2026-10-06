//! The widget contract every bar element implements: report a desired size, draw
//! within the bounds the layout assigns (rendering the interaction state the bar
//! owns), and report what a click on it should do.

// -- Crate Imports --
use crate::config::{BarForm, BarStyle, LookPreset};
use crate::render::theme::Palette;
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
/// it after the widget borrow ends, hence `Clone`, not `Copy`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WidgetAction {
    None,
    /// Launch a configured application by target string. The hub produces this
    /// from the configured launcher entries; the bar never does.
    LaunchApplication { target: String },
    /// Run one of the built-in quick actions. Carried as a small `Copy` enum
    /// rather than a target string: these are compiled behaviours, not
    /// config-driven launches.
    RunQuickAction(QuickAction),
    /// Open the command hub. The bar's Start button reports this instead of
    /// launching directly: the launchers live inside the hub.
    OpenCommandHub,
}

// ################
// # Quick action #
// ################

/// A built-in action the hub can run, distinct from launching a configured
/// application. `Copy`: unlike a launch target it carries no owned string, so it
/// rides through the action pipeline by value. `app` maps each to the matching
/// `platform` call (or, for Settings and the config file, to a launch target,
/// and for the look actions, to a change saved in `settings.ini`); `platform`
/// never learns the words "quick action".
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuickAction {
    /// Lock the workstation (the Win+L action).
    Lock,
    /// Open the Windows Settings app.
    OpenSettings,
    /// Open Hexway's own configuration file.
    OpenHexwayConfig,
    /// Make a preset the look.
    ApplyPreset(LookPreset),
    /// Switch every bar to a form.
    SetBarForm(BarForm),
    /// Switch every bar to a style.
    SetBarStyle(BarStyle),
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
    /// reflecting `state` (whether the pointer hovers or presses this widget),
    /// in the colours of `palette`.
    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        bounds: LogicalRect,
        state: WidgetState,
        palette: &Palette,
    ) -> Result<(), RenderError>;

    /// What a completed click on this widget should do. Non-interactive widgets
    /// inherit the default and report nothing.
    fn on_click(&self) -> WidgetAction {
        WidgetAction::None
    }
}
