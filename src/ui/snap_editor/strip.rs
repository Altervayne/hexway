//! The property strip's left side: what each tool shows, and where each part
//! sits. Pen, Arrow, Rectangle and Ellipse show the ink cells and the
//! thickness; the Highlighter its own five inks and wide bars; Text and Step
//! their size; Hide a Solid and Mosaic pair, and for Mosaic its block size and
//! a note that it is not a secure hide; Crop the size and Apply and Cancel.
//! Select with nothing selected shows the pen's, dimmed and out of reach.
//! Widths that follow a word are handed in, measured, so the layout is pure.

// -- Crate Imports --
use crate::config::EditorTool;
use crate::render::LogicalRect;

/// An ink cell's side, a thickness cell's size and a divider's room.
pub const INK_CELL: f32 = 28.0;
pub const THICKNESS_WIDTH: f32 = 32.0;
pub const THICKNESS_HEIGHT: f32 = 36.0;
pub const DIVIDER_WIDTH: f32 = 13.0;
/// The room the strip keeps at its left, and at its right.
pub const STRIP_INSET: f32 = 12.0;
/// The room round a toggle's words, and its glyph's side and the gap after it.
const TOGGLE_PADDING: f32 = 8.0;
pub const TOGGLE_GLYPH: f32 = 14.0;
const TOGGLE_GAP: f32 = 6.0;
/// A segment's padding either side of its word, the gap between segments and
/// the track's inset round them.
const SEGMENT_PADDING: f32 = 8.0;
const SEGMENT_GAP: f32 = 2.0;
const TRACK_INSET: f32 = 2.0;
/// The room before a note and between a button and the next, and a note's
/// glyph and the gap after it.
const NOTE_LEAD: f32 = 10.0;
const BUTTON_GAP: f32 = 8.0;
const READOUT_GAP: f32 = 12.0;
const BUTTON_PADDING: f32 = 12.0;
pub const NOTE_GLYPH: f32 = 12.0;
const NOTE_GAP: f32 = 4.0;
const CONTROL_HEIGHT: f32 = 28.0;

/// What the Hide tool covers with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HideStyle {
    Solid,
    Mosaic,
}

/// One part of the strip's left side.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StripPart {
    /// An ink cell by its place in the tool's row; the eighth of the fixed
    /// inks is the custom one.
    Ink(usize),
    Divider,
    /// A thickness, or size, cell of the tool's family.
    Thickness(usize),
    /// A Mosaic block size.
    Block(usize),
    /// The Arrow's Line toggle and the Text's Plate toggle.
    Line,
    Plate,
    /// One of the Solid and Mosaic pair.
    Style(HideStyle),
    /// The note under Mosaic.
    NotSecure,
    /// The crop's size.
    Readout,
    Apply,
    Cancel,
}

/// The words the strip measures: their widths in DIPs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StripWords {
    pub line: f32,
    pub plate: f32,
    pub solid: f32,
    pub mosaic: f32,
    pub not_secure: f32,
    pub readout: f32,
    pub apply: f32,
    pub cancel: f32,
}

/// The tool whose properties the strip shows: Select shows the pen's.
fn shown_tool(tool: EditorTool) -> EditorTool {
    if tool == EditorTool::Select { EditorTool::Pen } else { tool }
}

/// Whether the strip's parts are out of reach: Select has no mark to edit.
pub fn is_dimmed(tool: EditorTool) -> bool {
    tool == EditorTool::Select
}

/// The ink cells a tool offers: eight for the fixed inks with the custom
/// one, five for the highlighter, none for Hide and Crop.
pub fn ink_cells(tool: EditorTool) -> usize {
    match shown_tool(tool) {
        EditorTool::Highlighter => 5,
        EditorTool::Hide | EditorTool::Crop => 0,
        _ => 8,
    }
}

