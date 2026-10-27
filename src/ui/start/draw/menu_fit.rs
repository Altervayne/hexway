//! Start's menus fitted to their words when a frame is drawn, before the
//! menu layers are: a tile's menu and the power menu as wide as their widest
//! row, a row's note and the keys at its end included, or question, within
//! their bounds, and the open confirm's two buttons
//! measured, side by side, or one over the other when the menu has no room for
//! both. A command is never cut to fit.

// -- Crate Imports --
use super::menu_layout::{WELL_INSET, well_len};
use super::menu_rows::CHEVRON_ROOM;
use crate::render::{LogicalRect, RenderContext, TextStyle};
use crate::ui::start::Start;
use crate::ui::start::account::account_words::off_note;
use crate::ui::start::edit::MenuRow;
use crate::ui::start::start_copy::{CONFIRM_NO, CONFIRM_YES};

/// The menus' narrowest widths, their widest, and the step they round to.
pub(super) const CONTEXT_NARROWEST: f32 = 240.0;
pub(super) const POWER_NARROWEST: f32 = 232.0;
pub(super) const CASCADE_NARROWEST: f32 = 200.0;
pub(super) const WIDEST: f32 = 336.0;
const STEP: f32 = 4.0;
/// A menu plate's padding, a row's label inset after its glyph, and the room
/// after the label.
pub(super) const PADDING: f32 = 4.0;
pub(super) const LABEL_INSET: f32 = 40.0;
pub(super) const LABEL_END: f32 = 8.0;
/// The room between a row's label and the keys at its end.
pub(super) const CHORD_GAP: f32 = 16.0;
/// A confirm button's padding on each side, its height, and the gap between.
const BUTTON_PADDING: f32 = 8.0;
pub(super) const BUTTON_HEIGHT: f32 = 28.0;
const BUTTON_GAP: f32 = 8.0;

/// The menus' measured widths and the open confirm's buttons.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::ui::start) struct MenuFit {
    pub(super) context_width: f32,
    pub(super) cascade_width: f32,
    pub(super) power_width: f32,
    pub(super) accept: (String, f32),
    pub(super) cancel: (String, f32),
    /// The two buttons sit one over the other.
    pub(super) stacked: bool,
}

impl Default for MenuFit {
    fn default() -> MenuFit {
        MenuFit {
            context_width: CONTEXT_NARROWEST,
            cascade_width: CASCADE_NARROWEST,
            power_width: POWER_NARROWEST,
            accept: (String::new(), 0.0),
            cancel: (String::new(), 0.0),
            stacked: false,
        }
    }
}

impl MenuFit {
    /// The room the stacked buttons add to a confirming row.
    pub(super) fn stacked_extra(&self) -> f32 {
        if self.stacked {
            BUTTON_HEIGHT + BUTTON_GAP
        } else {
            0.0
        }
    }

    /// The confirm's buttons from `left`, their top at `top`.
    pub(super) fn buttons(&self, left: f32, top: f32) -> (LogicalRect, LogicalRect) {
        let accept = LogicalRect {
            left,
            top,
            right: left + self.accept.1,
            bottom: top + BUTTON_HEIGHT,
        };
        let cancel = if self.stacked {
            let top = accept.bottom + BUTTON_GAP;
            LogicalRect {
                left,
                top,
                right: left + self.cancel.1,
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

/// A width for content `wanted` wide, rounded up, within `narrowest` and the
/// widest a menu takes.
fn menu_width(wanted: f32, narrowest: f32) -> f32 {
    ((wanted / STEP).ceil() * STEP).clamp(narrowest, WIDEST)
}

impl Start {
    /// Fit the menus to their words with the fonts `context` draws in.
    pub(super) fn fit_menus(&mut self, context: &RenderContext<'_>) {
        let measure = |text: &str, style| context.measure_text(text, style).width;
        let caption = |text: &str| measure(text, TextStyle::Caption);
        let (verb, question) = self
            .confirm
            .as_ref()
            .map_or((String::new(), String::new()), |confirm| {
                (confirm.verb.clone(), confirm.question.clone())
            });
        let accept_text = self.catalog.fill(CONFIRM_YES, [&verb]);
        let cancel_text = self.text(CONFIRM_NO).to_owned();
        let accept = (caption(&accept_text) + BUTTON_PADDING * 2.0).ceil();
        let cancel = (caption(&cancel_text) + BUTTON_PADDING * 2.0).ceil();
        let pair = BUTTON_PADDING + accept + BUTTON_GAP + cancel + BUTTON_PADDING;
        let widest = |rows: &[MenuRow]| {
            rows.iter()
                .map(|row| {
                    let keys = row.chord.as_deref().map_or(0.0, |chord| caption(chord) + CHORD_GAP);
                    let chevron = if row.opens_cascade() { CHEVRON_ROOM } else { 0.0 };
                    measure(&row.label, TextStyle::Body) + keys + chevron
                })
                .chain(rows.iter().filter_map(|row| row.note.as_deref()).map(&caption))
                .fold(0.0, f32::max)
        };
        // A well holds its rows 4 in on each side.
        let well = |rows: &[MenuRow]| if well_len(rows) > 0 { WELL_INSET * 2.0 } else { 0.0 };
        let menu = self.arrange.menu.as_ref();
        let context_widest = menu.map_or(0.0, |menu| widest(&menu.rows).max(measure(&question, TextStyle::Body)) + well(&menu.rows));
        let context_width = menu_width(
            PADDING * 2.0 + LABEL_INSET + context_widest + LABEL_END,
            CONTEXT_NARROWEST,
        );
        let cascade = menu.and_then(|menu| menu.cascade.as_ref());
        let cascade_widest = cascade.map_or(0.0, |cascade| widest(&cascade.rows) + well(&cascade.rows));
        let cascade_width = menu_width(PADDING * 2.0 + LABEL_INSET + cascade_widest + LABEL_END, CASCADE_NARROWEST);
        let power_widest = self
            .power_rows()
            .iter()
            .map(|row| {
                let note = row.off.map_or(0.0, |reason| caption(self.text(off_note(reason))));
                measure(self.text(row.verb), TextStyle::Body).max(note)
            })
            .fold(0.0, f32::max);
        let power_wanted = (PADDING * 2.0 + LABEL_INSET + power_widest + LABEL_END)
            .max(PADDING * 2.0 + 12.0 + measure(&question, TextStyle::CaptionStrong) + LABEL_END)
            .max(PADDING * 2.0 + pair);
        let power_width = menu_width(power_wanted, POWER_NARROWEST);
        let row_room = |width: f32| width - PADDING * 2.0;
        let in_power = matches!(
            self.confirm.as_ref().map(|confirm| confirm.place),
            Some(crate::ui::start::confirm::ConfirmPlace::Menu(_))
        );
        let room = if in_power {
            row_room(power_width)
        } else {
            row_room(context_width)
        };
        self.arrange.menu_fit = MenuFit {
            context_width,
            cascade_width,
            power_width,
            accept: (accept_text, accept),
            cancel: (cancel_text, cancel),
            stacked: pair > room,
        };
    }
}
