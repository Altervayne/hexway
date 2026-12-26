//! A list surface's words fitted to the language they are in: a menu as wide
//! as its widest row or note line, between 240 and 336 DIPs; a disabled row's note and a
//! confirm's question wrapped to whole lines, the row growing by each line, so
//! the consequence a question exists to say is never cut; and the confirm's
//! two buttons measured, side by side, or one over the other when the menu
//! has no room for both. Fitted when the surface is placed, with the real fonts.

// -- Crate Imports --
use super::flyout::WindowFlyout;
use super::flyout_kind::FlyoutKind;
use super::preview_mode::tip_width;
use super::rows::{FlyoutRow, PADDING};
use crate::config::BarStyle;
use crate::locale::TextKey;
use crate::render::{LogicalRect, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{Phrase, console_upper, fit_value};

/// The placeholder of a question that names what it acts on, and trims first.
const NAME: &str = "name";

/// A menu's width bounds, and the step it rounds up to.
const MENU_NARROWEST: f32 = 240.0;
pub(super) const MENU_WIDEST: f32 = 336.0;
const MENU_STEP: f32 = 4.0;
/// A menu row's label inset, and the room after it.
pub(super) const LABEL_INSET: f32 = 12.0;
/// A label's inset after the icon column of a menu carrying a jump list, or
/// of a window's own menu:
/// a 16 DIP icon 8 in, then the label.
const ICON_COLUMN_INSET: f32 = 36.0;
pub(super) const LABEL_END: f32 = 8.0;
/// What a row that opens a list of its own adds for its chevron.
pub(super) const OPENS_ROOM: f32 = 24.0;
/// A wrapped line, and the most lines a note and a question take.
const LINE: f32 = 16.0;
pub(super) const NOTE_LINES: usize = 2;
pub(super) const QUESTION_LINES: usize = 3;
/// A confirm button's padding on each side, its height, and the gaps.
const BUTTON_PADDING: f32 = 8.0;
const BUTTON_HEIGHT: f32 = 28.0;
const BUTTON_GAP: f32 = 8.0;

const CLOSE_ALL: TextKey = TextKey::new("window_menu.close_all_button");
const CANCEL: TextKey = TextKey::new("common.cancel");

/// The fitted words of a surface's rows.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct FittedText {
    /// A menu's width; zero until fitted, or for a surface of fixed width.
    pub(super) width: f32,
    /// Each row's wrapped note and confirm question, by row index.
    pub(super) notes: Vec<Vec<String>>,
    pub(super) questions: Vec<Vec<String>>,
    /// The confirm's buttons: their words and widths, and whether they stack.
    pub(super) accept: (String, f32),
    pub(super) cancel: (String, f32),
    pub(super) stacked: bool,
}

impl FittedText {
    /// What row `index` adds to its height for its wrapped lines, and for
    /// stacked buttons while it confirms.
    pub(super) fn extra_height(&self, index: usize, confirming: bool) -> f32 {
        let lines = |all: &[Vec<String>]| all.get(index).map_or(0, Vec::len);
        let note = lines(&self.notes).saturating_sub(1) as f32 * LINE;
        let question = if confirming {
            let stacked = if self.stacked {
                BUTTON_HEIGHT + BUTTON_GAP
            } else {
                0.0
            };
            lines(&self.questions).saturating_sub(1) as f32 * LINE + stacked
        } else {
            0.0
        };
        note + question
    }

    /// The confirm's buttons in a confirming row, from `buttons_top` down.
    pub(super) fn buttons(&self, row: LogicalRect, buttons_top: f32) -> (LogicalRect, LogicalRect) {
        let accept = LogicalRect {
            left: row.left + BUTTON_PADDING,
            top: buttons_top,
            right: row.left + BUTTON_PADDING + self.accept.1,
            bottom: buttons_top + BUTTON_HEIGHT,
        };
        let cancel = if self.stacked {
            let top = accept.bottom + BUTTON_GAP;
            LogicalRect {
                left: accept.left,
                top,
                right: accept.left + self.cancel.1,
                bottom: top + BUTTON_HEIGHT,
            }
        } else {
            LogicalRect {
                left: accept.right + BUTTON_GAP,
                right: accept.right + BUTTON_GAP + self.cancel.1,
                ..accept
            }
        };
        (accept, cancel)
    }
}

impl WindowFlyout {
    /// A confirming row's accept and cancel buttons, under its question's
    /// lines.
    pub(super) fn confirm_buttons(
        &self,
        index: usize,
        row: LogicalRect,
    ) -> (LogicalRect, LogicalRect) {
        let lines = self.question_lines(index).len().max(1);
        let top = row.top + super::rows::ROW + (lines - 1) as f32 * LINE + 6.0;
        self.fitted.buttons(row, top)
    }

    /// Row `index`'s confirm question, in its wrapped lines.
    pub(super) fn question_lines(&self, index: usize) -> &[String] {
        self.fitted.questions.get(index).map_or(&[], Vec::as_slice)
    }

    /// Row `index`'s note, in its wrapped lines.
    pub(super) fn note_lines(&self, index: usize) -> &[String] {
        self.fitted.notes.get(index).map_or(&[], Vec::as_slice)
    }

