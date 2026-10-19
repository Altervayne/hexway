//! A choice drawn as lines, one per option, each with its round mark: what
//! a segmented control would hold when its options run long, so the list
//! grows by lines however long the words run, and an option too long for its
//! line wraps onto more rather than being cut. A line may carry a quieter
//! word after its own, such as the language Windows gives.

// -- Crate Imports --
use super::SettingsView;
use super::control_size::LINE_ROW;
use super::rows::RowId;
use super::target::Target;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle,
};
use crate::ui::controls::draw_focus_ring;
use crate::ui::controls::wrap;

/// Where an option's words begin, from its line's left: past the round mark.
const TEXT_LEFT: f32 = 36.0;
/// The room kept at a line's right end.
const TEXT_RIGHT: f32 = 8.0;
/// A wrapped option's text line, and the padding above and below its lines.
const TEXT_LINE: f32 = 20.0;
const WRAP_PADDING: f32 = 8.0;

/// The lines `name` takes on an option line `width` wide.
pub(in crate::ui) fn option_lines(
    measure: &dyn Fn(&str) -> f32,
    name: &str,
    width: f32,
) -> Vec<String> {
    let lines = wrap(measure, name, (width - TEXT_LEFT - TEXT_RIGHT).max(40.0));
    if lines.is_empty() {
        vec![String::new()]
    } else {
        lines
    }
}

/// The height of an option line holding `lines` lines of words.
pub(in crate::ui) fn option_height(lines: usize) -> f32 {
    if lines <= 1 {
        LINE_ROW
    } else {
        lines as f32 * TEXT_LINE + WRAP_PADDING * 2.0
    }
}

/// One option's words: its own, and a quieter one after them; and whether
/// it is off, shown dimmed and taking no click.
pub(in crate::ui) struct RadioLine<'a> {
    pub(in crate::ui) name: &'a str,
    pub(in crate::ui) after: Option<&'a str>,
    pub(in crate::ui) off: bool,
}

impl SettingsView {
    /// `lines` in `bounds`, one per option of `row`, `chosen` marked.
    pub(in crate::ui) fn draw_radio_lines(
        &mut self,
        context: &mut RenderContext<'_>,
        palette: &Palette,
        bounds: LogicalRect,
        (row, lines): (RowId, &[RadioLine<'_>]),
        chosen: Option<usize>,
        disabled: bool,
    ) -> Result<(), RenderError> {
        let mut top = bounds.top;
        let all_off = disabled;
        for (index, words) in lines.iter().enumerate() {
            let disabled = all_off || words.off;
            // A word after the name keeps its line whole; a name alone wraps.
            let name_lines = match words.after {
                Some(_) => vec![words.name.to_owned()],
                None => {
                    let measure = |text: &str| context.measure_text(text, TextStyle::Body).width;
                    option_lines(&measure, words.name, bounds.width())
                }
            };
            let height = option_height(name_lines.len());
            let line = LogicalRect {
                top,
                bottom: top + height,
                ..bounds
            };
            top += height;
            let target = Target::Segment(row, index);
            if self.hover == Some(target) && !disabled {
                context.fill_shape(&self.plate(line, 6.0), Fill::Solid(palette.plate_hover))?;
            }
            let center = if name_lines.len() > 1 {
                line.top + WRAP_PADDING + TEXT_LINE / 2.0
            } else {
                (line.top + line.bottom) / 2.0
            };
            let ring = LogicalRect {
                left: line.left + 8.0,
                top: center - 8.0,
                right: line.left + 24.0,
                bottom: center + 8.0,
            };
            let on = chosen == Some(index);
            let ink = if disabled {
                palette.text_disabled
            } else if on {
                palette.accent
            } else {
                palette.text_secondary
            };
            let circle = |bounds: LogicalRect| Shape::RoundedRect {
                bounds,
                radius: bounds.width() / 2.0,
            };
            context.outline_shape(&circle(ring), ink)?;
            if on {
                let dot = LogicalRect {
                    left: ring.left + 4.0,
                    top: ring.top + 4.0,
                    right: ring.right - 4.0,
                    bottom: ring.bottom - 4.0,
                };
                context.fill_shape(&circle(dot), Fill::Solid(ink))?;
            }
            let text_ink = if disabled {
                palette.text_disabled
            } else {
                palette.text_primary
            };
            let label = LogicalRect {
                left: line.left + TEXT_LEFT,
                ..line
            };
            if name_lines.len() > 1 {
                for (row, text) in name_lines.iter().enumerate() {
                    let text_top = line.top + WRAP_PADDING + row as f32 * TEXT_LINE;
                    let text_box = LogicalRect {
                        top: text_top,
                        bottom: text_top + TEXT_LINE,
                        ..label
                    };
                    context.draw_text(
                        text,
                        TextStyle::Body,
                        text_box,
                        text_ink,
                        TextAlignment::Leading,
                    )?;
                }
            } else {
                context.draw_text(
                    words.name,
                    TextStyle::Body,
                    label,
                    text_ink,
                    TextAlignment::Leading,
                )?;
            }
            if let Some(after) = words.after {
                let width = context
                    .measure_text(words.name, TextStyle::Body)
                    .width
                    .ceil();
                let after_box = LogicalRect {
                    left: label.left + width + 8.0,
                    ..label
                };
                context.draw_text(
                    after,
                    TextStyle::Body,
                    after_box,
                    palette.text_tertiary,
                    TextAlignment::Leading,
                )?;
            }
            if self.shows_focus(target) {
                draw_focus_ring(context, palette, self.style, line, 6.0)?;
            }
            if !disabled {
                self.hits.push((line, target));
            }
        }
        Ok(())
    }
}
