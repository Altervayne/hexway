//! How an item's name fits its cell or plate: broken at a space, then after a
//! hyphen; a name that only fits smaller is drawn smaller, down to a size
//! still read; and only then is it cut, never inside a line's word to wrap it.

// -- Crate Imports --
use super::layout::Content;
use crate::render::{Color, Error as RenderError, LogicalPoint, RenderContext, SizedText, TextAlignment, TextStyle};

/// The smallest a name is drawn, one holding a word too long at that, and the
/// step down to them, in DIPs.
const FLOOR: f32 = 10.0;
const WORD_FLOOR: f32 = 9.0;
const STEP: f32 = 0.5;

/// A name's lines and the size they are drawn at.
#[derive(Debug, PartialEq)]
pub(super) struct Fitted {
    pub(super) lines: Vec<String>,
    pub(super) size: f32,
}

/// `name` in at most `most` lines, `width` saying how wide the line at a place
/// is when there are that many. `measure` measures at `full`, the size of its style. When no
/// size shows it all, the last line holds what is left and a word too wide its
/// own, for the drawing to cut.
pub(super) fn fit_name(
    measure: &dyn Fn(&str) -> f32,
    name: &str,
    full: f32,
    most: usize,
    width: &dyn Fn(usize, usize) -> f32,
) -> Fitted {
    let at = |size: f32| move |text: &str| measure(text) * size / full;
    let too_wide = break_name(&at(FLOOR), name, &|place| width(most, place)).1;
    let floor = if too_wide { WORD_FLOOR } else { FLOOR };
    let mut size = full;
    while size >= floor {
        for count in 1..=most {
            let (lines, broke) = break_name(&at(size), name, &|place| width(count, place));
            if !broke && lines.len() <= count {
                return Fitted { lines, size };
            }
        }
        size -= STEP;
    }
    let mut lines = break_name(measure, name, &|place| width(most, place)).0;
    if lines.len() > most {
        let mut rest = name;
        for line in &lines[..most - 1] {
            rest = rest.strip_prefix(line.as_str()).unwrap_or(rest).trim_start();
        }
        lines.truncate(most - 1);
        lines.push(rest.to_owned());
    }
    Fitted { lines, size: full }
}

/// The name's lines in `boxes`: in `style` at its own size, or smaller where
/// the name was fitted so.
pub(super) fn draw_name(
    context: &mut RenderContext<'_>,
    boxes: &Content,
    (style, alignment): (TextStyle, TextAlignment),
    ink: Color,
) -> Result<(), RenderError> {
    let full = if style == TextStyle::Caption { 12.0 } else { 13.0 };
    for (line, bounds) in &boxes.names {
        if boxes.name_size >= full {
            context.draw_text(line, style, *bounds, ink, alignment)?;
            continue;
        }
        let sized = SizedText { text: line, size: boxes.name_size, semibold: false, wrap: None };
        let wide = context.measure_context().sized_extent(sized).width;
        let left = match alignment {
            TextAlignment::Center => (bounds.left + bounds.right - wide) / 2.0,
            _ => bounds.left,
        };
        let top = (bounds.top + bounds.bottom - sized.line_height()) / 2.0;
        context.draw_sized_text(sized, LogicalPoint { x: left, y: top }, ink)?;
    }
    Ok(())
}

/// `name` in lines no wider than `width` has for their places, and whether a
/// word, having no hyphen to break at, stands on a line too narrow for it.
fn break_name(measure: &dyn Fn(&str) -> f32, name: &str, width: &dyn Fn(usize) -> f32) -> (Vec<String>, bool) {
    let mut lines: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut too_wide = false;
    for word in name.split(' ') {
        for (place, piece) in word.split_inclusive('-').enumerate() {
            let space = if current.is_empty() || place > 0 { "" } else { " " };
            let joined = format!("{current}{space}{piece}");
            if measure(&joined) <= width(lines.len()) {
                current = joined;
                continue;
            }
            if !current.is_empty() {
                lines.push(std::mem::take(&mut current));
            }
            too_wide |= measure(piece) > width(lines.len());
            current = piece.to_owned();
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push(current);
    }
    (lines, too_wide)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{FLOOR, fit_name};

    /// Ten DIPs a character at size 10.
    fn fitted(name: &str, width: f32, most: usize) -> (Vec<String>, f32) {
        let measure = |text: &str| text.chars().count() as f32 * 12.0;
        let fitted = fit_name(&measure, name, 12.0, most, &|_, _| width);
        (fitted.lines, fitted.size)
    }

    #[test]
    fn a_name_breaks_at_a_space_then_after_a_hyphen() {
        assert_eq!(fitted("Presse-papiers", 100.0, 2), (vec!["Presse-".to_owned(), "papiers".to_owned()], 12.0));
        assert_eq!(fitted("Capture window", 100.0, 2), (vec!["Capture".to_owned(), "window".to_owned()], 12.0));
    }

    #[test]
    fn a_word_too_long_is_drawn_smaller_before_it_is_broken() {
        let (lines, size) = fitted("Calculatrice", 130.0, 2);
        assert_eq!(lines, ["Calculatrice"]);
        assert!((FLOOR..12.0).contains(&size), "{size}");
        assert_eq!(fitted("Calculatrice", 60.0, 2), (vec!["Calculatrice".to_owned()], 12.0), "cut, never broken");
        assert_eq!(fitted("Calculatrice", 110.0, 2).1, 9.0, "a little under the floor for one word");
        assert_eq!(fitted("Restart the local database", 100.0, 2).1, 12.0, "cut either way, at its own size");
    }
}
