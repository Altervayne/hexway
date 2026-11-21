//! Where the editor's parts sit in a client of a given size: the title bar
//! with the three caption buttons at its right end, the property strip, the
//! tool rail, the status bar and the canvas between them. A bottom dock, kept
//! at 0 for a still, takes room above the status bar for a timeline; the
//! band asking before a close lies over the canvas's top. A part's
//! rule takes the DIP after it; a window opens at its still's size at 100
//! percent with the chrome round it, or as large as its screen allows.

// -- Crate Imports --
use super::close_band::BAND_HEIGHT;
use crate::render::{DpiScale, LogicalRect, LogicalSize};

/// The title bar along the top, which drags the window.
pub const EDITOR_CAPTION_HEIGHT: f32 = 40.0;
/// The property strip under it, the tool rail's width and the status bar's
/// height.
pub const STRIP_HEIGHT: f32 = 44.0;
pub const RAIL_WIDTH: f32 = 52.0;
pub const STATUS_HEIGHT: f32 = 32.0;
/// A caption button's width, every caption button's.
const CAPTION_CELL: f32 = 46.0;
/// The hairline after the strip and the rail: one DIP is reserved for it.
const RULE: f32 = 1.0;
/// The room round a still at 100 percent when its window opens: across the
/// rail's column and its edge, and down the chrome.
const ROUND: f32 = 48.0;
/// How far a window keeps from the work area's edges.
const SCREEN_MARGIN: f32 = 16.0;

/// The smallest a window can be made: the rail needs 412 of height and the
/// strip 610 of width.
pub const EDITOR_MINIMUM: LogicalSize = LogicalSize { width: 720.0, height: 560.0 };

/// The parts of a window `size` DIPs across.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EditorFrame {
    pub title: LogicalRect,
    pub strip: LogicalRect,
    /// The DIP under the strip, where its hairline draws.
    pub strip_rule: LogicalRect,
    pub rail: LogicalRect,
    /// The DIP at the rail's right, where its hairline draws.
    pub rail_rule: LogicalRect,
    pub canvas: LogicalRect,
    /// The room of a timeline above the status bar, when there is one.
    pub dock: Option<LogicalRect>,
    pub status: LogicalRect,
    /// The band asking before the window closes, under the strip's rule,
    /// while it shows.
    pub band: Option<LogicalRect>,
}

impl EditorFrame {
    /// The frame of a window `size` across with a title bar `title` tall and
    /// a bottom dock `bottom_dock` tall.
    pub fn of(size: LogicalSize, title: f32, bottom_dock: f32) -> EditorFrame {
        let rect = |left: f32, top: f32, right: f32, bottom: f32| LogicalRect { left, top, right, bottom };
        let strip_bottom = title + STRIP_HEIGHT;
        let canvas_top = strip_bottom + RULE;
        let status_top = size.height - STATUS_HEIGHT;
        let dock_top = status_top - bottom_dock;
        let canvas_left = RAIL_WIDTH + RULE;
        EditorFrame {
            title: rect(0.0, 0.0, size.width, title),
            strip: rect(0.0, title, size.width, strip_bottom),
            strip_rule: rect(0.0, strip_bottom, size.width, canvas_top),
            rail: rect(0.0, canvas_top, RAIL_WIDTH, status_top),
            rail_rule: rect(RAIL_WIDTH, canvas_top, canvas_left, status_top),
            canvas: rect(canvas_left, canvas_top, size.width, dock_top),
            dock: (bottom_dock > 0.0).then(|| rect(canvas_left, dock_top, size.width, status_top)),
            status: rect(0.0, status_top, size.width, size.height),
            band: None,
        }
    }

    /// The frame with the standard title bar and no dock.
    pub fn standard(size: LogicalSize) -> EditorFrame {
        EditorFrame::of(size, EDITOR_CAPTION_HEIGHT, 0.0)
    }

    /// This frame with the close band over the top of the canvas, under the
    /// strip's rule: the rail and the canvas keep their room, so the still
    /// keeps its scale and the rail fits as it did.
    pub fn asking(self) -> EditorFrame {
        let top = self.canvas.top;
        let band = LogicalRect { top, bottom: (top + BAND_HEIGHT).min(self.canvas.bottom), ..self.canvas };
        EditorFrame { band: Some(band), ..self }
    }
}

/// The minimize, maximize and close cells of a window `width` across, in
/// that order.
pub fn caption_cells(width: f32) -> [LogicalRect; 3] {
    let cell = |from_right: f32| LogicalRect {
        left: width - CAPTION_CELL * from_right,
        top: 0.0,
        right: width - CAPTION_CELL * (from_right - 1.0),
        bottom: EDITOR_CAPTION_HEIGHT,
    };
    [cell(3.0), cell(2.0), cell(1.0)]
}

/// The client size a window opens at for a still of `still` pixels taken on a
/// screen of `dpi`, on a work area `work` DIPs across: the still at 100
/// percent with the chrome round it, at least the minimum and at most what
/// the work area leaves after its margins. A larger still opens at Fit.
pub fn open_size(still: (u32, u32), dpi: u32, work: LogicalSize) -> LogicalSize {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let chrome = EDITOR_CAPTION_HEIGHT + STRIP_HEIGHT + RULE + STATUS_HEIGHT;
    let wanted_width = scale.physical_to_logical(still.0 as i32).ceil() + RAIL_WIDTH + RULE + ROUND;
    let wanted_height = scale.physical_to_logical(still.1 as i32).ceil() + chrome + ROUND;
    let minimum = minimum_size(work);
    let held = |wanted: f32, room: f32, minimum: f32| wanted.min((room - SCREEN_MARGIN * 2.0).floor()).max(minimum);
    LogicalSize {
        width: held(wanted_width, work.width, minimum.width),
        height: held(wanted_height, work.height, minimum.height),
    }
}