/// The parts of the left side for `tool`, `hide` being the Hide tool's
/// style: Mosaic alone adds its block sizes and its note.
pub fn strip_parts(tool: EditorTool, hide: HideStyle) -> Vec<StripPart> {
    let tool = shown_tool(tool);
    let sizes = || (0..3).map(StripPart::Thickness);
    let mut parts: Vec<StripPart> = (0..ink_cells(tool)).map(StripPart::Ink).collect();
    match tool {
        EditorTool::Hide => {
            parts = vec![StripPart::Style(HideStyle::Solid), StripPart::Style(HideStyle::Mosaic)];
            if hide == HideStyle::Mosaic {
                parts.push(StripPart::Divider);
                parts.extend((0..3).map(StripPart::Block));
                parts.push(StripPart::NotSecure);
            }
        }
        EditorTool::Crop => parts = vec![StripPart::Readout, StripPart::Apply, StripPart::Cancel],
        _ => {
            parts.push(StripPart::Divider);
            parts.extend(sizes());
            match tool {
                EditorTool::Arrow => parts.extend([StripPart::Divider, StripPart::Line]),
                EditorTool::Text => parts.extend([StripPart::Divider, StripPart::Plate]),
                _ => {}
            }
        }
    }
    parts
}

/// How wide `part` is.
fn part_width(part: StripPart, words: &StripWords) -> f32 {
    let toggle = |word: f32| TOGGLE_PADDING * 2.0 + TOGGLE_GLYPH + TOGGLE_GAP + word.ceil();
    match part {
        StripPart::Ink(_) => INK_CELL,
        StripPart::Divider => DIVIDER_WIDTH,
        StripPart::Thickness(_) | StripPart::Block(_) => THICKNESS_WIDTH,
        StripPart::Line => toggle(words.line),
        StripPart::Plate => toggle(words.plate),
        StripPart::Style(HideStyle::Solid) => SEGMENT_PADDING * 2.0 + words.solid.ceil(),
        StripPart::Style(HideStyle::Mosaic) => SEGMENT_PADDING * 2.0 + words.mosaic.ceil(),
        StripPart::NotSecure => NOTE_LEAD + NOTE_GLYPH + NOTE_GAP + words.not_secure.ceil(),
        StripPart::Readout => words.readout.ceil() + READOUT_GAP,
        StripPart::Apply => words.apply.ceil() + BUTTON_PADDING * 2.0,
        StripPart::Cancel => words.cancel.ceil() + BUTTON_PADDING * 2.0,
    }
}

/// The gap after `part` when `next` follows it.
fn gap_between(part: StripPart, next: Option<StripPart>) -> f32 {
    match (part, next) {
        (StripPart::Style(HideStyle::Solid), Some(StripPart::Style(_))) => SEGMENT_GAP,
        (StripPart::Apply, Some(StripPart::Cancel)) => BUTTON_GAP,
        _ => 0.0,
    }
}

/// Each part's box in `strip`, from its left inset, centred on its height.
pub fn place_strip(strip: LogicalRect, parts: &[StripPart], words: &StripWords) -> Vec<(LogicalRect, StripPart)> {
    let middle = (strip.top + strip.bottom) / 2.0;
    let mut left = strip.left + STRIP_INSET;
    let mut placed = Vec::with_capacity(parts.len());
    for (index, &part) in parts.iter().enumerate() {
        let next = parts.get(index + 1).copied();
        if part == StripPart::Style(HideStyle::Solid) {
            left += TRACK_INSET;
        }
        let width = part_width(part, words);
        let height = match part {
            StripPart::Thickness(_) | StripPart::Block(_) => THICKNESS_HEIGHT,
            StripPart::Divider => 20.0,
            StripPart::NotSecure | StripPart::Readout => 16.0,
            StripPart::Style(_) => CONTROL_HEIGHT - TRACK_INSET * 2.0,
            _ => CONTROL_HEIGHT,
        };
        let bounds = LogicalRect { left, top: middle - height / 2.0, right: left + width, bottom: middle + height / 2.0 };
        placed.push((bounds, part));
        left = bounds.right + gap_between(part, next);
        if part == StripPart::Style(HideStyle::Mosaic) {
            left += TRACK_INSET;
        }
    }
    placed
}

