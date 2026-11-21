//! Hexpick's input and what a pick does. A click, Enter or Space picks the
//! colour under the pointer: it is copied to the clipboard in the copy
//! format, unless the setting keeps it off, handed to the history writer, and
//! kept to be said on the run chip with its swatch (and the HDR line on an
//! HDR screen) once the session ends. Shift+click picks and stays. R, or the
//! bar's Refresh, freezes the screens again. A pick a Hexsnap editor asked
//! for goes to its custom ink only, and ends the session.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::active_tool::ActiveTool;
use super::overlay::virtual_rect;
use crate::app::history_writer::HistoryWriter;
use crate::app::request_worker::take_outcomes;
use crate::app::takeover::unix_now;
use crate::config::{HexColour, hexpick_history_path};
use crate::platform::{SystemEvent, hdr_screens};
use crate::screen_tools::{PickAction, Pixel, SessionInput, VirtualPoint};
use crate::ui::copy::{HEXPICK_COPIED, HEXPICK_HDR, HEXPICK_PICKED, HISTORY_NOT_SAVED, Phrase};
use crate::ui::{LineOffer, PickControl, colour_text};

/// The last pick of a session, for the line the run chip says at its end.
pub(super) struct KeptPick {
    /// The colour in the copy format, as copied.
    text: String,
    colour: Pixel,
    /// Whether it went to the clipboard.
    copied: bool,
    /// Whether the screen it was picked on shows HDR.
    hdr: bool,
}

impl KeptPick {
    /// The swatch and the value, as the bar's chip shows them.
    pub(super) fn chip(&self) -> ((u8, u8, u8), &str) {
        ((self.colour.red, self.colour.green, self.colour.blue), &self.text)
    }

    /// What the chip says: the line, the swatch before it, and the note under
    /// it: that the history was not saved when `refused`, else the HDR line
    /// on an HDR screen.
    fn lines(self, refused: bool) -> (Phrase, (u8, u8, u8), Option<Phrase>) {
        let line = match self.copied {
            true => Phrase::new(HEXPICK_COPIED).with("value", self.text),
            false => Phrase::new(HEXPICK_PICKED).with("value", self.text),
        };
        let swatch = (self.colour.red, self.colour.green, self.colour.blue);
        let note = match (refused, self.hdr) {
            (true, _) => Some(Phrase::new(HISTORY_NOT_SAVED)),
            (false, true) => Some(Phrase::new(HEXPICK_HDR)),
            (false, false) => None,
        };
        (line, swatch, note)
    }
}

impl AppState {
    /// A click on Hexpick's bar's control.
    pub(super) fn on_pick_control(&mut self, control: PickControl) {
        match control {
            PickControl::Refresh => self.request_refreeze(),
            PickControl::Close | PickControl::AllKeys => self.leave_by_bar(control == PickControl::AllKeys),
        }
    }

    /// Enter or Space: pick the colour at the pointer now, and close.
    pub(super) fn pick_under_pointer(&mut self) {
        let action = match self.screen_tool.session.as_ref().map(|session| &session.tool) {
            Some(ActiveTool::Pick(tool)) => tool.pick_here(true),
            _ => return,
        };
        if let PickAction::Picked { colour, at, close } = action {
            self.commit_pick(colour, at, close);
        }
    }

    /// A colour was picked at `at`: copy it, add it to the history, keep what
    /// the chip will say, and end the session when `close`. A pick an editor
    /// asked for is its custom ink alone, and ends the session.
    pub(super) fn commit_pick(&mut self, colour: Pixel, at: VirtualPoint, close: bool) {
        if self.give_pick_to_editor(colour) {
            return self.feed_session(SessionInput::Finished);
        }
        let start = self.screen_tool.picker;
        let text = colour_text(start.format, colour);
        if start.copy_on_pick {
            self.copy_to_clipboard(self.host.handle(), text.clone());
        }
        self.add_to_history(colour, start.history_size);
        let hdr = self.screen_is_hdr(at);
        if let Some(session) = self.screen_tool.session.as_mut() {
            session.kept = Some(KeptPick { text, colour, copied: start.copy_on_pick, hdr });
        }
        if close {
            self.feed_session(SessionInput::Finished);
        } else {
            self.pulse_ring();
            self.invalidate_overlays();
        }
    }

    /// Whether the screen at `at` is showing HDR. DXGI is asked once for the
    /// session, at its first pick.
    fn screen_is_hdr(&mut self, at: VirtualPoint) -> bool {
        let Some(session) = self.screen_tool.session.as_mut() else {
            return false;
        };
        let screens = session.hdr_screens.get_or_insert_with(|| hdr_screens().into_iter().map(virtual_rect).collect());
        screens.iter().any(|screen| screen.contains(at))
    }

    /// Hand `colour` to the history writer, started with the first pick, and
    /// to the list the colour history window shows.
    fn add_to_history(&mut self, colour: Pixel, size: u32) {
        if size == 0 {
            return;
        }
        let colour = HexColour { red: colour.red, green: colour.green, blue: colour.blue };
        let at = unix_now();
        self.keep_pick_in_book(colour, size, at);
        if !self.history_writer().is_some_and(|writer| writer.pick(colour, size, at)) {
            eprintln!("hexway: the history writer stopped");
            self.screen_tool.history = None;
            self.module_history.forget_colour_picks();
        }
    }

