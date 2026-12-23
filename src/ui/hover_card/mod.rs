//! The hover card: one small panel every tip on the bar shares, shown by a
//! never-activated, click-through window, and drawn the same way in Start's
//! own layer for Start's tips. A tip is lines of `Caption`, its first line in
//! the primary text colour, wrapped pieces of it included; a card has a title
//! in `BodyStrong` over its lines. Both are measured with the real fonts, as
//! wide as their words and as tall (a tip never narrower than tall), up to 320
//! DIP (a card at least 160), wrapped at their widest and held to four lines,
//! the last ending in an ellipsis when more would follow. Other apps' words
//! arrive as `ShownText` and show as written.

// Submodules.
mod chord_tip;
mod content;
mod draw;
#[cfg(test)]
mod shell_budget_tests;

pub use chord_tip::{ChordTipPainter, with_chord_row};
pub use content::{bell_card, clock_card, cluster_card, indicator_card};
pub use draw::{HoverCardPainter, paint_card_at};

// -- Crate Imports --
use super::controls::wrap;
use super::status::IndicatorKind;
use crate::render::{LogicalSize, TextStyle};

/// The margin around the panel the shadow draws in.
pub const CARD_MARGIN: f32 = 8.0;
/// The panel's widths and its lines.
const NARROWEST_CARD: f32 = 160.0;
const WIDEST: f32 = 320.0;
const MOST_LINES: usize = 4;
const LINE_HEIGHT: f32 = 16.0;
const TITLE_HEIGHT: f32 = 20.0;
/// Padding across and above and below: a tip's, then a card's.
const TIP_PADDING: (f32, f32) = (8.0, 6.0);
const CARD_PADDING: (f32, f32) = (12.0, 10.0);

/// What a card belongs to on the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardTarget {
    Clock,
    QuickSettings,
    Bell,
    /// The History element: its name.
    History,
    /// An action icon of a row of the open History panel: its words.
    HistoryAction(crate::ui::status::RowAct),
    Indicator(IndicatorKind),
    /// The tray's chevron.
    TrayChevron,
    /// A tray icon, by its id.
    TrayIcon(u64),
    /// A pinned app with no window, by its button's key, where the bar
    /// draws no titles: its name.
    PinnedApp(u64),
    /// A toolbar button under a window's preview, by the window and the
    /// button's id: the app's words for it.
    ThumbButton { window: u64, id: u32 },
    /// The red dot while a recording runs: its click stops it.
    RecordingDot,
    /// A top bar's run or watch chip: what it says in full.
    BarChip(crate::ui::widgets::BarChipKind),
    /// The docked bar's Show desktop sliver: its name.
    ShowDesktop,
}

/// What a card says: a title for a Hexway card, none for a tip.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CardContent {
    pub title: Option<String>,
    pub lines: Vec<String>,
}

/// A card measured and wrapped: its panel's size and the lines it draws.
#[derive(Clone, Debug, PartialEq)]
pub struct HoverCardLayout {
    pub size: LogicalSize,
    pub title: Option<String>,
    pub lines: Vec<String>,
    /// How many of the lines the first line wrapped into: one text, so a tip
    /// draws each in the primary colour.
    pub first_pieces: usize,
}

impl CardContent {
    /// Lay the card out with `measure`, no narrower than `at_least`: a card
    /// whose words change while it shows may grow, never shrink.
    pub fn layout(&self, measure: &dyn Fn(&str, TextStyle) -> f32, at_least: f32) -> HoverCardLayout {
        let (padding_across, padding_down) = if self.title.is_some() { CARD_PADDING } else { TIP_PADDING };
        let room = WIDEST - padding_across * 2.0;
        let caption = |text: &str| measure(text, TextStyle::Caption);
        let mut lines: Vec<String> = Vec::new();
        let mut cut = false;
        let mut first_pieces = 0;
        for (index, line) in self.lines.iter().enumerate() {
            for piece in wrap(&caption, line, room) {
                first_pieces += usize::from(index == 0 && lines.len() < MOST_LINES);
                if lines.len() == MOST_LINES {
                    cut = true;
                    break;
                }
                lines.push(piece);
            }
        }
        if cut {
            if let Some(last) = lines.last_mut() {
                *last = ellipsized(last, &caption, room);
            }
        }
        let title_width = self.title.as_deref().map_or(0.0, |title| measure(title, TextStyle::BodyStrong));
        let widest = lines.iter().map(|line| caption(line)).fold(title_width, f32::max);
        let title_height = if self.title.is_some() { TITLE_HEIGHT } else { 0.0 };
        let height = title_height + lines.len() as f32 * LINE_HEIGHT + padding_down * 2.0;
        // A card has a floor; a tip has none but its height, so it is never narrower than tall.
        let narrowest = if self.title.is_some() { NARROWEST_CARD } else { height };
        let width = (widest.ceil() + padding_across * 2.0).clamp(narrowest, WIDEST).max(at_least.min(WIDEST));
        HoverCardLayout {
            size: LogicalSize { width, height },
            title: self.title.clone(),
            lines,
            first_pieces,
        }
    }
}

