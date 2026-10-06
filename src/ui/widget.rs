//! The widget contract every bar element implements: draw its content within
//! the frame the layout assigns (the bar draws plates; a widget draws content
//! only), say whether it answers the pointer, and report what a click on it
//! should do. Footprints live in the bar's metrics table, not on the widget.

// -- Crate Imports --
use crate::config::{BarForm, BarStyle, LookPreset};
use crate::render::{Error as RenderError, RenderContext};
use crate::ui::bar::WidgetFrame;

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
    /// The hub this widget opened is on screen.
    pub open: bool,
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
    LaunchApplication {
        target: String,
    },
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
    /// Whether the widget answers the pointer. Only one that does gets a hit
    /// area and a hover plate.
    fn is_interactive(&self) -> bool {
        false
    }

    /// Draw the widget's content within `frame.bounds` (bar-local DIPs), in
    /// the frame's look and state. The bar clips it to those bounds.
    fn draw(
        &self,
        context: &mut RenderContext<'_>,
        frame: &WidgetFrame<'_>,
    ) -> Result<(), RenderError>;

    /// What a completed click on this widget should do. Non-interactive widgets
    /// inherit the default and report nothing.
    fn on_click(&self) -> WidgetAction {
        WidgetAction::None
    }
}
