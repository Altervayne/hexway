//! Hexspan's overlay on one screen. The base is the screen's frozen frame,
//! one to one and opaque from the first frame, the quiet mark round it, and
//! what the tool measures or aims at on this screen, with the loupe beside
//! the pointer when it is on. On the screen under the pointer the instrument
//! bar and its hint ride a layer above, which fades in with the session's
//! first frame and hides while a drag is under way. The bar reads Spacing,
//! Line and Box, the snap toggle, the unit, the loupe toggle and Close.

// -- Crate Imports --
use super::measure_line::{MarkKit, draw_box_measure, draw_guides, draw_line_measure};
use super::spacing::draw_spacing;
use super::span_readout::{reading_lines, symbol};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, RenderContext,
};
use crate::screen_tools::{Measured, Mode, SpanTool, Unit, VirtualPoint, VirtualRect};
use crate::ui::copy::{
    SPAN_BOX, SPAN_HINT_BOX, SPAN_HINT_LINE, SPAN_HINT_SPACING, SPAN_LINE, SPAN_LOUPE_TIP, SPAN_ONE_SCREEN, SPAN_SNAP_TIP,
    SPAN_SPACING, TIP_CLOSE,
};
use crate::ui::glyphs::glyph_edit::{CLOSE, PLUS};
use crate::ui::glyphs::glyph_instruments::{BOX, RULER, SNAP};
use crate::ui::glyphs::glyph_set::SEARCH;
use crate::ui::instruments::bar_state::{BarControl, BarPhase, BarState};
use crate::ui::instruments::frame_space::{FrameDrawer, FrameSpace};
use crate::ui::instruments::instrument_bar::{BarPart, InstrumentBar, draw_bar, place_bar};
use crate::ui::instruments::loupe::{LoupeKit, LoupeShown, draw_loupe};
use crate::ui::instruments::screen_mark::draw_screen_mark;

/// The bar's layer, and its gap under the top of the work area.
const BAR_LAYER: LayerKey = LayerKey(1);
const BAR_TOP_GAP: f32 = 16.0;
/// The bar's parts, by their place on it.
const MODES_PART: usize = 0;
const SNAP_PART: usize = 2;
const UNITS_PART: usize = 3;
const LOUPE_PART: usize = 4;
const CLOSE_PART: usize = 5;
/// The units, in the order the bar shows them.
const UNITS: [Unit; 2] = [Unit::ScreenPixels, Unit::ScaledPixels];

/// What a click on Hexspan's bar asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanControl {
    Mode(Mode),
    Snap,
    Unit(Unit),
    Loupe,
    Close,
}

/// What a click on `control` of Hexspan's bar asks for.
pub fn span_control(control: BarControl) -> Option<SpanControl> {
    match control.part {
        MODES_PART => Mode::ALL.get(control.option).map(|mode| SpanControl::Mode(*mode)),
        SNAP_PART => Some(SpanControl::Snap),
        UNITS_PART => UNITS.get(control.option).map(|unit| SpanControl::Unit(*unit)),
        LOUPE_PART => Some(SpanControl::Loupe),
        CLOSE_PART => Some(SpanControl::Close),
        _ => None,
    }
}

/// What one overlay shows this frame.
#[derive(Clone, Copy)]
pub struct SpanScreen<'a> {
    /// The screen on the desktop, in its pixels.
    pub bounds: VirtualRect,
    pub tool: &'a SpanTool,
    /// Whether the loupe is on, which the bar's toggle shows.
    pub loupe_on: bool,
    /// The loupe, on the screen the pointer is on.
    pub loupe: Option<LoupeShown<'a>>,
    /// The screen's work area, while the bar shows on this screen.
    pub work_area: Option<VirtualRect>,
    /// Whether the bar fades in, rests or fades out.
    pub phase: BarPhase,
}

/// Paints one overlay: its base, and the bar's layer on the screen under the
/// pointer.
pub struct SpanPainter<'a> {
    pub bar: &'a mut BarState,
    pub screen: SpanScreen<'a>,
    pub palette: &'a Palette,
    pub style: BarStyle,
    pub catalog: &'static Catalog,
    /// Draws the frozen frame, one to one, over the whole overlay, and the
    /// loupe's part of it magnified.
    pub frame: FrameDrawer<'a>,
}

