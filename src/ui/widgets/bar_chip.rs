//! The run and watch chips as a top bar shows them: a glyph and one line while
//! a routine runs or a window is watched, each as wide as its line. A bar
//! short of room keeps the glyph, the run's with its step count beside it. A
//! hover says the whole of it. A click on the run's calls the run chip up; one
//! on the watch's brings the watched window forward.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::WidgetFrame;
use crate::ui::controls::centred_box;
use crate::ui::glyphs::glyph_set::{SEARCH, SEQUENCE};
use crate::ui::widget::{Widget, WidgetAction};

/// The glyph's side.
const GLYPH: f32 = 16.0;
/// The inset at each end of a chip and the gap between the glyph and its
/// line, with the words and with the count.
const INSET: f32 = 8.0;
const GAP: f32 = 6.0;
const SHORT_INSET: f32 = 4.0;
const SHORT_GAP: f32 = 4.0;
/// The widest a line is drawn.
const WIDEST_LINE: f32 = 168.0;
/// A line's box.
const LINE: f32 = 18.0;
/// The style both lines are drawn in.
pub const BAR_CHIP_TEXT: TextStyle = TextStyle::Caption;

/// Which chip a cell is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BarChipKind {
    Run,
    Watch,
}

/// A chip's extent along the bar, in DIPs: with its words, and short of
/// room, where zero is the glyph alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChipSize {
    pub full: u16,
    pub short: u16,
}

/// What one chip says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarChip {
    line: String,
    /// What stays of the line on a bar short of room.
    short: Option<String>,
    /// The hover's lines.
    pub(in crate::ui) tip: Vec<String>,
    pub(in crate::ui) size: ChipSize,
}

impl BarChip {
    /// A chip saying `line`, or `short` where room is short, its hover `tip`;
    /// `measure` gives a text's width in `BAR_CHIP_TEXT`.
    pub fn new(line: String, short: Option<String>, tip: Vec<String>, measure: impl Fn(&str) -> f32) -> BarChip {
        let wide = |text: &str| measure(text).min(WIDEST_LINE).ceil();
        let full = (INSET * 2.0 + GLYPH + GAP + wide(&line)) as u16;
        let shortened = short.as_deref().map_or(0, |text| (SHORT_INSET * 2.0 + GLYPH + SHORT_GAP + wide(text)) as u16);
        BarChip { line, short, tip, size: ChipSize { full, short: shortened } }
    }
}

/// The chips a bar shows; a chip with nothing to say is not there.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BarChips {
    pub run: Option<BarChip>,
    pub watch: Option<BarChip>,
}

impl BarChips {
    pub(in crate::ui) fn get(&self, kind: BarChipKind) -> Option<&BarChip> {
        match kind {
            BarChipKind::Run => self.run.as_ref(),
            BarChipKind::Watch => self.watch.as_ref(),
        }
    }
}

pub(in crate::ui) struct BarChipCell {
    kind: BarChipKind,
    shown: Rc<RefCell<BarChips>>,
}

impl BarChipCell {
    pub(in crate::ui) fn new(kind: BarChipKind, shown: Rc<RefCell<BarChips>>) -> BarChipCell {
        BarChipCell { kind, shown }
    }
}

impl Widget for BarChipCell {
    fn is_interactive(&self) -> bool {
        true
    }

    fn on_click(&self) -> WidgetAction {
        match self.kind {
            BarChipKind::Run => WidgetAction::CallRunChip,
            BarChipKind::Watch => WidgetAction::ShowWatched,
        }
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let palette = frame.look.palette;
        let bounds = frame.bounds;
        let finish = if frame.look.spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        let ink = if frame.state.hovered { palette.text_primary } else { palette.text_secondary };
        let shown = self.shown.borrow();
        let Some(chip) = shown.get(self.kind) else {
            return Ok(());
        };
        let mark = match self.kind {
            BarChipKind::Run => &SEQUENCE,
            BarChipKind::Watch => &SEARCH,
        };
        let (line, inset, gap) = match (frame.compact, &chip.short) {
            (false, _) => (&chip.line, INSET, GAP),
            (true, Some(short)) => (short, SHORT_INSET, SHORT_GAP),
            (true, None) => return context.stroke_glyph(mark, centred_box(bounds, GLYPH), ink, finish),
        };
        let middle = (bounds.top + bounds.bottom) / 2.0;
        let square = LogicalRect {
            left: bounds.left + inset,
            top: middle - GLYPH / 2.0,
            right: bounds.left + inset + GLYPH,
            bottom: middle + GLYPH / 2.0,
        };
        context.stroke_glyph(mark, square, ink, finish)?;
        let room = LogicalRect {
            left: square.right + gap,
            top: middle - LINE / 2.0,
            right: bounds.right - inset,
            bottom: middle + LINE / 2.0,
        };
        context.draw_text(line, BAR_CHIP_TEXT, room, palette.text_primary, TextAlignment::Leading)
    }
}
