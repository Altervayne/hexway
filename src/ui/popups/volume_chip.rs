//! The volume popup: a small plate by the volume's glyph or the media
//! controls while the wheel moves the volume, showing the level, the muted
//! glyph after a middle click, or that there is no output. While a gesture
//! is held at its raise, its outline takes the accent once and gives it back
//! when the gesture ends: no motion. It never takes a click or the focus.

// -- Crate Imports --
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LayerKey, LayerPainter, LayerScene, LogicalRect, RenderContext, Shape,
    TextAlignment, TextStyle,
};
use crate::ui::controls::centred_box;
use crate::ui::copy::CHIP_NO_OUTPUT;
use crate::ui::glyphs::status_glyphs::draw_volume;
use crate::ui::status::VolumeShown;

/// The popup's least size, and the room around its words.
pub const VOLUME_CHIP_SIZE: (f32, f32) = (36.0, 28.0);
const WORDS_PADDING: f32 = 8.0;
/// What the popup shows for a volume not known.
const UNKNOWN_LEVEL: &str = "--";

/// What the popup shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeChipContent {
    Level(u8),
    Muted,
    /// No output, or one that refuses a level.
    NoOutput,
    /// The volume is not known yet, or the audio service does not answer.
    Unknown,
}

/// The popup as drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolumeChipView {
    pub content: VolumeChipContent,
    /// The gesture is held at its raise.
    pub capped: bool,
    pub style: BarStyle,
}

impl VolumeChipView {
    /// The popup's width: the least, or its words and their room.
    pub fn width(&self, catalog: &Catalog, measure: &dyn Fn(&str, TextStyle) -> f32) -> f32 {
        match self.content {
            VolumeChipContent::NoOutput => {
                (measure(catalog.text(CHIP_NO_OUTPUT), TextStyle::Caption).ceil() + WORDS_PADDING * 2.0).max(VOLUME_CHIP_SIZE.0)
            }
            VolumeChipContent::Level(_) | VolumeChipContent::Muted | VolumeChipContent::Unknown => VOLUME_CHIP_SIZE.0,
        }
    }
}

/// Draws the popup filling its window.
pub struct VolumeChipPainter<'a> {
    view: VolumeChipView,
    palette: &'a Palette,
    catalog: &'a Catalog,
}

impl<'a> VolumeChipPainter<'a> {
    pub fn new(view: VolumeChipView, palette: &'a Palette, catalog: &'a Catalog) -> VolumeChipPainter<'a> {
        VolumeChipPainter { view, palette, catalog }
    }
}

impl LayerPainter for VolumeChipPainter<'_> {
    fn paint_base(&mut self, context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        let palette = self.palette;
        let size = context.bar_size();
        let bounds = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: size.width,
            bottom: size.height,
        };
        let (plate, finish) = match self.view.style {
            BarStyle::Premium => (Shape::RoundedRect { bounds, radius: 8.0 }, GlyphFinish::Round),
            BarStyle::Console => (Shape::Chamfer { bounds, cut: 4.0 }, GlyphFinish::Square),
        };
        context.fill_shape(&plate, Fill::Solid(palette.surface_raised))?;
        let edge = if self.view.capped { palette.accent } else { palette.stroke_subtle };
        context.outline_shape(&plate, edge)?;
        match self.view.content {
            VolumeChipContent::Level(level) => {
                context.draw_text(&level.to_string(), TextStyle::BarValue, bounds, palette.text_primary, TextAlignment::Center)
            }
            VolumeChipContent::Muted => {
                let muted = VolumeShown::Level { level: 0, muted: true };
                draw_volume(context, centred_box(bounds, 16.0), muted, palette.text_primary, palette, finish)
            }
            VolumeChipContent::NoOutput => {
                let text = self.catalog.text(CHIP_NO_OUTPUT);
                context.draw_text(text, TextStyle::Caption, bounds, palette.text_primary, TextAlignment::Center)
            }
            VolumeChipContent::Unknown => {
                context.draw_text(UNKNOWN_LEVEL, TextStyle::BarValue, bounds, palette.text_secondary, TextAlignment::Center)
            }
        }
    }

    fn scene(&mut self) -> LayerScene {
        LayerScene { layers: Vec::new() }
    }

    fn paint_layer(&mut self, _key: LayerKey, _context: &mut RenderContext<'_>) -> Result<(), RenderError> {
        Ok(())
    }
}