impl SpanPainter<'_> {
    /// Run `body` with the bar as the tool stands.
    fn with_bar<Answer>(&self, body: impl FnOnce(&InstrumentBar<'_>) -> Answer) -> Answer {
        let (tool, catalog) = (self.screen.tool, self.catalog);
        let modes = [
            (Some(&PLUS), catalog.text(SPAN_SPACING)),
            (Some(&RULER), catalog.text(SPAN_LINE)),
            (Some(&BOX), catalog.text(SPAN_BOX)),
        ];
        let units = UNITS.map(|unit| (None, symbol(unit)));
        let chosen_unit = UNITS.iter().position(|unit| *unit == tool.unit()).unwrap_or(0);
        let parts = [
            BarPart::Choice { options: &modes, chosen: tool.mode().index(), small: false },
            BarPart::Divider,
            BarPart::Toggle { glyph: &SNAP, on: tool.snapping(), tip: catalog.text(SPAN_SNAP_TIP) },
            BarPart::Choice { options: &units, chosen: chosen_unit, small: true },
            BarPart::Toggle { glyph: &SEARCH, on: self.screen.loupe_on, tip: catalog.text(SPAN_LOUPE_TIP) },
            BarPart::Button { glyph: &CLOSE, side: 12.0, tip: catalog.text(TIP_CLOSE) },
        ];
        let hint = match (tool.clamped(), tool.mode()) {
            (true, _) => SPAN_ONE_SCREEN,
            (false, Mode::Spacing) => SPAN_HINT_SPACING,
            (false, Mode::Line) => SPAN_HINT_LINE,
            (false, Mode::Box) => SPAN_HINT_BOX,
        };
        body(&InstrumentBar {
            parts: &parts,
            hint: catalog.text(hint),
            warn: tool.clamped(),
            hovered: self.bar.hovered,
            pressed: self.bar.pressed,
        })
    }

    /// What the tool measures or aims at on this screen; returns the plate of
    /// the label it drew, if any.
    fn paint_marks(
        &mut self,
        context: &mut RenderContext<'_>,
        space: FrameSpace,
    ) -> Result<Option<LogicalRect>, RenderError> {
        let size = context.bar_size();
        let kit = MarkKit {
            space,
            bounds: self.screen.bounds,
            screen: LogicalRect { left: 0.0, top: 0.0, right: size.width, bottom: size.height },
            palette: self.palette,
            style: self.style,
        };
        let tool = self.screen.tool;
        if let Some(at) = tool.guides_at().filter(|at| self.screen.bounds.contains(*at)) {
            draw_guides(context, kit, at)?;
        }
        let Some(shown) = tool.shown().filter(|shown| shown.screen == self.screen.bounds) else {
            return Ok(None);
        };
        let extents = match shown.measured {
            Measured::Line(line) if !line.is_straight() => Some(line.spans()),
            _ => None,
        };
        let lines = reading_lines((shown.measured.reading(), tool.unit(), shown.dpi), extents, self.catalog, self.palette);
        let label = match shown.measured {
            Measured::Spacing { spacing, at } => {
                draw_spacing(context, kit, (at, spacing.horizontal, spacing.vertical), &lines)?
            }
            Measured::Line(line) => draw_line_measure(context, kit, (line, &shown.edges), &lines)?,
            Measured::Box(area) => draw_box_measure(context, kit, area.area, &lines)?,
        };
        Ok(Some(label))
    }
}

impl LayerPainter for SpanPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let bounds = self.screen.bounds;
        let whole = VirtualRect { left: 0, top: 0, right: bounds.right - bounds.left, bottom: bounds.bottom - bounds.top };
        (self.frame)(context, whole, LogicalPoint { x: 0.0, y: 0.0 }, 1)?;
        draw_screen_mark(context, self.palette, false)?;
        let origin = VirtualPoint { x: bounds.left, y: bounds.top };
        let space = FrameSpace::new(origin, context.dpi_scale());
        let label = self.paint_marks(context, space)?;
        if let Some(shown) = self.screen.loupe {
            let kit = LoupeKit { space, palette: self.palette, style: self.style };
            draw_loupe(context, kit, LoupeShown { avoid: label, ..shown }, &mut *self.frame)?;
        }
        let placed = self.screen.work_area.map(|work| {
            let work_area = space.rect(work.left, work.top, work.right, work.bottom);
            self.with_bar(|bar| place_bar(context, bar, work_area, BAR_TOP_GAP))
        });
        self.bar.placed_now(placed);
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        self.bar.scene(BAR_LAYER, self.screen.phase)
    }

    fn settled_scene(&mut self) -> Option<LayerScene> {
        self.bar.settled_scene(self.screen.phase)
    }

    fn paint_layer(&mut self, key: LayerKey, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let Some(placed) = self.bar.placed.clone().filter(|_| key == BAR_LAYER) else {
            return Ok(());
        };
        let (palette, style) = (self.palette, self.style);
        self.with_bar(|bar| draw_bar(context, (palette, style), bar, &placed))
    }
}
