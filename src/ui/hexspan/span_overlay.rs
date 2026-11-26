//! Hexspan's overlay on one screen. The base is the screen's frozen frame,
//! one to one and opaque from the first frame, the quiet mark round it, and
//! what the tool measures or aims at on this screen, with the loupe beside
//! the pointer when it is on. On the screen under the pointer the instrument
//! bar and its hint ride a layer above, which fades in with the session's
//! first frame and hides while a drag is under way. The bar reads Spacing,
//! Line and Box, the magnet, the unit, the loupe toggle and Close; the
//! hint lists the keys of the mode, from the shortcut tables.

// -- Crate Imports --
use super::measure_line::{MarkKit, draw_box_measure, draw_guides, draw_line_measure};
use super::spacing::draw_spacing;
use super::span_readout::{reading_lines, symbol};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{
    Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalPoint, LogicalRect, RenderContext,
};
use crate::screen_tools::{Measured, Mode, SpanTool, Unit, VirtualPoint, VirtualRect};
use crate::shortcuts::{Combo, key_by_id};
use crate::ui::copy::{HINT_ALL_KEYS, SPAN_BOX, SPAN_LINE, SPAN_LOUPE_TIP, SPAN_ONE_SCREEN, SPAN_SPACING, TIP_CLOSE};
use crate::ui::glyphs::glyph_edit::{CLOSE, PLUS};
use crate::ui::glyphs::glyph_instruments::{BOX, RULER};
use crate::ui::glyphs::glyph_set::SEARCH;
use crate::ui::instruments::bar_state::{BarControl, BarPhase, BarState};
use crate::ui::instruments::frame_space::{FrameDrawer, FrameSpace};
use crate::ui::instruments::hint_items::{HintFor, hint_items};
use crate::ui::instruments::hint_list::{ALL_KEYS_PART, BarHint};
use crate::ui::instruments::instrument_bar::{BarPart, InstrumentBar, draw_bar, place_bar};
use crate::ui::instruments::loupe::{LoupeKit, LoupeShown, draw_loupe};
use crate::ui::instruments::magnet_part::MagnetWords;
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
    /// The hint's link to the list of every shortcut.
    AllKeys,
}

/// What a click on `control` of Hexspan's bar asks for.
pub fn span_control(control: BarControl) -> Option<SpanControl> {
    match control.part {
        ALL_KEYS_PART => Some(SpanControl::AllKeys),
        MODES_PART => Mode::ALL.get(control.option).map(|mode| SpanControl::Mode(*mode)),
        SNAP_PART => Some(SpanControl::Snap),
        UNITS_PART => UNITS.get(control.option).map(|unit| SpanControl::Unit(*unit)),
        LOUPE_PART => Some(SpanControl::Loupe),
        CLOSE_PART => Some(SpanControl::Close),
        _ => None,
    }
}

/// The key of Hexspan's bar `control`, from the shortcut tables; `None` for
/// a control with no key.
pub fn span_shortcut(control: BarControl) -> Option<Combo> {
    let id = match span_control(control)? {
        SpanControl::Mode(Mode::Spacing) => "span.spacing",
        SpanControl::Mode(Mode::Line) => "span.line",
        SpanControl::Mode(Mode::Box) => "span.box",
        SpanControl::Snap => "span.snap",
        SpanControl::Loupe => "span.loupe",
        SpanControl::Close => "tool.cancel",
        SpanControl::Unit(_) | SpanControl::AllKeys => return None,
    };
    key_by_id(id)?.keys.first().copied()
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
    /// Ctrl is held: the magnet shows what the gesture does.
    pub control: bool,
}

