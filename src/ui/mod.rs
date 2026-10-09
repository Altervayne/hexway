//! The user interface: the widgets, the bar that lays them out and draws them,
//! the glyphs, the shared controls, and Start. Stays windows-rs-free: drawing
//! goes through the safe `render::RenderContext`.

// Submodules.
mod bar;
mod controls;
mod glyphs;
mod popups;
mod run_chip;
mod start;
mod widget;
mod widgets;

// Re-exported UI API consumed by `app`. The application builds each bar from
// its resolved spec and Start from the settings, translates platform
// key/pointer events into their ui-level input types, and draws both.
pub use bar::{
    Bar, BarPainter, BarSpec, HiveFace, HiveSegment, PointerEvent, StartAnchor, WindowButtonHit,
    WindowChild, WindowListView, WindowSlot, band_thickness, hive_monograms,
};
pub use popups::{
    CardLayout, FlyoutChoice, FlyoutKey, FlyoutKind, FlyoutOutcome, FlyoutPointer, FlyoutRow,
    MenuAction, OutlinePainter, WindowFlyout,
};
pub use run_chip::{
    RoutineProgress, RunChip, RunChipAction, RunChipMode, RunChipView, StationState,
};
pub use start::{
    AppList, IconOf, IconRequest, LIFT_MARGIN, Landing, Rendition, START_SIZE, Start, StartAction,
    StartActionEntry, StartApp, StartButton, StartContent, StartKey, StartKeyEvent, StartModifiers,
    StartOutcome, StartPainter, StartPlacement, StartPointerEvent, StartRun, StartSeam,
    StartWindow, TileStatus, draw_start_shadow, page_icon_requests,
};
pub use start::{
    AskAnswer, AskLine, BandItem, CommandContent, CommandKind, PictureFit, RunAsk, StartCommand,
};
pub use widget::{QuickAction, WidgetAction};
pub use widgets::ClockReading;

// ##############
// # Line guard #
// ##############

#[cfg(test)]
mod tests {
    // Each file holds one concern of the interface; the cap counts the lines
    // above a file's test module, for every `.rs` file under this directory.
    const MAXIMUM_CODE_LINES_PER_FILE: usize = 300;

    #[test]
    fn every_ui_file_stays_within_the_line_cap() {
        crate::line_cap::assert_code_lines_within("src/ui", MAXIMUM_CODE_LINES_PER_FILE);
    }
}