    /// Empty the pick history, on disk and in the list the colour history
    /// window shows. The favourites are in another file and stay.
    pub(in crate::app::state) fn clear_pick_history(&mut self) {
        self.clear_book();
        if !self.history_writer().is_some_and(HistoryWriter::clear) {
            eprintln!("hexway: the history writer stopped");
            self.screen_tool.history = None;
        }
    }

    /// Take `colour`, as picked at `picked`, out of the pick history, on disk
    /// and in the list the colour history window shows; a pick of it made
    /// since stays. The favourites are in another file and stay.
    pub(in crate::app::state) fn remove_picked_colour(&mut self, colour: HexColour, picked: i64) {
        let size = self.remove_from_book(colour, picked);
        if !self.history_writer().is_some_and(|writer| writer.remove(colour, picked, size)) {
            eprintln!("hexway: the history writer stopped");
            self.screen_tool.history = None;
        }
    }

    /// The history writer, started on first use.
    fn history_writer(&mut self) -> Option<&HistoryWriter> {
        let Some(path) = hexpick_history_path() else {
            eprintln!("hexway: %LOCALAPPDATA% is unset; the colour history is not saved");
            return None;
        };
        if self.screen_tool.history.is_none() {
            let poster = self.host.handle().worker_poster();
            let notify = move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: the history writer could not be heard: {error}");
                }
            };
            let refusals = Arc::clone(&self.screen_tool.history_refusals);
            match HistoryWriter::spawn(path, refusals, notify) {
                Ok(writer) => self.screen_tool.history = Some(writer),
                Err(error) => eprintln!("hexway: {error}"),
            }
        }
        self.screen_tool.history.as_ref()
    }

    /// Say on the run chip that `text`, a format of `colour`, was copied from
    /// the colour history window, with the colour's swatch.
    pub(in crate::app::state) fn say_copied_colour(&mut self, text: String, colour: HexColour) {
        let line = Phrase::new(HEXPICK_COPIED).with("value", text);
        self.say_colour_line((line, (colour.red, colour.green, colour.blue), None), None);
    }

    /// Say the last pick on the run chip, with its swatch and the button
    /// that opens the colour history.
    pub(super) fn say_kept_pick(&mut self, kept: KeptPick) {
        let refused = !take_outcomes(&self.screen_tool.history_refusals).is_empty();
        if refused {
            self.module_history.forget_colour_picks();
        }
        self.say_colour_line(kept.lines(refused), Some(LineOffer::ColourHistory));
    }

    /// Say it when the history writer could not save a pick. While a session
    /// is open the refusal waits: the chip is hidden under the overlays, and
    /// the session's end says it with the last pick's line.
    pub(super) fn say_refused_history_saves(&mut self) {
        if self.screen_tool.session.is_some() {
            return;
        }
        if !take_outcomes(&self.screen_tool.history_refusals).is_empty() {
            self.module_history.forget_colour_picks();
            self.refresh_modules_window(false);
            self.say_screen_tool_line(Phrase::new(HISTORY_NOT_SAVED));
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::KeptPick;
    use crate::locale::Catalog;
    use crate::screen_tools::Pixel;

    fn kept(copied: bool, hdr: bool) -> KeptPick {
        KeptPick { text: "#F28C28".to_owned(), colour: Pixel { red: 242, green: 140, blue: 40 }, copied, hdr }
    }

    #[test]
    fn the_chip_says_what_was_copied_with_the_swatch_and_the_hdr_line_only_on_an_hdr_screen() {
        let english = Catalog::english();
        let (line, swatch, note) = kept(true, false).lines(false);
        assert_eq!(line.render(english), "Copied #F28C28");
        assert_eq!((swatch, note), ((242, 140, 40), None));
        let (_, _, note) = kept(true, true).lines(false);
        assert_eq!(note.map(|note| note.render(english)).as_deref(), Some("HDR screen: the value is the standard-range colour."));
        let french = Catalog::bundled("fr").expect("bundled");
        assert_eq!(kept(true, false).lines(false).0.render(french), "#F28C28 copi\u{e9}e", "the colour is code; the verb follows the language");
    }

    #[test]
    fn a_pick_kept_off_the_clipboard_says_it_was_picked_not_copied() {
        let (line, _, _) = kept(false, false).lines(false);
        assert_eq!(line.render(Catalog::english()), "Picked #F28C28");
    }

    #[test]
    fn a_refused_history_save_rides_under_the_pick_line_and_wins_the_note_over_hdr() {
        let english = Catalog::english();
        let (line, _, note) = kept(true, true).lines(true);
        assert_eq!(line.render(english), "Copied #F28C28", "the pick is still said");
        let said = note.map(|note| note.render(english));
        assert_eq!(said.as_deref(), Some("The colour history could not be saved."));
    }
}
