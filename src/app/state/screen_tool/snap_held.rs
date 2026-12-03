//! What the pre-record bar says about a held area, worked out from the
//! frozen screens: its size as it would be recorded, in real pixels, and its
//! note: too small to record (Record is off), an app inside it that hides
//! its window from recordings, or scaled down to fit the encoder. A held
//! still's area has its size alone: it is cut as it stands.

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use super::snap_cut::hidden_app;
use crate::screen_tools::{HARDWARE_LIMIT, HeldNote, SnapKind, VirtualPoint, held_note, recorded_area};
use crate::ui::copy::{RECORD_HIDDEN_APP, RECORD_SCALED_DOWN, RECORD_TOO_SMALL};

/// The pre-record bar's facts about the held area, worded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct HeldWords {
    pub(super) size: (u32, u32),
    pub(super) note: Option<String>,
    pub(super) record_off: bool,
}

impl AppState {
    /// What the pre-record bar says about the held area; none while no area
    /// is held.
    pub(super) fn held_words(&self) -> Option<HeldWords> {
        let session = self.screen_tool.session.as_ref()?;
        let ActiveTool::Snap(tool) = &session.tool else {
            return None;
        };
        let area = tool.held_area()?;
        if tool.kind() != SnapKind::Video {
            let size = ((area.right - area.left).max(0) as u32, (area.bottom - area.top).max(0) as u32);
            return Some(HeldWords { size, note: None, record_off: false });
        }
        let middle = VirtualPoint { x: (area.left + area.right) / 2, y: (area.top + area.bottom) / 2 };
        let frame = session.frames.frame_holding(middle)?;
        let screen = frame.bounds();
        let noted = held_note(area, screen, HARDWARE_LIMIT);
        let catalog = self.catalog();
        let hidden = hidden_app(&session.windows, area).map(|app| catalog.fill(RECORD_HIDDEN_APP, [&app]));
        let note = match noted {
            Some(HeldNote::TooSmall) => Some(catalog.text(RECORD_TOO_SMALL).to_owned()),
            _ if hidden.is_some() => hidden,
            Some(HeldNote::ScaledDown) => Some(catalog.text(RECORD_SCALED_DOWN).to_owned()),
            None => None,
        };
        let size = recorded_area(area, screen).map_or_else(
            || ((area.right - area.left).max(0) as u32, (area.bottom - area.top).max(0) as u32),
            |recorded| (recorded.width, recorded.height),
        );
        Some(HeldWords { size, note, record_off: noted == Some(HeldNote::TooSmall) })
    }
}
