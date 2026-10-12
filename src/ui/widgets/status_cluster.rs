//! The status cluster: the quick settings' volume glyph on one plate, one
//! hit target that opens the quick settings panel, and the place the wheel
//! and the middle button change the volume. Its length is fixed, never set
//! by the level it shows. A Wide bar writes the device and the level beside
//! the glyph: the device's name trims, the level never does.

// -- Std Imports --
use std::cell::RefCell;
use std::rc::Rc;

// -- Crate Imports --
use crate::render::{Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::bar::WidgetFrame;
use crate::ui::copy::{ShownText, VOLUME_MUTED_WORD, VOLUME_NO_OUTPUT};
use crate::ui::glyphs::status_glyphs::draw_volume;
use crate::ui::status::{OutputKind, VolumeShown};
use crate::ui::widget::{Widget, WidgetAction};

/// A status glyph's side on the bar.
const GLYPH: f32 = 20.0;
/// Where a Wide row's words start and end, from the element's start.
pub(super) const WIDE_WORDS: (f32, f32) = (36.0, 216.0);

/// What the cluster shows of the sound.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct ClusterSound {
    pub(in crate::ui) volume: VolumeShown,
    /// The output's name and kind, on a bar that writes words.
    pub(in crate::ui) device: Option<(ShownText, OutputKind)>,
}

pub(in crate::ui) struct StatusCluster {
    sound: Rc<RefCell<ClusterSound>>,
}

impl StatusCluster {
    pub(in crate::ui) fn new(sound: Rc<RefCell<ClusterSound>>) -> StatusCluster {
        StatusCluster { sound }
    }
}

/// Where the volume's glyph sits in a cluster element of `bounds`: centred
/// on a horizontal or slim bar, at the start of a Wide row.
pub(in crate::ui) fn volume_glyph_rect(bounds: LogicalRect, wide: bool) -> LogicalRect {
    let middle_y = (bounds.top + bounds.bottom) / 2.0;
    let left = if wide {
        bounds.left + 8.0
    } else {
        (bounds.left + bounds.right - GLYPH) / 2.0
    };
    LogicalRect {
        left,
        top: middle_y - GLYPH / 2.0,
        right: left + GLYPH,
        bottom: middle_y + GLYPH / 2.0,
    }
}

impl Widget for StatusCluster {
    fn is_interactive(&self) -> bool {
        true
    }

    fn on_click(&self) -> WidgetAction {
        WidgetAction::OpenQuickSettings
    }

    fn draw(&self, context: &mut RenderContext<'_>, frame: &WidgetFrame<'_>) -> Result<(), RenderError> {
        let spec = frame.look.spec;
        let palette = frame.look.palette;
        let sound = self.sound.borrow();
        let finish = if spec.is_console() { GlyphFinish::Square } else { GlyphFinish::Round };
        let glyph = volume_glyph_rect(frame.bounds, spec.is_wide());
        draw_volume(context, glyph, sound.volume, palette.text_primary, palette, finish)?;
        let Some((device, _)) = sound.device.as_ref().filter(|_| spec.is_wide()) else {
            return Ok(());
        };
        let catalog = frame.look.catalog;
        let words = LogicalRect {
            left: frame.bounds.left + WIDE_WORDS.0,
            right: frame.bounds.left + WIDE_WORDS.1,
            ..frame.bounds
        };
        let value = match sound.volume {
            VolumeShown::Level { muted: true, .. } => catalog.text(VOLUME_MUTED_WORD).to_owned(),
            VolumeShown::Level { level, .. } => level.to_string(),
            VolumeShown::NoOutput => {
                let text = catalog.text(VOLUME_NO_OUTPUT);
                return context.draw_text(text, TextStyle::Caption, words, palette.text_secondary, TextAlignment::Leading);
            }
            VolumeShown::Unknown => return Ok(()),
        };
        let value_width = context.measure_text(&value, TextStyle::Caption).width.ceil();
        context.draw_text(&value, TextStyle::Caption, words, palette.text_primary, TextAlignment::Trailing)?;
        let name = LogicalRect {
            right: words.right - value_width - 6.0,
            ..words
        };
        context.draw_text(device.as_str(), TextStyle::Caption, name, palette.text_primary, TextAlignment::Leading)
    }
}
