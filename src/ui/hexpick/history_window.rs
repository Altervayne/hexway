//! The colour history window's body, on Settings' frame: a fixed 320 by 640
//! DIPs, its title bar the frame's own. From the top: the current colour as a
//! hexagon and a swatch with the Pick button, the three formats (a click
//! copies one; the copy format wears the tick), the favourites and the
//! history as a list, and the contrast card pinned at the foot. Nothing here
//! owns a setting: it draws what its facts hold and records where each
//! control sits.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::colour_list::draw_colour_list;
use super::contrast::{draw_contrast_card, partner_of};
use super::formats::draw_formats;
use crate::config::{BarStyle, CopyFormat, HexColour};
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Color, Easing, Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, LogicalSize, RenderContext, Shape,
    ShapeAxis, TextAlignment, TextStyle,
};
use crate::screen_tools::Pixel;
use crate::ui::ScreenToolsFacts;
use crate::ui::glyphs::glyph_instruments::EYEDROPPER;
use crate::ui::settings_copy as copy;

/// The window's client size: it neither sizes nor maximizes.
pub const HISTORY_SIZE: LogicalSize = LogicalSize { width: 320.0, height: 640.0 };

/// Where the window's parts sit, in window DIPs below a 40 DIP title bar.
pub(super) const SIDE: f32 = 16.0;
const LOUPE: LogicalRect = LogicalRect { left: 16.0, top: 60.0, right: 156.0, bottom: 180.0 };
const SWATCH: LogicalRect = LogicalRect { left: 172.0, top: 56.0, right: 304.0, bottom: 116.0 };
const PICK_BUTTON: LogicalRect = LogicalRect { left: 172.0, top: 124.0, right: 304.0, bottom: 156.0 };
pub(super) const FORMATS_TOP: f32 = 188.0;
/// The list's clip, the contrast card's specimen and the ratio line's top in
/// a window `height` DIPs tall: the foot is anchored to the bottom, so a
/// window the work area shortens gives the list what it loses.
pub fn list_rect(height: f32) -> LogicalRect {
    LogicalRect { left: SIDE, top: 300.0, right: 304.0, bottom: height.max(MINIMUM_HEIGHT) - 94.0 }
}

fn specimen_rect(height: f32) -> LogicalRect {
    let height = height.max(MINIMUM_HEIGHT);
    LogicalRect { left: SIDE, top: height - 88.0, right: 304.0, bottom: height - 40.0 }
}

/// The shortest window the layout holds: the list keeps about 100 DIPs.
pub const MINIMUM_HEIGHT: f32 = 494.0;

/// Which of the list's two groups a row is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Favourites,
    History,
}

/// A part of the window that answers input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HistoryTarget {
    /// The caption's Keep on top.
    Pin,
    Pick,
    Format(usize),
    /// A colour and its star, by the group it is listed in and its value, so
    /// a list that changes under a press never makes one act on another.
    Colour(Group, HexColour),
    Star(Group, HexColour),
    Swap,
    ClearAsk,
    ClearYes,
    ClearNo,
}

impl HistoryTarget {
    /// Whether it sits in the list, which clips and scrolls.
    pub fn in_list(self) -> bool {
        matches!(
            self,
            HistoryTarget::Colour(..)
                | HistoryTarget::Star(..)
                | HistoryTarget::ClearAsk
                | HistoryTarget::ClearYes
                | HistoryTarget::ClearNo
        )
    }
}

/// How long a copied format row's wash takes to fade.
const FLASH: Duration = Duration::from_millis(600);

/// What the window remembers between frames: the colour shown, the colour it
/// is set against, whether Clear history is being asked, Keep on top,
/// whether Shift was down at the last press, and the format row just copied
/// with the time of its copy.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryState {
    pub current: Option<HexColour>,
    pub second: Option<HexColour>,
    pub asking: bool,
    pub pinned: bool,
    pub shift: bool,
    pub flash: Option<(usize, Instant)>,
    newest: Option<HexColour>,
}

impl HistoryState {
    /// The row just copied and how much of its wash is left at `now`, from 1
    /// to 0; none once it has faded.
    pub fn flash_level(&self, now: Instant) -> Option<(usize, f32)> {
        let (row, at) = self.flash?;
        let elapsed = now.saturating_duration_since(at);
        let fade = Easing::Decelerate.progress(elapsed.as_secs_f32() / FLASH.as_secs_f32());
        (elapsed < FLASH).then_some((row, 1.0 - fade))
    }

