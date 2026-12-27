//! The settings window's small setters and reads: its style, size, whether it
//! is in front, how Hexway animates, whether a shortcut is being recorded, the
//! caret and the focus it shows, and the regions its page lays out in.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::geometry::Regions;
use super::target::Target;
use super::{Page, SettingsView};
use crate::config::BarStyle;
use crate::render::{LogicalRect, LogicalSize, MotionScale};

impl SettingsView {
    pub fn set_style(&mut self, style: BarStyle) -> bool {
        std::mem::replace(&mut self.style, style) != style
    }

    pub fn set_size(&mut self, size: LogicalSize) {
        self.size = size;
        self.modules_resized();
    }

    /// Whether the window is in front and whether it is maximized; returns
    /// whether that changed what it draws.
    pub fn set_window_state(&mut self, active: bool, maximized: bool) -> bool {
        let changed = self.active != active || self.maximized != maximized;
        if !active {
            self.modules_deactivated();
        }
        self.active = active;
        self.maximized = maximized;
        changed
    }

    /// How Hexway animates, the caret's blink, and Windows' double-click
    /// time.
    pub fn set_motion(&mut self, scale: MotionScale, caret_blink: Option<Duration>, double_click: Duration) {
        self.motion_scale = scale;
        self.caret_blink = caret_blink;
        self.text_pointer.set_double_click(double_click);
        self.modules_set_double_click(double_click);
    }

    /// Whether a shortcut is being recorded.
    pub fn capturing(&self) -> bool {
        self.capture.is_some()
    }

    /// The caret of the field being typed in, in window DIPs.
    pub fn caret(&self) -> Option<LogicalRect> {
        self.caret.as_ref().map(|shown| shown.caret)
    }

    /// Whether `target` draws as holding the keyboard focus.
    pub(in crate::ui) fn shows_focus(&self, target: Target) -> bool {
        self.focus_visible && self.focus == Some(target)
    }

    pub(super) fn regions(&self) -> Regions {
        match self.page {
            Page::Record => Regions::record(self.size),
            Page::ColourHistory => Regions::history(self.size),
            Page::Converter => Regions::converter(self.size),
            Page::ModulesHistory => Regions::modules_history(self.size),
            Page::Update => self.update_regions(),
            _ => Regions::of(self.size),
        }
    }
}
