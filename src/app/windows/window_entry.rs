//! One tracked window as the model keeps it, and the window whose app the
//! facts worker must read.

// -- Crate Imports --
use super::calls::WindowCalls;
use crate::platform::{ForeignWindow, ProcessFacts, WindowIdentity, WindowReading};

// #########
// # Entry #
// #########

/// One tracked window.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct WindowEntry {
    pub(in crate::app) reading: WindowReading,
    /// Bumped each time a handle is seen as a new window.
    pub(in crate::app) generation: u32,
    /// The order windows were first seen in.
    pub(in crate::app) serial: u64,
    pub(in crate::app) process: ProcessFacts,
    /// What app the window belongs to, once the facts worker answers.
    pub(in crate::app) identity: Option<WindowIdentity>,
    pub(in crate::app) attention: bool,
    /// Its app's progress error or pause not yet seen, and its breaths.
    pub(in crate::app) calls: WindowCalls,
    /// When it last came forward, on the model's own clock; zero for never.
    pub(in crate::app) last_active: u64,
    /// New and briefly waiting for its app, so its button appears once, in its group.
    pub(in crate::app) held: bool,
    /// Its app asked the taskbar to leave it off.
    pub(in crate::app) asked_off: bool,
    /// Moves with each redraw, so its own icon is read again under a new key; wraps.
    pub(in crate::app) icon_revision: u32,
}

impl WindowEntry {
    pub(in crate::app) fn window(&self) -> ForeignWindow {
        self.reading.window
    }

    pub(in crate::app) fn bits(&self) -> isize {
        self.reading.window.bits()
    }

    /// Listed on this desktop: not cloaked, and not asked off the taskbar.
    pub(in crate::app) fn is_listed(&self) -> bool {
        !self.reading.cloaked && !self.asked_off
    }
}

/// A window whose app the facts worker must read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct FactsWanted {
    pub(in crate::app) window: ForeignWindow,
    pub(in crate::app) generation: u32,
    pub(in crate::app) class_name: String,
}