    /// Let go of a flash that has faded by `now`: whether one still runs.
    pub fn flash_settle(&mut self, now: Instant) -> bool {
        if self.flash_level(now).is_none() {
            self.flash = None;
        }
        self.flash.is_some()
    }

    /// Follow the lists as they are now: a newer pick becomes the colour
    /// shown, and a colour the lists no longer hold is let go.
    pub fn follow(&mut self, facts: &ScreenToolsFacts) {
        let before = self.current;
        let held = |colour: &HexColour| facts.history.contains(colour) || facts.favourites.contains(colour);
        let newest = facts.history.first().copied();
        if newest != self.newest || self.current.is_none() {
            self.current = newest.or(self.current);
            self.newest = newest;
        }
        if self.current.is_some_and(|colour| !held(&colour)) {
            self.current = newest;
        }
        if self.second.is_some_and(|colour| !held(&colour)) {
            self.second = None;
        }
        if facts.history.is_empty() {
            self.asking = false;
        }
        if self.current != before {
            self.flash = None;
        }
    }
}

/// Everything one frame of the body reads.
pub struct Scene<'a> {
    pub facts: &'a ScreenToolsFacts,
    pub state: &'a HistoryState,
    pub catalog: &'a Catalog,
    pub palette: &'a Palette,
    pub style: BarStyle,
    pub hover: Option<HistoryTarget>,
    pub pressed: Option<HistoryTarget>,
    /// The format row just copied and the strength of its wash, 0 to 1.
    pub flash: Option<(usize, f32)>,
    pub focus: Option<HistoryTarget>,
    /// The list's scroll, and whether the focus shows.
    pub scroll: f32,
    pub focus_visible: bool,
    /// The window's size now: it may be shorter than 640 on a short screen.
    pub size: LogicalSize,
}

/// What a frame drew: where each control sits, and how tall the list is.
#[derive(Debug, Default)]
pub struct Drawn {
    pub hits: Vec<(LogicalRect, HistoryTarget)>,
    pub list_height: f32,
}

impl Scene<'_> {
    /// The corner of a card or a plate.
    pub(super) fn radius(&self) -> f32 {
        if self.style == BarStyle::Console { 0.0 } else { 8.0 }
    }

    pub(super) fn shape(&self, bounds: LogicalRect) -> Shape {
        Shape::RoundedRect { bounds, radius: self.radius() }
    }

    pub(super) fn list(&self) -> LogicalRect {
        list_rect(self.size.height)
    }

    pub(super) fn specimen(&self) -> LogicalRect {
        specimen_rect(self.size.height)
    }

    /// Where the ratio line starts, under the specimen.
    pub(super) fn ratio_top(&self) -> f32 {
        self.specimen().bottom + 4.0
    }

    pub(super) fn is_hot(&self, target: HistoryTarget) -> (bool, bool) {
        (self.hover == Some(target), self.pressed == Some(target))
    }

    pub(super) fn finish(&self) -> GlyphFinish {
        if self.style == BarStyle::Console { GlyphFinish::Square } else { GlyphFinish::Round }
    }

    /// The colour set against the current one.
    pub(super) fn partner(&self) -> Option<HexColour> {
        self.state.current.map(|current| partner_of(current, self.state.second))
    }
}

/// The text `colour` is copied as in `format`: code, the same in every
/// language.
pub fn colour_in_format(format: CopyFormat, colour: HexColour) -> String {
    super::colour_text(format, Pixel { red: colour.red, green: colour.green, blue: colour.blue })
}

/// Draw the body of the window.
pub fn draw_history_body(context: &mut RenderContext<'_>, scene: &Scene<'_>) -> Result<Drawn, RenderError> {
    let mut drawn = Drawn::default();
    let current = scene.state.current;
    draw_loupe(context, scene, current)?;
    draw_swatch(context, scene, current)?;
    draw_pick(context, scene, &mut drawn)?;
    draw_formats(context, scene, &mut drawn)?;
    drawn.list_height = draw_colour_list(context, scene, &mut drawn)?;
    draw_contrast_card(context, scene, &mut drawn)?;
    Ok(drawn)
}

