//! The status panels: what the status window shows, opened from a bar's
//! status element and held with the focus. The calendar is the clock's,
//! quick settings the status cluster's, the media panel the media controls',
//! the hidden icons' face the tray chevron's, the History panel the History
//! element's; every panel shares the popup family's chrome and its flush
//! seam.

// Submodules.
mod calendar;
mod chrome;
#[cfg(test)]
mod chrome_tests;
mod connection_view;
#[cfg(test)]
mod glass_tests;
mod history_panel;
mod media_panel;
mod panel;
mod panel_glass;
mod panel_input;
mod quick_settings;
mod shell_shown;
mod status_view;
mod tray_face;

pub use calendar::{
    AgendaFeed, AgendaFile, AgendaFileState, CalendarFeed, CalendarNow, CalendarPanel, WorldClockLine,
    event_title,
};
pub use history_panel::{
    DetailInk, DetailMark, HistoryFeed, HistoryPanel, HistoryRow, RowAct, RowAction, RowDetail, RowThumb, Well,
};
pub(in crate::ui) use history_panel::{
    RowBoxes, RowLook, draw_badge, draw_history_row, draw_length, glyph_finish, middle_trimmed,
};
pub use media_panel::MediaPanel;
pub use panel::StatusPanel;
pub use panel_input::{MediaPanelCommand, PanelAction, PanelKey, PanelOutcome, PanelPointer, WindowsPage};
pub use quick_settings::QuickSettingsPanel;
pub use tray_face::TrayPanel;
pub use chrome::{PANEL_MARGIN, PanelFrame};
pub use connection_view::{
    BatteryShown, LinkShown, NetworkShown, PowerModeShown, PowerShown, RadioName, RadioShown, RadioStateShown,
    RadioStrip,
};
pub use shell_shown::{
    AttentionShown, InUseShown, IndicatorKind, IndicatorsShown, LanguageShown, QuietShown,
};
pub use status_view::{
    MediaFeed, MediaShown, MixerFeed, MixerLine, OutputKind, Playback, QuickSettingsFeed, TimelineAnchor,
    Transport, VolumeShown,
};
pub(in crate::ui) use calendar::{header_date as long_date, short_date, time_text, world_place};