/// The track under the Solid and Mosaic pair: round both segments.
pub fn style_track(placed: &[(LogicalRect, StripPart)]) -> Option<LogicalRect> {
    let mut segments = placed.iter().filter(|(_, part)| matches!(part, StripPart::Style(_))).map(|(bounds, _)| *bounds);
    let first = segments.next()?;
    let last = segments.next_back().unwrap_or(first);
    Some(LogicalRect {
        left: first.left - TRACK_INSET,
        top: first.top - TRACK_INSET,
        right: last.right + TRACK_INSET,
        bottom: first.bottom + TRACK_INSET,
    })
}

/// How far the left side reaches from the strip's left edge.
#[cfg(test)]
pub(super) fn left_extent(tool: EditorTool, hide: HideStyle, words: &StripWords) -> f32 {
    let strip = LogicalRect { left: 0.0, top: 0.0, right: 0.0, bottom: 44.0 };
    let placed = place_strip(strip, &strip_parts(tool, hide), words);
    placed.last().map_or(STRIP_INSET, |(bounds, part)| {
        bounds.right + if matches!(part, StripPart::Style(HideStyle::Mosaic)) { TRACK_INSET } else { 0.0 }
    })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        HideStyle, StripPart, StripWords, ink_cells, is_dimmed, left_extent, place_strip, strip_parts, style_track,
    };
    use crate::config::EditorTool;
    use crate::render::LogicalRect;

    pub(super) const WORDS: StripWords = StripWords {
        line: 24.0,
        plate: 30.0,
        solid: 28.0,
        mosaic: 40.0,
        not_secure: 96.0,
        readout: 80.0,
        apply: 36.0,
        cancel: 40.0,
    };

    fn inks(parts: &[StripPart]) -> usize {
        parts.iter().filter(|part| matches!(part, StripPart::Ink(_))).count()
    }

    #[test]
    fn pen_arrow_rectangle_and_ellipse_show_eight_inks_and_three_thicknesses_and_the_arrow_adds_line() {
        let sizes = [StripPart::Thickness(0), StripPart::Thickness(1), StripPart::Thickness(2)];
        for tool in [EditorTool::Pen, EditorTool::Rectangle, EditorTool::Ellipse] {
            let parts = strip_parts(tool, HideStyle::Solid);
            assert_eq!(inks(&parts), 8, "{tool:?}: seven fixed inks and the custom one");
            assert_eq!(parts[8], StripPart::Divider);
            assert_eq!(parts[9..], sizes);
        }
        let arrow = strip_parts(EditorTool::Arrow, HideStyle::Solid);
        assert_eq!(arrow[arrow.len() - 2..], [StripPart::Divider, StripPart::Line]);
    }

    #[test]
    fn the_highlighter_has_five_inks_and_text_ends_with_the_plate_toggle_and_step_with_its_sizes() {
        let highlighter = strip_parts(EditorTool::Highlighter, HideStyle::Solid);
        assert_eq!((inks(&highlighter), ink_cells(EditorTool::Highlighter)), (5, 5));
        assert_eq!(highlighter.len(), 5 + 1 + 3);
        let text = strip_parts(EditorTool::Text, HideStyle::Solid);
        assert_eq!((inks(&text), text.last()), (8, Some(&StripPart::Plate)));
        let step = strip_parts(EditorTool::Step, HideStyle::Solid);
        assert_eq!((inks(&step), step.len()), (8, 8 + 1 + 3));
    }

    #[test]
    fn hide_has_no_ink_and_only_mosaic_adds_its_block_sizes_and_the_note() {
        let solid = strip_parts(EditorTool::Hide, HideStyle::Solid);
        assert_eq!(solid, [StripPart::Style(HideStyle::Solid), StripPart::Style(HideStyle::Mosaic)]);
        let mosaic = strip_parts(EditorTool::Hide, HideStyle::Mosaic);
        assert_eq!(inks(&mosaic), 0);
        assert_eq!(mosaic[2..], [
            StripPart::Divider,
            StripPart::Block(0),
            StripPart::Block(1),
            StripPart::Block(2),
            StripPart::NotSecure,
        ]);
    }

    #[test]
    fn crop_shows_its_size_with_apply_and_cancel_and_select_shows_the_pen_s_parts_out_of_reach() {
        assert_eq!(strip_parts(EditorTool::Crop, HideStyle::Solid), [StripPart::Readout, StripPart::Apply, StripPart::Cancel]);
        assert_eq!(strip_parts(EditorTool::Select, HideStyle::Solid), strip_parts(EditorTool::Pen, HideStyle::Solid));
        assert!(is_dimmed(EditorTool::Select) && !is_dimmed(EditorTool::Pen));
    }

    #[test]
    fn the_parts_sit_left_to_right_from_the_inset_centred_on_the_strip_and_never_overlap() {
        let strip = LogicalRect { left: 0.0, top: 40.0, right: 720.0, bottom: 84.0 };
        for tool in [EditorTool::Pen, EditorTool::Arrow, EditorTool::Text, EditorTool::Hide, EditorTool::Crop] {
            let placed = place_strip(strip, &strip_parts(tool, HideStyle::Mosaic), &WORDS);
            assert_eq!(placed[0].0.left, if tool == EditorTool::Hide { 14.0 } else { 12.0 }, "{tool:?}");
            for pair in placed.windows(2) {
                assert!(pair[0].0.right <= pair[1].0.left, "{tool:?}: {:?} then {:?}", pair[0].1, pair[1].1);
            }
            for (bounds, part) in &placed {
                assert_eq!((bounds.top + bounds.bottom) / 2.0, 62.0, "{part:?} centred on the strip");
            }
        }
        let ink = place_strip(strip, &[StripPart::Ink(0)], &WORDS)[0].0;
        assert_eq!((ink.width(), ink.height()), (28.0, 28.0));
        let size = place_strip(strip, &[StripPart::Thickness(1)], &WORDS)[0].0;
        assert_eq!((size.width(), size.height()), (32.0, 36.0));
    }

    #[test]
    fn the_solid_and_mosaic_pair_sits_in_one_track_inset_by_two() {
        let strip = LogicalRect { left: 0.0, top: 40.0, right: 720.0, bottom: 84.0 };
        let placed = place_strip(strip, &strip_parts(EditorTool::Hide, HideStyle::Solid), &WORDS);
        let track = style_track(&placed).expect("a track");
        assert_eq!(track, LogicalRect { left: 12.0, top: 48.0, right: 12.0 + 2.0 + 44.0 + 2.0 + 56.0 + 2.0, bottom: 76.0 });
        assert_eq!(style_track(&place_strip(strip, &strip_parts(EditorTool::Pen, HideStyle::Solid), &WORDS)), None);
    }

    #[test]
    fn every_tool_s_left_side_reaches_the_sum_of_its_parts() {
        let reach = |tool, hide| left_extent(tool, hide, &WORDS);
        for tool in [EditorTool::Select, EditorTool::Rectangle, EditorTool::Ellipse, EditorTool::Step] {
            assert_eq!(reach(tool, HideStyle::Solid), 345.0, "{tool:?}: the pen's");
        }
        assert_eq!(reach(EditorTool::Highlighter, HideStyle::Solid), 12.0 + 140.0 + 13.0 + 96.0);
        assert_eq!(reach(EditorTool::Arrow, HideStyle::Solid), 345.0 + 13.0 + 60.0, "plus a divider and Line");
        assert_eq!(reach(EditorTool::Text, HideStyle::Solid), 345.0 + 13.0 + 66.0, "plus a divider and Plate");
        assert_eq!(reach(EditorTool::Hide, HideStyle::Solid), 118.0, "the pair in its track");
        assert_eq!(reach(EditorTool::Hide, HideStyle::Mosaic), 118.0 + 13.0 + 96.0 + 122.0);
        assert_eq!(reach(EditorTool::Crop, HideStyle::Solid), 12.0 + 92.0 + 60.0 + 8.0 + 64.0);
    }

    #[test]
    fn the_pen_s_left_side_is_its_inset_eight_cells_a_divider_and_three_sizes_wide() {
        // 12 + eight 28 cells + a 13 divider + three 32 cells.
        assert_eq!(left_extent(EditorTool::Pen, HideStyle::Solid, &WORDS), 12.0 + 224.0 + 13.0 + 96.0);
    }
}
