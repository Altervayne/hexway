//! Hexspan's overlay on one screen. The base is the screen's frozen frame,
//! one to one and opaque from the first frame, the quiet mark round it, and
//! what the tool measures or aims at on this screen. On the screen under the
//! pointer the instrument bar and its hint ride a layer above, which fades
//! in with the session's first frame and hides while a drag is under way.
//! The bar reads Spacing, Line and Box, the snap toggle, the unit and Close.

// -- Crate Imports --
use super::measure_line::{MarkKit, draw_box_measure, draw_guides, draw_line_measure};
use super::spacing::draw_spacing;
use super::span_readout::{reading_lines, symbol};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LayerKey, LayerMotion, LayerPainter, LayerScene, LayerSpec, LogicalPoint, LogicalRect,
    RenderContext,
};
use crate::screen_tools::{Measured, Mode, SpanTool, Unit, VirtualPoint, VirtualRect};
use crate::ui::copy::{SPAN_BOX, SPAN_HINT_BOX, SPAN_HINT_LINE, SPAN_HINT_SPACING, SPAN_LINE, SPAN_ONE_SCREEN, SPAN_SPACING};
use crate::ui::glyphs::glyph_edit::{CLOSE, PLUS};
use crate::ui::glyphs::glyph_instruments::{BOX, RULER, SNAP};
use crate::ui::instruments::frame_space::FrameSpace;
use crate::ui::instruments::instrument_bar::{BarControl, BarPart, BarPlaced, InstrumentBar, draw_bar, place_bar};
use crate::ui::instruments::screen_mark::draw_screen_mark;
use crate::ui::motion::INSTRUMENTS;

/// The bar's layer, and its gap under the top of the work area.
const BAR_LAYER: LayerKey = LayerKey(1);
const BAR_TOP_GAP: f32 = 16.0;
/// The bar's parts, by their place on it.
const MODES_PART: usize = 0;
const SNAP_PART: usize = 2;
const UNITS_PART: usize = 3;
const CLOSE_PART: usize = 4;
/// The units, in the order the bar shows them.
const UNITS: [Unit; 2] = [Unit::ScreenPixels, Unit::ScaledPixels];

/// What a click on Hexspan's bar asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanControl {
    Mode(Mode),
    Snap,
    Unit(Unit),
    Close,
}

fn control_of(control: BarControl) -> Option<SpanControl> {
    match control.part {
        MODES_PART => Mode::ALL.get(control.option).map(|mode| SpanControl::Mode(*mode)),
        SNAP_PART => Some(SpanControl::Snap),
        UNITS_PART => UNITS.get(control.option).map(|unit| SpanControl::Unit(*unit)),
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
    /// The screen's work area, while the bar shows on this screen.
    pub work_area: Option<VirtualRect>,
    /// The session's first frame: the bar fades in.
    pub entering: bool,
}

/// One overlay's bar across its frames: where its controls sit, and the
/// one the pointer is on or pressed.
#[derive(Debug, Default)]
pub struct SpanOverlay {
    placed: Option<BarPlaced>,
    hovered: Option<BarControl>,
    pressed: Option<BarControl>,
}

impl SpanOverlay {
    /// Whether `point` (overlay DIPs) is on the bar or its hint.
    pub fn on_bar(&self, point: LogicalPoint) -> bool {
        self.placed.as_ref().is_some_and(|placed| placed.plate.contains(point) || placed.hint.contains(point))
    }

    fn control(&self, point: LogicalPoint) -> Option<BarControl> {
        self.placed.as_ref()?.control_at(point)
    }

    /// The pointer is at `point`, or off the overlay: returns whether the
    /// bar draws again.
    pub fn hover(&mut self, point: Option<LogicalPoint>) -> bool {
        let hovered = point.and_then(|point| self.control(point));
        std::mem::replace(&mut self.hovered, hovered) != hovered
    }

    /// A press at `point`: whether the bar takes it, which it then keeps
    /// until the release.
    pub fn press(&mut self, point: LogicalPoint) -> bool {
        self.pressed = self.control(point);
        self.on_bar(point)
    }

    /// Whether the bar holds a press.
    pub fn holds_press(&self) -> bool {
        self.pressed.is_some()
    }

    /// The release ending a press the bar kept: what a click on one control
    /// asks for.
    pub fn release(&mut self, point: LogicalPoint) -> Option<SpanControl> {
        let pressed = self.pressed.take()?;
        (self.control(point) == Some(pressed)).then(|| control_of(pressed)).flatten()
    }
}

/// Paints one overlay: its base, and the bar's layer on the screen under the
/// pointer.
pub struct SpanPainter<'a> {
    pub overlay: &'a mut SpanOverlay,
    pub screen: SpanScreen<'a>,
    pub palette: &'a Palette,
    pub style: BarStyle,
    pub catalog: &'static Catalog,
    /// Draws the frozen frame, one to one, over the whole overlay.
    pub frame: &'a mut dyn FnMut(&mut RenderContext<'_>) -> Result<(), RenderError>,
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
            BarPart::Toggle { glyph: &SNAP, on: tool.snapping() },
            BarPart::Choice { options: &units, chosen: chosen_unit, small: true },
            BarPart::Button { glyph: &CLOSE, side: 12.0 },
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
            hovered: self.overlay.hovered,
            pressed: self.overlay.pressed,
        })
    }

    /// What the tool measures or aims at on this screen.
    fn paint_marks(&mut self, context: &mut RenderContext<'_>, space: FrameSpace) -> Result<(), RenderError> {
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
            return Ok(());
        };
        let extents = match shown.measured {
            Measured::Line(line) if !line.is_straight() => Some(line.spans()),
            _ => None,
        };
        let lines = reading_lines((shown.measured.reading(), tool.unit(), shown.dpi), extents, self.catalog, self.palette);
        match shown.measured {
            Measured::Spacing { spacing, at } => {
                draw_spacing(context, kit, (at, spacing.horizontal, spacing.vertical), &lines)
            }
            Measured::Line(line) => draw_line_measure(context, kit, (line, &shown.edges), &lines),
            Measured::Box(area) => draw_box_measure(context, kit, area.area, &lines),
        }
    }
}

