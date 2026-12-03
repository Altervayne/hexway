//! The Number bases page's two choices, in segmented controls under the note:
//! how negative numbers are written, and, in two's complement only, the width.
//! Each is one stop of the keyboard, ringed on the option chosen.

// -- Crate Imports --
use super::bases_mode::{Mode, Width};
use super::window::{ConverterTarget, Drawn, Scene};
use crate::locale::{TemplateKey, TextKey};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextStyle};
use crate::ui::controls::{SegmentedLook, draw_focus_ring, draw_segmented, segmented_size};

const MODE_TWOS: TextKey = TextKey::new("converter.bases_mode_twos");
const MODE_MINUS: TextKey = TextKey::new("converter.bases_mode_minus");
const BITS: TemplateKey<1> = TemplateKey::new("converter.bases_bits", ["bits"]);

/// How far the first choice sits below the note, and the second below the first.
const NOTE_GAP: f32 = 12.0;
const CHOICE_GAP: f32 = 8.0;

/// What one choice draws and answers as.
struct Choice<'a> {
    labels: &'a [String],
    chosen: usize,
    option: fn(usize) -> ConverterTarget,
    stop: ConverterTarget,
}

/// Draw the choices under `note`, recording each option that answers.
pub(super) fn draw_choices(context: &mut RenderContext<'_>, scene: &Scene<'_>, note: LogicalRect, drawn: &mut Drawn) -> Result<(), RenderError> {
    let format = scene.state.tools.bases().format();
    let modes = [scene.catalog.text(MODE_TWOS).to_owned(), scene.catalog.text(MODE_MINUS).to_owned()];
    let chosen = Mode::ALL.iter().position(|mode| *mode == format.mode).unwrap_or_default();
    let mode = Choice { labels: &modes, chosen, option: ConverterTarget::Mode, stop: ConverterTarget::ModeChoice };
    let bottom = draw_choice(context, scene, (note, note.bottom + NOTE_GAP), &mode, drawn)?;
    if !format.has_width() {
        return Ok(());
    }
    let widths = Width::ALL.map(|width| scene.catalog.fill(BITS, [&width.bits().to_string()]));
    let chosen = Width::ALL.iter().position(|width| *width == format.width).unwrap_or_default();
    let width = Choice { labels: &widths, chosen, option: ConverterTarget::Width, stop: ConverterTarget::WidthChoice };
    draw_choice(context, scene, (note, bottom + CHOICE_GAP), &width, drawn)?;
    Ok(())
}

/// One choice at `top` over `column`'s width; the bottom of its tracks.
fn draw_choice(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (column, top): (LogicalRect, f32),
    choice: &Choice<'_>,
    drawn: &mut Drawn,
) -> Result<f32, RenderError> {
    let labels: Vec<&str> = choice.labels.iter().map(String::as_str).collect();
    let widths: Vec<f32> = labels.iter().map(|label| context.measure_text(label, TextStyle::Body).width).collect();
    let (_, height) = segmented_size(&widths, column.width());
    let bounds = LogicalRect { top, bottom: top + height, ..column };
    let hovered = (0..labels.len()).find(|at| scene.hover == Some((choice.option)(*at)));
    let look = SegmentedLook { labels: &labels, chosen: Some(choice.chosen), hovered, disabled: false };
    let boxes = draw_segmented(context, scene.palette, scene.style, bounds, &look)?;
    for (at, option) in boxes.iter().enumerate() {
        drawn.hits.push((*option, (choice.option)(at)));
    }
    if scene.shows_focus(choice.stop)
        && let Some(option) = boxes.get(choice.chosen)
    {
        draw_focus_ring(context, scene.palette, scene.style, *option, scene.radius())?;
    }
    Ok(bounds.bottom)
}
