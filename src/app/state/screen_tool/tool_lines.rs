//! What a screen tool says on the run chip when a trigger fails or a session
//! ends: a plain line, or a colour's line with its swatch, and the grab that
//! failed before any overlay showed, which gives the focus back first.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::run_chip::LINE_SHOWN_FOR;
use crate::platform::{ForeignWindow, return_focus};
use crate::ui::LineOffer;
use crate::ui::copy::Phrase;

/// A colour's line on the run chip: the words, its swatch, the note under it.
pub(super) type ColourLine = (Phrase, (u8, u8, u8), Option<Phrase>);

impl AppState {
    /// The grab failed before any overlay showed, as the error stream just
    /// said: give the focus back and let go of the holds.
    pub(super) fn abandon_grab(&mut self, return_to: Option<ForeignWindow>) {
        return_to.into_iter().for_each(return_focus);
        self.release_screen_tool_holds(None);
        self.show_parked_text();
    }

    /// Say `line` on the run chip.
    pub(in crate::app::state) fn say_screen_tool_line(&mut self, line: Phrase) {
        self.runs.runner.note_line(line, None, LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// Say `line` on the run chip with a colour's `swatch` before it, `note`
    /// under it and the button `offer`.
    pub(super) fn say_colour_line(&mut self, (line, swatch, note): ColourLine, offer: Option<LineOffer>) {
        self.runs.runner.note_colour_line((line, swatch, note), offer, LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }
}