impl LayerPainter for SpanPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        (self.frame)(context)?;
        draw_screen_mark(context, self.palette)?;
        let origin = VirtualPoint { x: self.screen.bounds.left, y: self.screen.bounds.top };
        let space = FrameSpace::new(origin, context.dpi_scale());
        self.paint_marks(context, space)?;
        let placed = self.screen.work_area.map(|work| {
            let work_area = space.rect(work.left, work.top, work.right, work.bottom);
            self.with_bar(|bar| place_bar(context, bar, work_area, BAR_TOP_GAP))
        });
        if placed.is_none() {
            self.overlay.hovered = None;
            self.overlay.pressed = None;
        }
        self.overlay.placed = placed;
        Ok(())
    }

    fn scene(&mut self) -> LayerScene {
        let Some(placed) = &self.overlay.placed else {
            return LayerScene::default();
        };
        let motion = match self.screen.entering {
            true => LayerMotion::From { opacity: 0.0, offset: LogicalPoint { x: 0.0, y: 0.0 }, timing: INSTRUMENTS.enter },
            false => LayerMotion::None,
        };
        LayerScene { layers: vec![LayerSpec::painted(BAR_LAYER, placed.bounds(), true).with_motion(motion)] }
    }

    fn paint_layer(&mut self, key: LayerKey, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let Some(placed) = self.overlay.placed.clone().filter(|_| key == BAR_LAYER) else {
            return Ok(());
        };
        let (palette, style) = (self.palette, self.style);
        self.with_bar(|bar| draw_bar(context, (palette, style), bar, &placed))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CLOSE_PART, SNAP_PART, SpanControl, SpanOverlay};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::instruments::instrument_bar::{BarControl, BarPlaced};

    fn at(x: f32, y: f32) -> LogicalPoint {
        LogicalPoint { x, y }
    }

    /// A bar with the snap toggle at 0 to 32 and Close at 40 to 72.
    fn overlay() -> SpanOverlay {
        let control = |part, left| (BarControl { part, option: 0 }, LogicalRect { left, top: 0.0, right: left + 32.0, bottom: 32.0 });
        let placed = BarPlaced::with_controls(vec![control(SNAP_PART, 0.0), control(CLOSE_PART, 40.0)]);
        SpanOverlay { placed: Some(placed), ..SpanOverlay::default() }
    }

    #[test]
    fn a_click_chooses_a_control_only_when_it_ends_on_the_one_it_began_on() {
        let mut overlay = overlay();
        assert!(overlay.press(at(10.0, 10.0)), "the bar keeps a press on it");
        assert_eq!(overlay.release(at(50.0, 10.0)), None, "released on Close: nothing");
        assert!(!overlay.holds_press(), "the press is over either way");
        overlay.press(at(10.0, 10.0));
        assert_eq!(overlay.release(at(12.0, 20.0)), Some(SpanControl::Snap));
        overlay.press(at(50.0, 10.0));
        assert_eq!(overlay.release(at(50.0, 10.0)), Some(SpanControl::Close));
        assert!(!overlay.press(at(200.0, 300.0)), "off the bar the session takes it");
        assert_eq!(overlay.release(at(200.0, 300.0)), None);
    }
}
