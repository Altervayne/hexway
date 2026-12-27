//! An update's notes, laid out and drawn: headings, bullets, and bullets under
//! a bullet further in, plain text. Nothing in them is read as code or as a
//! link.

// -- Crate Imports --
use super::card::draw_dot;
use crate::config::{BarStyle, NoteLine, note_lines};
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, LogicalPoint, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::controls::wrap;
use crate::ui::copy::console_upper;

/// A line's height, the space over a heading and over the first one, under a
/// heading and under a bullet, a bullet's indent, the widest a bullet runs.
const LINE: f32 = 20.0;
const OVER_HEADING: f32 = 20.0;
const OVER_FIRST: f32 = 14.0;
const UNDER: f32 = 8.0;
const INDENT: f32 = 16.0;
const WIDEST: f32 = 480.0;

/// One line as laid out, its top from the notes' own.
#[derive(Clone, Debug, PartialEq)]
struct Laid {
    top: f32,
    text: String,
    kind: LineKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LineKind {
    Heading,
    /// A bullet's first line carries its dot; `depth` is 0 under no other.
    Bullet { first: bool, depth: usize },
}

/// The notes laid out in a width.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::ui) struct LaidNotes {
    lines: Vec<Laid>,
    pub(in crate::ui) height: f32,
}

/// Lay `notes` out in `width`, `measure` sizing a text.
pub(in crate::ui) fn lay_notes(
    notes: &str,
    width: f32,
    style: BarStyle,
    measure: &dyn Fn(&str, TextStyle) -> f32,
) -> LaidNotes {
    let mut laid = LaidNotes::default();
    let mut top = 0.0;
    for line in note_lines(notes) {
        let (text, text_style, room) = match line {
            NoteLine::Bullet { depth, text } => (text.to_owned(), TextStyle::Body, width.min(WIDEST) - text_left(depth)),
            NoteLine::Heading(text) => {
                top += if laid.lines.is_empty() { OVER_FIRST } else { OVER_HEADING - UNDER };
                let text = if style == BarStyle::Console { console_upper(text) } else { text.to_owned() };
                (text, heading_style(style), width)
            }
        };
        for (index, text) in wrap(&|text| measure(text, text_style), &text, room).into_iter().enumerate() {
            let kind = match line {
                NoteLine::Bullet { depth, .. } => LineKind::Bullet { first: index == 0, depth },
                NoteLine::Heading(_) => LineKind::Heading,
            };
            laid.lines.push(Laid { top, text, kind });
            top += LINE;
        }
        top += UNDER;
    }
    laid.height = top;
    laid
}

/// Where the text of a bullet at `depth` starts.
fn text_left(depth: usize) -> f32 {
    INDENT * (depth + 1) as f32
}

fn heading_style(style: BarStyle) -> TextStyle {
    match style {
        BarStyle::Premium => TextStyle::BodyStrong,
        BarStyle::Console => TextStyle::Label,
    }
}

/// Draw the lines of `laid` that show in `clip`, the first at `origin`.
pub(in crate::ui) fn draw_notes(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    laid: &LaidNotes,
    origin: LogicalPoint,
    clip: LogicalRect,
) -> Result<(), RenderError> {
    for line in &laid.lines {
        let top = origin.y + line.top;
        if top + LINE < clip.top || top > clip.bottom {
            continue;
        }
        let across = |left: f32| LogicalRect { left, top, right: clip.right, bottom: top + LINE };
        match line.kind {
            LineKind::Heading => {
                context.draw_text(&line.text, heading_style(style), across(origin.x), palette.text_primary, TextAlignment::Leading)?;
            }
            LineKind::Bullet { first, depth } => {
                let left = origin.x + text_left(depth);
                if first {
                    draw_dot(context, (palette, style), LogicalPoint { x: left - INDENT + 2.0, y: top + 8.0 })?;
                }
                context.draw_text(&line.text, TextStyle::Body, across(left), palette.text_primary, TextAlignment::Leading)?;
            }
        }
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Laid, LineKind, lay_notes};
    use crate::config::BarStyle;
    use crate::render::TextStyle;

    /// Every character 10 wide.
    fn measure(text: &str, _style: TextStyle) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    #[test]
    fn headings_and_bullets_stand_apart_and_a_long_bullet_wraps() {
        let laid = lay_notes("New\n- one two three\n\nFixed\n- <b>four</b>", 116.0, BarStyle::Premium, &measure);
        let line = |top, text: &str, kind| Laid { top, text: text.to_owned(), kind };
        let (first, more) = (LineKind::Bullet { first: true, depth: 0 }, LineKind::Bullet { first: false, depth: 0 });
        let expected = [
            line(14.0, "New", LineKind::Heading),
            line(42.0, "one two", first),
            line(62.0, "three", more),
            line(102.0, "Fixed", LineKind::Heading),
            line(130.0, "<b>four</b", first),
            line(150.0, ">", more),
        ];
        assert_eq!(laid.lines, expected, "marks in the text are text");
        assert_eq!(laid.height, 178.0);
    }

    #[test]
    fn a_bullet_under_a_bullet_stands_further_in_and_wraps_sooner() {
        let laid = lay_notes("- one two\n  - one two\n    - six", 96.0, BarStyle::Premium, &measure);
        let expected = [("one two", true, 0), ("one", true, 1), ("two", false, 1), ("six", true, 2)];
        let lines: Vec<_> = laid.lines.iter().map(|line| (line.text.as_str(), line.kind)).collect();
        assert_eq!(lines, expected.map(|(text, first, depth)| (text, LineKind::Bullet { first, depth })));
    }

    #[test]
    fn the_console_writes_headings_in_capitals_and_notes_can_be_empty() {
        assert_eq!(lay_notes("New", 200.0, BarStyle::Console, &measure).lines[0].text, "NEW");
        assert_eq!(lay_notes("\n \n", 200.0, BarStyle::Premium, &measure).height, 0.0);
    }
}