    /// Where a row's label starts, from the row's left.
    pub(super) fn label_inset(&self) -> f32 {
        if self.jump_rows || self.kind == FlyoutKind::AppMenu { ICON_COLUMN_INSET } else { LABEL_INSET }
    }

    /// Fit the rows' words with `measure`, before the surface is sized.
    pub fn fit_text(&mut self, measure: &dyn Fn(&str, TextStyle) -> f32) {
        let catalog = self.catalog;
        let inset = self.label_inset();
        let button = |key: TextKey| {
            let text = catalog.text(key).to_owned();
            let width = (measure(&text, TextStyle::Caption) + BUTTON_PADDING * 2.0).ceil();
            (text, width)
        };
        // The accept button names what the confirming row does.
        let confirming = self.confirm.as_ref().and_then(|confirm| match self.rows.get(confirm.row) {
            Some(FlyoutRow::Action { action, .. }) => action.accept_word(),
            _ => None,
        });
        let (accept, cancel) = (button(confirming.unwrap_or(CLOSE_ALL)), button(CANCEL));
        let width = match self.kind {
            kind if kind.fits_words() => {
                let widest = self
                    .rows
                    .iter()
                    .filter_map(|row| match row {
                        FlyoutRow::Action { label, action, .. } => {
                            let opens = if action.opens_submenu() { OPENS_ROOM } else { 0.0 };
                            Some(measure(label, TextStyle::Body) + opens + self.shortcut_room(*action, measure) + self.line_room(*action, measure))
                        }
                        FlyoutRow::Note { text } => Some(measure(text, TextStyle::Caption)),
                        FlyoutRow::JumpHeader { name, .. } => Some(measure(name, TextStyle::Body)),
                        FlyoutRow::Category { text } => Some(match self.style {
                            BarStyle::Console => measure(&console_upper(text), TextStyle::Label),
                            _ => measure(text, TextStyle::CaptionStrong),
                        }),
                        _ => None,
                    })
                    .fold(0.0, f32::max);
                let wanted = PADDING * 2.0 + inset + widest + LABEL_END;
                ((wanted / MENU_STEP).ceil() * MENU_STEP).clamp(MENU_NARROWEST, MENU_WIDEST)
            }
            _ => self.kind.width(),
        };
        let caption = |text: &str| measure(text, TextStyle::Caption);
        let room = |width: f32| width - PADDING * 2.0 - inset - LABEL_END;
        // A menu grows, up to its widest, until each question and note fits
        // its lines.
        let questions: Vec<Option<(&Phrase, String)>> = self
            .rows
            .iter()
            .map(|row| match row {
                FlyoutRow::Action {
                    confirm: Some(question),
                    ..
                } => Some((question, question.render(catalog))),
                _ => None,
            })
            .collect();
        let fits = |width: f32| {
            self.rows.iter().zip(&questions).all(|(row, question)| {
                let within =
                    |text: &str, most: usize| wrap(&caption, text, room(width)).len() <= most;
                let note = match row {
                    FlyoutRow::Action {
                        note: Some(note), ..
                    } => within(note, NOTE_LINES),
                    _ => true,
                };
                note && question
                    .as_ref()
                    .is_none_or(|(_, text)| within(text, QUESTION_LINES))
            })
        };
        let mut width = width;
        if self.kind.fits_words() {
            while width < MENU_WIDEST && !fits(width) {
                width += MENU_STEP;
            }
        }
        let text_width = room(width);
        let wrapped = |text: &str, most: usize| {
            let mut lines = wrap(&caption, text, text_width);
            lines.truncate(most);
            lines
        };
        let pair = BUTTON_PADDING + accept.1 + BUTTON_GAP + cancel.1 + BUTTON_PADDING;
        // A tip is as wide as its measured name, the same room each side; a
        // failed measure (zero) leaves the width to the character estimate.
        let tip = match (self.kind, self.rows.first()) {
            (FlyoutKind::Tip, Some(FlyoutRow::Tip { text })) => Some(caption(text)).filter(|&measured| measured > 0.0).map(tip_width),
            _ => None,
        };
        self.fitted = FittedText {
            width: if self.kind.fits_words() {
                width
            } else {
                tip.unwrap_or(0.0)
            },
            notes: self
                .rows
                .iter()
                .map(|row| match row {
                    FlyoutRow::Action {
                        note: Some(note), ..
                    } => wrapped(note, NOTE_LINES),
                    _ => Vec::new(),
                })
                .collect(),
            questions: questions
                .iter()
                .map(|question| match question {
                    Some((phrase, text)) => {
                        let lines = |text: &str| wrap(&caption, text, text_width).len();
                        let text = match phrase.text_value(NAME) {
                            // The name trims, never a line of the question.
                            Some(name) if lines(text) > QUESTION_LINES => fit_value(
                                name,
                                0.0,
                                |name| phrase.with_text_value(NAME, name).render(catalog),
                                |text| f32::from(u8::from(lines(text) > QUESTION_LINES)),
                            ),
                            _ => text.clone(),
                        };
                        wrapped(&text, QUESTION_LINES)
                    }
                    None => Vec::new(),
                })
                .collect(),
            stacked: pair > width - PADDING * 2.0,
            accept,
            cancel,
        };
    }
}