/// The current colour as a hexagon, the loupe's own shape; before any pick,
/// its outline with the dropper in it.
fn draw_loupe(context: &mut RenderContext<'_>, scene: &Scene<'_>, current: Option<HexColour>) -> Result<(), RenderError> {
    let palette = scene.palette;
    let hexagon = Shape::Hexagon { bounds: LOUPE, point_depth: 35.0, axis: ShapeAxis::Horizontal };
    let fill = current.map_or(palette.surface_control, rgb);
    context.fill_shape(&hexagon, Fill::Solid(fill))?;
    context.outline_shape(&hexagon, palette.stroke_strong)?;
    if current.is_none() {
        let centre = LogicalPoint { x: (LOUPE.left + LOUPE.right) / 2.0, y: (LOUPE.top + LOUPE.bottom) / 2.0 };
        let glyph = LogicalRect { left: centre.x - 12.0, top: centre.y - 12.0, right: centre.x + 12.0, bottom: centre.y + 12.0 };
        context.stroke_glyph(&EYEDROPPER, glyph, palette.text_tertiary, scene.finish())?;
    }
    Ok(())
}

fn draw_swatch(context: &mut RenderContext<'_>, scene: &Scene<'_>, current: Option<HexColour>) -> Result<(), RenderError> {
    let palette = scene.palette;
    let plate = scene.shape(SWATCH);
    context.fill_shape(&plate, Fill::Solid(current.map_or(palette.surface_control, rgb)))?;
    context.outline_shape(&plate, palette.stroke_strong)
}

/// Pick: the accent button that opens the picker over the frozen screen.
fn draw_pick(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let palette = scene.palette;
    let (hovered, pressed) = scene.is_hot(HistoryTarget::Pick);
    let fill = if pressed { palette.accent_pressed } else if hovered { palette.accent_hover } else { palette.accent };
    context.fill_shape(&scene.shape(PICK_BUTTON), Fill::Solid(fill))?;
    let label = scene.catalog.text(copy::HISTORY_PICK);
    let width = context.measure_text(label, TextStyle::CaptionStrong).width.ceil();
    let left = ((PICK_BUTTON.left + PICK_BUTTON.right) - (width + 22.0)) / 2.0;
    let glyph = LogicalRect { left, top: PICK_BUTTON.top + 8.0, right: left + 16.0, bottom: PICK_BUTTON.top + 24.0 };
    context.stroke_glyph(&EYEDROPPER, glyph, palette.on_accent, scene.finish())?;
    let text = LogicalRect { left: left + 22.0, right: PICK_BUTTON.right, ..PICK_BUTTON };
    context.draw_text(label, TextStyle::CaptionStrong, text, palette.on_accent, TextAlignment::Leading)?;
    if scene.focus_visible && scene.focus == Some(HistoryTarget::Pick) {
        crate::ui::controls::draw_focus_ring(context, palette, scene.style, PICK_BUTTON, scene.radius())?;
    }
    drawn.hits.push((PICK_BUTTON, HistoryTarget::Pick));
    Ok(())
}

/// A colour as a drawing colour.
pub(super) fn rgb(colour: HexColour) -> Color {
    crate::render::theme::Rgb8::new(colour.red, colour.green, colour.blue).to_color()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FLASH, HistoryState};
    use std::time::{Duration, Instant};

    #[test]
    fn a_copied_row_s_wash_starts_whole_fades_and_lets_go_after_six_hundred_milliseconds() {
        let copied = Instant::now();
        let mut state = HistoryState { flash: Some((1, copied)), ..HistoryState::default() };
        assert_eq!(state.flash_level(copied), Some((1, 1.0)));
        let (_, middle) = state.flash_level(copied + FLASH / 2).expect("still fading");
        assert!(middle > 0.0 && middle < 0.5, "it fades fast first: {middle}");
        assert!(state.flash_level(copied + FLASH - Duration::from_millis(1)).is_some());
        assert_eq!(state.flash_level(copied + FLASH), None);
        assert!(state.flash_settle(copied + FLASH / 2), "still running");
        assert!(!state.flash_settle(copied + FLASH), "done");
        assert_eq!(state.flash, None, "and let go");
    }
}