/// The smallest the window can be made on a work area `work` DIPs across: the
/// minimum, or what the work area leaves after its margins when that is less,
/// so placement and the minimum never disagree. The rail clips below 560 high.
pub fn minimum_size(work: LogicalSize) -> LogicalSize {
    let room = |area: f32, minimum: f32| minimum.min((area - SCREEN_MARGIN * 2.0).floor());
    LogicalSize { width: room(work.width, EDITOR_MINIMUM.width), height: room(work.height, EDITOR_MINIMUM.height) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EDITOR_MINIMUM, EditorFrame, caption_cells, minimum_size, open_size};
    use crate::render::{LogicalRect, LogicalSize};

    const WORK: LogicalSize = LogicalSize { width: 1920.0, height: 1040.0 };

    #[test]
    fn the_parts_stack_title_strip_canvas_status_with_a_rule_after_the_strip_and_the_rail() {
        let frame = EditorFrame::standard(LogicalSize { width: 1000.0, height: 640.0 });
        assert_eq!(frame.title.bottom, 40.0);
        assert_eq!((frame.strip.top, frame.strip.bottom), (40.0, 84.0));
        assert_eq!((frame.strip_rule.top, frame.strip_rule.bottom), (84.0, 85.0));
        assert_eq!(frame.rail, LogicalRect { left: 0.0, top: 85.0, right: 52.0, bottom: 608.0 });
        assert_eq!(frame.rail_rule.left, 52.0);
        assert_eq!(frame.canvas, LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 608.0 });
        assert_eq!(frame.status, LogicalRect { left: 0.0, top: 608.0, right: 1000.0, bottom: 640.0 });
        assert_eq!(frame.dock, None);
        assert_eq!(frame.band, None);
    }

    #[test]
    fn the_close_band_lies_48_tall_over_the_canvas_top_and_moves_nothing() {
        let standard = EditorFrame::standard(LogicalSize { width: 1000.0, height: 640.0 });
        let frame = standard.asking();
        assert_eq!(frame.band, Some(LogicalRect { left: 53.0, top: 85.0, right: 1000.0, bottom: 133.0 }));
        assert_eq!(EditorFrame { band: None, ..frame }, standard, "the canvas keeps its room, so a fit keeps its scale");
        let least = EditorFrame::standard(EDITOR_MINIMUM);
        assert_eq!(least.asking().rail, least.rail, "at the minimum size the rail fits as it did");
        assert!(least.rail.height() >= 412.0, "its cells fit: {}", least.rail.height());
    }

    #[test]
    fn a_bottom_dock_takes_its_room_from_the_canvas_above_the_status_bar() {
        let frame = EditorFrame::of(LogicalSize { width: 1000.0, height: 640.0 }, 40.0, 120.0);
        assert_eq!(frame.dock, Some(LogicalRect { left: 53.0, top: 488.0, right: 1000.0, bottom: 608.0 }));
        assert_eq!(frame.canvas.bottom, 488.0);
    }

    #[test]
    fn the_caption_buttons_fill_the_title_bar_s_right_end_in_cells_of_46() {
        let [minimize, maximize, close] = caption_cells(720.0);
        assert_eq!(close, LogicalRect { left: 674.0, top: 0.0, right: 720.0, bottom: 40.0 });
        assert_eq!((maximize.left, maximize.right), (628.0, 674.0));
        assert_eq!((minimize.left, minimize.right), (582.0, 628.0));
    }

    #[test]
    fn a_small_still_opens_at_its_size_plus_the_chrome_and_never_below_the_minimum() {
        // 800 x 450 at 100 percent: 800 + 53 + 48 wide, 450 + 117 + 48 tall.
        assert_eq!(open_size((800, 450), 96, WORK), LogicalSize { width: 901.0, height: 615.0 });
        assert_eq!(open_size((200, 100), 96, WORK), EDITOR_MINIMUM, "the minimum holds");
        // A 150 percent screen: the still's 1200 x 675 pixels are 800 x 450 DIPs.
        assert_eq!(open_size((1200, 675), 144, WORK), open_size((800, 450), 96, WORK));
    }

    #[test]
    fn on_a_small_work_area_the_minimum_yields_to_it_and_open_size_never_falls_below_it() {
        // 1080p at 175 percent: 1097 x 577 DIPs.
        let work = LogicalSize { width: 1097.0, height: 577.0 };
        assert_eq!(minimum_size(work), LogicalSize { width: 720.0, height: 545.0 });
        let size = open_size((200, 100), 96, work);
        assert_eq!(size, minimum_size(work));
        assert_eq!(open_size((3840, 2160), 168, work), LogicalSize { width: 1065.0, height: 545.0 });
        assert_eq!(minimum_size(WORK), EDITOR_MINIMUM, "a roomy screen keeps the full minimum");
    }

    #[test]
    fn a_large_still_opens_as_large_as_the_work_area_leaves_after_its_margins() {
        let size = open_size((1920, 1080), 96, WORK);
        assert_eq!(size, LogicalSize { width: 1888.0, height: 1008.0 });
        let tall = open_size((3840, 2160), 96, LogicalSize { width: 1280.0, height: 720.0 });
        assert_eq!(tall, LogicalSize { width: 1248.0, height: 688.0 });
    }
}
