//! A label's text and its hairline inside its cells, in the page header's
//! grammar: Label-style lines, the last one's box 18 above the label's foot
//! so it binds to the tiles below, and the corridor hairline at that line's
//! middle beside the text. One row holds one line; taller labels wrap across
//! their width and end the last line they hold in a trim mark. Centred text
//! has a hairline each side, right-aligned text one before it, and either is
//! left out when under 16 DIP remain. A label with no text is a divider: the
//! hairline across its width. Offsets are from the label's top-left.

// -- Crate Imports --
use crate::config::LabelAlign;
use crate::ui::controls::wrap;
use crate::ui::copy::fit_value;

/// A line's height in the Label style.
pub(super) const LINE: f32 = 14.0;
/// The last line's top above the label's foot, and the hairline's.
const LAST_LINE_UP: f32 = 18.0;
const HAIRLINE_UP: f32 = 11.0;
/// The room kept between the text and a hairline.
const GAP: f32 = 8.0;
/// A hairline shorter than this is left out.
const SHORTEST: f32 = 16.0;

/// One line of a label: its words, where it starts, its top, and its width
/// with the prefix the first line carries.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LabelLine {
    pub(super) text: String,
    pub(super) prefix: bool,
    pub(super) x: f32,
    pub(super) y: f32,
    pub(super) width: f32,
}

/// Where a label's parts go.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct LabelLayout {
    pub(super) lines: Vec<LabelLine>,
    /// Each hairline's start and width.
    pub(super) hairlines: Vec<(f32, f32)>,
    /// The hairlines' top.
    pub(super) hairline_y: f32,
}

/// The layout of `text` in a label `width` by `height`, its first line led
/// by a prefix `prefix_width` wide, each piece measured by `measure`.
pub(super) fn label_layout(
    text: &str,
    align: LabelAlign,
    (width, height): (f32, f32),
    prefix_width: f32,
    measure: &dyn Fn(&str) -> f32,
) -> LabelLayout {
    let room = (width - prefix_width).max(0.0);
    let most = if height <= 40.0 {
        1
    } else {
        (((height - 8.0) / LINE).floor() as usize).max(1)
    };
    let fitted = |line: &str| fit_value(line, room, |value| value.to_owned(), measure);
    let mut lines: Vec<String> = match text.is_empty() {
        true => Vec::new(),
        false => wrap(measure, text, room),
    };
    if lines.len() > most {
        let rest = lines[most - 1..].join(" ");
        lines.truncate(most - 1);
        lines.push(rest);
    }
    let count = lines.len();
    let last_top = height - LAST_LINE_UP;
    let placed: Vec<LabelLine> = lines
        .iter()
        .enumerate()
        .map(|(index, line)| {
            let text = fitted(line);
            let lead = if index == 0 { prefix_width } else { 0.0 };
            let line_width = measure(&text).min(room) + lead;
            let x = match align {
                LabelAlign::Left => 0.0,
                LabelAlign::Center => ((width - line_width) / 2.0).round(),
                LabelAlign::Right => (width - line_width).round(),
            };
            LabelLine {
                text,
                prefix: index == 0,
                x,
                y: last_top - (count - 1 - index) as f32 * LINE,
                width: line_width,
            }
        })
        .collect();
    let hairlines = match placed.last() {
        None => vec![(0.0, width)],
        Some(last) => {
            let before = last.x - GAP;
            let after = last.x + last.width + GAP;
            let mut hairlines = Vec::new();
            if align != LabelAlign::Left && before >= SHORTEST {
                hairlines.push((0.0, before));
            }
            if align != LabelAlign::Right && width - after >= SHORTEST {
                hairlines.push((after, width - after));
            }
            hairlines
        }
    };
    LabelLayout {
        lines: placed,
        hairlines,
        hairline_y: height - HAIRLINE_UP,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::label_layout;
    use crate::config::LabelAlign;

    fn measure(text: &str) -> f32 {
        text.chars().count() as f32 * 7.0
    }

    #[test]
    fn a_one_row_label_binds_its_line_low_with_the_hairline_after_it() {
        let layout = label_layout("Work", LabelAlign::Left, (184.0, 40.0), 0.0, &measure);
        assert_eq!(layout.lines.len(), 1);
        assert_eq!((layout.lines[0].x, layout.lines[0].y), (0.0, 22.0));
        assert_eq!(layout.hairline_y, 29.0);
        assert_eq!(layout.hairlines, [(36.0, 148.0)]);
    }

    #[test]
    fn an_empty_label_is_a_divider_across_its_width() {
        let layout = label_layout("", LabelAlign::Center, (280.0, 40.0), 0.0, &measure);
        assert!(layout.lines.is_empty());
        assert_eq!(layout.hairlines, [(0.0, 280.0)]);
    }

    #[test]
    fn centred_text_has_a_hairline_each_side_and_right_text_one_before() {
        let centred = label_layout("Games", LabelAlign::Center, (568.0, 40.0), 0.0, &measure);
        assert_eq!(centred.hairlines.len(), 2);
        let right = label_layout("Games", LabelAlign::Right, (568.0, 40.0), 0.0, &measure);
        assert_eq!(right.hairlines.len(), 1);
        assert_eq!(right.hairlines[0].0, 0.0);
        assert_eq!(right.lines[0].x + right.lines[0].width, 568.0);
    }

    #[test]
    fn one_row_holds_one_line_trimmed_and_two_rows_wrap() {
        let long = "Everything I open every single morning";
        let one = label_layout(long, LabelAlign::Left, (136.0, 40.0), 0.0, &measure);
        assert_eq!(one.lines.len(), 1);
        assert!(one.lines[0].width <= 136.0);
        assert!(one.hairlines.is_empty(), "no room left for a hairline");
        let two = label_layout(long, LabelAlign::Left, (184.0, 88.0), 0.0, &measure);
        assert!(two.lines.len() > 1);
        assert_eq!(two.lines.last().map(|line| line.y), Some(70.0));
        assert_eq!(two.lines[0].y + 14.0 * (two.lines.len() - 1) as f32, 70.0);
    }

    #[test]
    fn the_console_prefix_leads_the_first_line_only() {
        let layout = label_layout("WORK TOOLS", LabelAlign::Left, (184.0, 88.0), 21.0, &measure);
        assert!(layout.lines[0].prefix);
        assert_eq!(layout.lines[0].width, 21.0 + 70.0);
    }
}