/// `line` ending in an ellipsis, trimmed until it fits `room`.
fn ellipsized(line: &str, measure: &dyn Fn(&str) -> f32, room: f32) -> String {
    let mut kept: Vec<char> = line.chars().collect();
    loop {
        let text: String = kept.iter().collect::<String>().trim_end().to_owned() + "...";
        if measure(&text) <= room || kept.is_empty() {
            return text;
        }
        kept.pop();
    }
}

impl HoverCardLayout {
    /// The window's size: the panel and its shadow's margin.
    pub fn window_size(&self) -> LogicalSize {
        LogicalSize {
            width: self.size.width + CARD_MARGIN * 2.0,
            height: self.size.height + CARD_MARGIN * 2.0,
        }
    }

    /// The padding across and above the first line.
    fn padding(&self) -> (f32, f32) {
        if self.title.is_some() { CARD_PADDING } else { TIP_PADDING }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CardContent, MOST_LINES};
    use crate::render::TextStyle;

    /// Six DIP a character, whatever the style.
    fn measure(text: &str, _style: TextStyle) -> f32 {
        text.chars().count() as f32 * 6.0
    }

    #[test]
    fn a_tip_hugs_its_words_and_is_never_narrower_than_tall() {
        let tip = CardContent { title: None, lines: vec!["Hi".to_owned()] }.layout(&measure, 0.0);
        assert_eq!((tip.size.width, tip.size.height), (28.0, 28.0), "12 of words and 8 each side, held to square");
        let word = CardContent { title: None, lines: vec!["Mail".to_owned()] }.layout(&measure, 0.0);
        assert_eq!(word.size.width, 40.0, "24 of words and 8 each side, no extra on the right");
        let wider = CardContent { title: None, lines: vec!["x".repeat(20)] }.layout(&measure, 0.0);
        assert_eq!(wider.size.width, 136.0, "120 of words and 8 each side");
    }

    #[test]
    fn a_card_is_at_least_a_hundred_and_sixty_wide_with_its_title() {
        let card = CardContent { title: Some("Wed".to_owned()), lines: vec!["Week 41".to_owned()] }.layout(&measure, 0.0);
        assert_eq!(card.size.width, 160.0);
        assert_eq!(card.size.height, 20.0 + 16.0 + 20.0);
    }

    #[test]
    fn long_words_wrap_at_three_hundred_and_twenty_and_stop_at_four_lines() {
        let long = vec!["word ".repeat(80)];
        let card = CardContent { title: None, lines: long }.layout(&measure, 0.0);
        assert!(card.size.width > 300.0 && card.size.width <= 320.0, "{}", card.size.width);
        assert_eq!(card.lines.len(), MOST_LINES);
        assert!(card.lines[3].ends_with("..."), "{:?}", card.lines[3]);
        for line in &card.lines {
            assert!(measure(line, TextStyle::Caption) <= 304.0, "{line}");
        }
        let exact = CardContent { title: None, lines: vec!["a".to_owned(); 4] }.layout(&measure, 0.0);
        assert!(exact.lines.iter().all(|line| !line.ends_with("...")), "four lines need no ellipsis");
    }

    #[test]
    fn a_wrapped_first_line_stays_one_text_and_the_next_lines_do_not_join_it() {
        let name = "Night shift on the corridor deck, sector seven, relay station B2".to_owned();
        let tip = CardContent { title: None, lines: vec![name] }.layout(&measure, 0.0);
        assert_eq!((tip.lines.len(), tip.first_pieces), (2, 2));
        let two = CardContent { title: None, lines: vec!["One".to_owned(), "Two".to_owned()] }.layout(&measure, 0.0);
        assert_eq!(two.first_pieces, 1);
    }

    #[test]
    fn a_card_that_shows_never_shrinks() {
        let short = CardContent { title: None, lines: vec!["9%".to_owned()] };
        assert_eq!(short.layout(&measure, 140.0).size.width, 140.0);
        assert_eq!(short.layout(&measure, 900.0).size.width, 320.0, "never past the widest");
    }
}
