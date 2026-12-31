//! How a floating chip lays its words out: wrapped to a few lines beside its
//! buttons, centred on them, and above them when the buttons leave the words
//! too little room. A chip is never wider than `CHIP_WIDEST`, and its height
//! follows its lines. Widths in DIPs, the measuring injected.

// -- Crate Imports --
use super::wrap;

/// The widest a chip grows for its words.
pub(in crate::ui) const CHIP_WIDEST: f32 = 600.0;
/// The most lines its words take; past them the last one is trimmed.
pub(in crate::ui) const CHIP_LINES: usize = 3;
/// One line of its words, and its height with one line.
pub(in crate::ui) const CHIP_TEXT_LINE: f32 = 16.0;
pub(in crate::ui) const CHIP_HEIGHT: f32 = 32.0;
/// The padding at its sides, and the row its buttons take under the words.
const PADDING: f32 = 12.0;
const BUTTON_ROW: f32 = 32.0;
/// Words that wrap beside the buttons keep at least this much room.
const NARROWEST_TEXT: f32 = 200.0;

/// A chip's words laid out.
#[derive(Debug)]
pub(in crate::ui) struct ChipFlow {
    /// Each line with the paragraph it comes from.
    pub(in crate::ui) lines: Vec<(usize, String)>,
    pub(in crate::ui) width: f32,
    pub(in crate::ui) height: f32,
    /// The buttons stand on a row of their own under the words.
    pub(in crate::ui) stacked: bool,
}

impl ChipFlow {
    /// The height of the part the words are centred in.
    fn text_height(&self) -> f32 {
        if self.stacked { self.height - BUTTON_ROW } else { self.height }
    }

    /// The middle of the words on a chip whose top is `top`.
    pub(in crate::ui) fn text_center(&self, top: f32) -> f32 {
        top + self.text_height() / 2.0
    }

    /// The middle of the buttons on a chip whose top is `top`.
    pub(in crate::ui) fn button_center(&self, top: f32) -> f32 {
        if self.stacked { top + self.height - BUTTON_ROW / 2.0 } else { top + self.height / 2.0 }
    }

    /// The top of line `index` on a chip whose top is `top`.
    pub(in crate::ui) fn line_top(&self, top: f32, index: usize) -> f32 {
        self.text_center(top) + (index as f32 - self.lines.len() as f32 / 2.0) * CHIP_TEXT_LINE
    }
}

/// `paragraphs` wrapped to `room`, three lines in all, the last holding what
/// is left over.
fn broken(measure: &dyn Fn(&str) -> f32, paragraphs: &[&str], room: f32) -> Vec<(usize, String)> {
    let mut lines: Vec<(usize, String)> = paragraphs
        .iter()
        .enumerate()
        .flat_map(|(at, text)| wrap(measure, text, room).into_iter().map(move |line| (at, line)))
        .collect();
    if lines.len() > CHIP_LINES {
        let rest = lines.split_off(CHIP_LINES);
        if let Some((_, last)) = lines.last_mut() {
            for (_, line) in rest {
                last.push(' ');
                last.push_str(&line);
            }
        }
    }
    lines
}

/// Lay `paragraphs` out on a chip at most `widest` wide, `lead` standing before
/// the words and `trail` after them: the buttons with their gaps, and the
/// closing padding.
pub(in crate::ui) fn chip_flow(measure: &dyn Fn(&str) -> f32, paragraphs: &[&str], (lead, trail): (f32, f32), widest: f32) -> ChipFlow {
    let beside = widest - lead - trail;
    let whole = |room: f32| paragraphs.iter().map(|text| wrap(measure, text, room).len()).sum::<usize>();
    let buttons = trail > PADDING;
    let count = whole(beside.max(1.0));
    let stacked = buttons && (count > CHIP_LINES || (count > paragraphs.len() && beside < NARROWEST_TEXT));
    let room = if stacked { widest - lead - PADDING } else { beside };
    let lines = broken(measure, paragraphs, room.max(1.0));
    let longest = lines.iter().map(|(_, line)| measure(line).ceil()).fold(0.0, f32::max);
    let words = lead + longest + if stacked { PADDING } else { trail };
    let width = if stacked { words.max(trail + PADDING) } else { words };
    let text = lines.len() as f32 * CHIP_TEXT_LINE + CHIP_TEXT_LINE;
    let height = if stacked { text + BUTTON_ROW } else { text.max(CHIP_HEIGHT) };
    ChipFlow { lines, width: width.ceil().min(widest), height, stacked }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CHIP_HEIGHT, chip_flow};

    /// Ten DIPs a character.
    fn measure(text: &str) -> f32 {
        text.chars().count() as f32 * 10.0
    }

    #[test]
    fn a_short_line_keeps_one_line_beside_its_button() {
        let flow = chip_flow(&measure, &["Kept"], (12.0, 80.0), 600.0);
        assert_eq!((flow.width, flow.height, flow.lines.len(), flow.stacked), (132.0, CHIP_HEIGHT, 1, false));
    }

    #[test]
    fn long_words_wrap_at_the_widest_and_the_chip_grows_down() {
        let words = "word ".repeat(30);
        let flow = chip_flow(&measure, &[words.trim_end()], (12.0, 80.0), 600.0);
        assert_eq!((flow.lines.len(), flow.height, flow.stacked), (3, 64.0, false));
        assert!(flow.width <= 600.0);
        assert_eq!((flow.line_top(8.0, 0), flow.line_top(8.0, 2) + 16.0), (16.0, 64.0));
    }

    #[test]
    fn buttons_go_under_words_they_would_squeeze() {
        let words = "word ".repeat(20);
        let flow = chip_flow(&measure, &[words.trim_end()], (12.0, 300.0), 420.0);
        assert!(flow.stacked && flow.lines.len() == 3, "{flow:?}");
        assert_eq!(flow.height, 3.0 * 16.0 + 16.0 + 32.0);
        assert!(flow.button_center(0.0) > flow.line_top(0.0, 2) + 16.0, "clear of the words");
    }

    #[test]
    fn past_three_lines_the_last_holds_the_rest_for_the_draw_to_trim() {
        let words = "word ".repeat(80);
        let flow = chip_flow(&measure, &[words.trim_end()], (12.0, 12.0), 200.0);
        assert_eq!(flow.lines.len(), 3);
        let said: usize = flow.lines.iter().map(|(_, line)| line.split(' ').count()).sum();
        assert_eq!(said, 80, "nothing dropped before the draw");
    }
}