/// Paints one overlay: its base, and the bar's layer on the screen under the
/// pointer.
pub struct SpanPainter<'a> {
    pub bar: &'a mut BarState,
    pub screen: SpanScreen<'a>,
    pub palette: &'a Palette,
    /// What lies over the frozen screen draws with this one.
    pub instrument: &'a InstrumentPalette,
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
        let magnet = MagnetWords::new(tool.snapping(), self.screen.control, catalog);
        let parts = [
            BarPart::Choice { options: &modes, chosen: tool.mode().index(), small: false, disabled: None },
            BarPart::Divider,
            magnet.part(),
            BarPart::Choice { options: &units, chosen: chosen_unit, small: true, disabled: None },
            BarPart::Toggle { glyph: &SEARCH, on: self.screen.loupe_on, ring: false, tip: catalog.text(SPAN_LOUPE_TIP) },
            BarPart::Button { glyph: &CLOSE, side: 12.0, tip: catalog.text(TIP_CLOSE) },
        ];
        let hint_for = HintFor::Span { mode: tool.mode(), snapping: tool.snapping(), control: self.screen.control };
        let items = hint_items(hint_for, catalog);
        let hint = match tool.clamped() {
            true => BarHint::Warning(catalog.text(SPAN_ONE_SCREEN)),
            false => BarHint::Keys { items: &items, link: self.bar.link_words(catalog.text(HINT_ALL_KEYS)) },
        };
        body(&InstrumentBar { parts: &parts, hint, hovered: self.bar.hovered, pressed: self.bar.pressed })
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
            palette: self.instrument,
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
        let lines = reading_lines((shown.measured.reading(), tool.unit(), shown.dpi), extents, self.catalog, self.instrument);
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
        draw_screen_mark(context, self.instrument, false)?;
        let origin = VirtualPoint { x: bounds.left, y: bounds.top };
        let space = FrameSpace::new(origin, context.dpi_scale());
        let label = self.paint_marks(context, space)?;
        if let Some(shown) = self.screen.loupe {
            let kit = LoupeKit { space, palette: self.instrument, style: self.style };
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        BarControl, CLOSE_PART, LOUPE_PART, MODES_PART, SNAP_PART, SpanPainter, SpanScreen, UNITS_PART, span_shortcut,
    };
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::theme::{InstrumentPalette, Palette};
    use crate::render::{Error as RenderError, LogicalPoint, RenderContext, RenderDevice};
    use crate::screen_tools::{Mode, SpanTool, Unit, VirtualRect};
    use crate::shortcuts::{Combo, KeyRef};
    use crate::ui::glyphs::glyph_instruments::MAGNET;
    use crate::ui::instruments::bar_state::{BarPhase, BarState};
    use crate::ui::instruments::instrument_bar::{BarPart, bar_width};

    fn key_of(part: usize, option: usize) -> Option<Combo> {
        span_shortcut(BarControl { part, option })
    }

    #[test]
    fn the_bars_controls_have_the_keys_the_tables_give_them() {
        assert_eq!(key_of(SNAP_PART, 0), Some(Combo::bare(KeyRef::Letter(b'S'))));
        assert_eq!(key_of(LOUPE_PART, 0), Some(Combo::bare(KeyRef::Letter(b'L'))));
        assert_eq!(key_of(CLOSE_PART, 0), Some(Combo::bare(KeyRef::Escape)));
        for option in 0..3u8 {
            let by_place = Combo::by_place(KeyRef::Digit(option + 1));
            assert_eq!(key_of(MODES_PART, usize::from(option)), Some(by_place), "mode {option} is found by its place");
        }
        assert_eq!(key_of(UNITS_PART, 0), None, "the units have no key");
        assert_eq!(key_of(usize::MAX, 0), None, "nor has the link");
    }

    /// The bar's magnet part and its width, as the painter lays it for `catalog`,
    /// `control` being whether Ctrl is held.
    fn laid(catalog: &'static Catalog, snapping: bool, control: bool) -> ((bool, bool), f32) {
        let device = RenderDevice::new().expect("a render device");
        let mut found = ((false, false), 0.0);
        let drawn = device.draw_pixels(8, 96, |context| {
            let tool = SpanTool::new(Mode::Line, Unit::ScreenPixels, snapping);
            let mut bar = BarState::default();
            let mut frame = |_: &mut RenderContext<'_>, _: VirtualRect, _: LogicalPoint, _: u32| -> Result<(), RenderError> { Ok(()) };
            let bounds = VirtualRect { left: 0, top: 0, right: 1280, bottom: 720 };
            let screen = SpanScreen { bounds, tool: &tool, loupe_on: false, loupe: None, work_area: None, phase: BarPhase::Shown, control };
            let painter = SpanPainter { bar: &mut bar, screen, palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style: BarStyle::Premium, catalog, frame: &mut frame };
            found = painter.with_bar(|bar| {
                let BarPart::Toggle { glyph, on, ring, .. } = bar.parts[SNAP_PART] else {
                    panic!("the magnet takes the place of the snap toggle");
                };
                assert_eq!(*glyph, MAGNET);
                ((on, ring), bar_width(context, bar.parts))
            });
            Ok(())
        });
        drawn.expect("drawn");
        found
    }

    #[test]
    fn the_magnet_takes_the_snap_toggle_s_place_lit_as_the_gesture_snaps_and_ringed_while_ctrl_is_held() {
        let english = Catalog::english();
        assert_eq!(laid(english, true, false).0, (true, false));
        assert_eq!(laid(english, false, false).0, (false, false));
        assert_eq!(laid(english, true, true).0, (false, true), "Ctrl skips it once");
        assert_eq!(laid(english, false, true).0, (true, true), "Ctrl snaps once");
    }

    #[test]
    fn the_bar_stands_inside_the_narrowest_work_area_in_both_languages() {
        let room = 760.0 - 32.0;
        for catalog in [Catalog::english(), Catalog::bundled("fr").expect("French is bundled")] {
            let width = laid(catalog, true, false).1;
            assert!(width <= room, "{}: {width} DIPs wide, over the {room} a 760 work area leaves", catalog.tag());
        }
    }
}
