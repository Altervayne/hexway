//! Hexpick's overlay on one screen. The base is the screen's frozen frame,
//! one to one and opaque from the first frame, the quiet mark round it and
//! the loupe beside the pointer, always on, with its plate showing the
//! colour under it. On the screen under the pointer the instrument bar rides
//! a layer above: the hint, the last pick kept open as a chip, Refresh and
//! Close. There are no guides, so nothing covers the pixel being judged.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LayerKey, LayerPainter, LayerScene, LogicalPoint, RenderContext};
use crate::screen_tools::{VirtualPoint, VirtualRect};
use crate::ui::copy::{HEXPICK_HINT, HEXPICK_REFRESH_TIP, TIP_CLOSE};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::glyph_set::RESTART;
use crate::ui::instruments::bar_state::{BarControl, BarPhase, BarState};
use crate::ui::instruments::frame_space::{FrameDrawer, FrameSpace};
use crate::ui::instruments::instrument_bar::{BarPart, InstrumentBar, draw_bar, place_bar};
use crate::ui::instruments::loupe::{LoupeKit, LoupeShown, draw_loupe};
use crate::ui::instruments::screen_mark::draw_screen_mark;

/// The bar's layer, and its gap under the top of the work area.
const BAR_LAYER: LayerKey = LayerKey(1);
const BAR_TOP_GAP: f32 = 16.0;
/// The bar's parts, by their place on it; the chip, when there is one, sits
/// before Refresh.
const REFRESH_PART: usize = 2;
const CLOSE_PART: usize = 3;
const CHIP_PART: usize = 2;

/// What a click on Hexpick's bar asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickControl {
    /// Freeze the screens again.
    Refresh,
    Close,
}

/// What a click on `control` of Hexpick's bar asks for, with the chip on it
/// or not.
pub fn pick_control(control: BarControl, chip: bool) -> Option<PickControl> {
    let shift = usize::from(chip && control.part >= CHIP_PART);
    match control.part - shift {
        REFRESH_PART => Some(PickControl::Refresh),
        CLOSE_PART => Some(PickControl::Close),
        _ => None,
    }
}

/// What one overlay shows this frame.
#[derive(Clone, Copy)]
pub struct PickScreen<'a> {
    /// The screen on the desktop, in its pixels.
    pub bounds: VirtualRect,
    /// The loupe, on the screen the pointer is on, while it is on a pixel.
    pub loupe: Option<LoupeShown<'a>>,
    /// The screen's work area, while the bar shows on this screen.
    pub work_area: Option<VirtualRect>,
    /// Whether the bar fades in, rests or fades out.
    pub phase: BarPhase,
    /// The last pick kept open: its colour and its value in the copy format.
    pub last_pick: Option<((u8, u8, u8), &'a str)>,
    /// The screen's frame wears the accent: a new freeze just landed.
    pub frame_lit: bool,
}

/// Paints one overlay: its base, and the bar's layer on the screen under the
/// pointer.
pub struct PickPainter<'a> {
    pub bar: &'a mut BarState,
    pub screen: PickScreen<'a>,
    pub palette: &'a Palette,
    pub style: BarStyle,
    pub catalog: &'static Catalog,
    /// Draws the frozen frame, one to one, over the whole overlay, and the
    /// loupe's part of it magnified.
    pub frame: FrameDrawer<'a>,
}

impl PickPainter<'_> {
    /// Run `body` with the bar.
    fn with_bar<Answer>(&self, body: impl FnOnce(&InstrumentBar<'_>) -> Answer) -> Answer {
        let refresh = BarPart::Button { glyph: &RESTART, side: 16.0, tip: self.catalog.text(HEXPICK_REFRESH_TIP) };
        let close = BarPart::Button { glyph: &CLOSE, side: 12.0, tip: self.catalog.text(TIP_CLOSE) };
        let (text, divider) = (BarPart::Text(self.catalog.text(HEXPICK_HINT)), BarPart::Divider);
        let (hovered, pressed) = (self.bar.hovered, self.bar.pressed);
        match self.screen.last_pick {
            Some((swatch, text_of)) => {
                let parts = [text, divider, BarPart::Chip { swatch, text: text_of }, refresh, close];
                body(&InstrumentBar { parts: &parts, hint: "", warn: false, hovered, pressed })
            }
            None => {
                let parts = [text, divider, refresh, close];
                body(&InstrumentBar { parts: &parts, hint: "", warn: false, hovered, pressed })
            }
        }
    }
}

impl LayerPainter for PickPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let bounds = self.screen.bounds;
        let whole = VirtualRect { left: 0, top: 0, right: bounds.right - bounds.left, bottom: bounds.bottom - bounds.top };
        (self.frame)(context, whole, LogicalPoint { x: 0.0, y: 0.0 }, 1)?;
        draw_screen_mark(context, self.palette, self.screen.frame_lit)?;
        let origin = VirtualPoint { x: bounds.left, y: bounds.top };
        let space = FrameSpace::new(origin, context.dpi_scale());
        if let Some(shown) = self.screen.loupe {
            let kit = LoupeKit { space, palette: self.palette, style: self.style };
            draw_loupe(context, kit, shown, &mut *self.frame)?;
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
    use super::{CHIP_PART, CLOSE_PART, PickControl, REFRESH_PART, pick_control};
    use crate::ui::instruments::bar_state::BarControl;

    #[test]
    fn the_bar_s_two_buttons_ask_for_a_new_freeze_and_for_the_close() {
        let control = |part| BarControl { part, option: 0 };
        assert_eq!(pick_control(control(REFRESH_PART), false), Some(PickControl::Refresh));
        assert_eq!(pick_control(control(CLOSE_PART), false), Some(PickControl::Close));
        assert_eq!(pick_control(control(0), false), None, "the words are no control");
        assert_eq!(pick_control(control(1), false), None, "nor is the divider");
    }

    #[test]
    fn a_chip_on_the_bar_moves_the_buttons_one_place_on_and_is_no_control() {
        let control = |part| BarControl { part, option: 0 };
        assert_eq!(pick_control(control(CHIP_PART), true), None, "the chip answers nothing");
        assert_eq!(pick_control(control(REFRESH_PART + 1), true), Some(PickControl::Refresh));
        assert_eq!(pick_control(control(CLOSE_PART + 1), true), Some(PickControl::Close));
        assert_eq!(pick_control(control(1), true), None);
    }
}
