//! The panel the status window shows: the calendar, quick settings, the
//! media panel, the hidden icons' face, the History panel or the clipboard
//! history, one at a time.
//! Each answers the same calls, so the window places, sizes, feeds input to
//! and draws whichever it holds the same way.

// -- Crate Imports --
use super::calendar::CalendarPanel;
use super::chrome::PanelFrame;
use super::history_panel::HistoryPanel;
use super::media_panel::MediaPanel;
use super::panel_input::{PanelKey, PanelOutcome, PanelPointer};
use super::quick_settings::QuickSettingsPanel;
use super::tray_face::TrayPanel;
use crate::render::theme::Palette;
use crate::render::{LayerPainter, LogicalSize, TextStyle};
use crate::ui::hexboard::BoardPanel;

/// The panel the status window holds.
pub enum StatusPanel {
    Calendar(Box<CalendarPanel>),
    QuickSettings(Box<QuickSettingsPanel>),
    Media(MediaPanel),
    /// The tray's hidden icons.
    Tray(Box<TrayPanel>),
    /// The latest entries of the modules' history.
    History(Box<HistoryPanel>),
    /// The clipboard history, opened from Start.
    Hexboard(Box<BoardPanel>),
}

impl StatusPanel {
    pub fn on_pointer(&mut self, event: PanelPointer) -> PanelOutcome {
        match self {
            StatusPanel::Calendar(panel) => panel.on_pointer(event),
            StatusPanel::QuickSettings(panel) => panel.on_pointer(event),
            StatusPanel::Media(panel) => panel.on_pointer(event),
            StatusPanel::Tray(panel) => panel.on_pointer(event),
            StatusPanel::History(panel) => panel.on_pointer(event),
            StatusPanel::Hexboard(panel) => panel.on_pointer(event),
        }
    }

    pub fn on_key(&mut self, key: PanelKey) -> PanelOutcome {
        match self {
            StatusPanel::Calendar(panel) => panel.on_key(key),
            StatusPanel::QuickSettings(panel) => panel.on_key(key),
            StatusPanel::Media(panel) => panel.on_key(key),
            StatusPanel::Tray(panel) => panel.on_key(key),
            StatusPanel::History(panel) => panel.on_key(key),
            // Its keys come whole, letters among them: `on_board_key`.
            StatusPanel::Hexboard(_) => PanelOutcome::redraw(false),
        }
    }

    pub fn frame(&self) -> PanelFrame {
        match self {
            StatusPanel::Calendar(panel) => panel.frame(),
            StatusPanel::QuickSettings(panel) => panel.frame(),
            StatusPanel::Media(panel) => panel.frame(),
            StatusPanel::Tray(panel) => panel.frame(),
            StatusPanel::History(panel) => panel.frame(),
            StatusPanel::Hexboard(panel) => panel.frame(),
        }
    }

    pub fn set_frame(&mut self, frame: PanelFrame) {
        match self {
            StatusPanel::Calendar(panel) => panel.set_frame(frame),
            StatusPanel::QuickSettings(panel) => panel.set_frame(frame),
            StatusPanel::Media(panel) => panel.set_frame(frame),
            StatusPanel::Tray(panel) => panel.set_frame(frame),
            StatusPanel::History(panel) => panel.set_frame(frame),
            StatusPanel::Hexboard(panel) => panel.set_frame(frame),
        }
    }

    /// Whether its outline is one glass can be cut to.
    pub fn takes_glass(&self) -> bool {
        match self {
            StatusPanel::Calendar(panel) => panel.takes_glass(),
            StatusPanel::QuickSettings(panel) => panel.takes_glass(),
            StatusPanel::Media(panel) => panel.takes_glass(),
            StatusPanel::Tray(panel) => panel.takes_glass(),
            StatusPanel::History(panel) => panel.takes_glass(),
            StatusPanel::Hexboard(panel) => panel.takes_glass(),
        }
    }

    /// Fit a panel no taller than `most`.
    pub fn fit_height(&mut self, most: f32) {
        match self {
            StatusPanel::Calendar(panel) => panel.fit_height(most),
            StatusPanel::QuickSettings(panel) => panel.fit_height(most),
            StatusPanel::Media(panel) => panel.fit_height(most),
            StatusPanel::Tray(panel) => panel.fit_height(most),
            StatusPanel::History(panel) => panel.fit_height(most),
            StatusPanel::Hexboard(panel) => panel.fit_height(most),
        }
    }

    /// Measure the words that size their own boxes.
    pub fn fit_text(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        match self {
            StatusPanel::Calendar(panel) => panel.fit_text(measure),
            StatusPanel::QuickSettings(panel) => panel.fit_text(measure),
            StatusPanel::Media(panel) => panel.fit_text(measure),
            StatusPanel::Tray(panel) => panel.fit_text(measure),
            StatusPanel::History(panel) => panel.fit_text(measure),
            StatusPanel::Hexboard(panel) => panel.fit_text(measure),
        }
    }

    /// The window's size.
    pub fn size(&self) -> LogicalSize {
        match self {
            StatusPanel::Calendar(panel) => panel.size(),
            StatusPanel::QuickSettings(panel) => panel.size(),
            StatusPanel::Media(panel) => panel.size(),
            StatusPanel::Tray(panel) => panel.size(),
            StatusPanel::History(panel) => panel.size(),
            StatusPanel::Hexboard(panel) => panel.size(),
        }
    }

    /// The painter for a frame in `palette`.
    pub fn painter<'a>(&'a self, palette: &'a Palette) -> Box<dyn LayerPainter + 'a> {
        match self {
            StatusPanel::Calendar(panel) => Box::new(panel.painter(palette)),
            StatusPanel::QuickSettings(panel) => Box::new(panel.painter(palette)),
            StatusPanel::Media(panel) => Box::new(panel.painter(palette)),
            StatusPanel::Tray(panel) => Box::new(panel.painter(palette)),
            StatusPanel::History(panel) => Box::new(panel.painter(palette)),
            StatusPanel::Hexboard(panel) => Box::new(panel.painter(palette)),
        }
    }
}
