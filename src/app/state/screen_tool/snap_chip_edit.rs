//! Hexsnap's chip and the editor. A Photo capture opens the editor only when
//! the person's setting says so, nobody is presenting or in Quiet mode, and
//! the still fits what an editor may hold; otherwise the chip shows, with Edit
//! first when the still can be edited and a line saying why when it cannot (too
//! large to edit, or too many editors open). A capture over a fullscreen app
//! never reaches the editor: its chip is made as any other. Edit on the chip
//! opens the saved file (or the image the history kept of a capture that was
//! not saved), and brings the editor forward when one already holds it.

// -- Crate Imports --
use super::super::AppState;
use super::super::history_edit::{EditFailure, EditRequest};
use super::super::snap_editor::VideoRequest;
use crate::app::quiet::Calm;
use crate::config::CaptureAfter;
use crate::platform::{ImagePixels, ScreenRectangle, presenting_now};
use crate::screen_tools::Refusal;
use crate::ui::copy::{SNAP_NOT_EDITED, SNAP_TOO_LARGE, SNAP_TOO_MANY};
use crate::ui::{ChipFace, NoteMark};

/// Whether a capture can be edited, and when it cannot, which limit says no.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EditOffer {
    Offered,
    /// Past the editor's size.
    TooLarge,
    /// The open editors already hold the pixels they share.
    TooMany,
}

impl EditOffer {
    /// The offer for a still the open editors' ledger took or refused.
    pub(super) fn of(claim: Result<usize, Refusal>) -> EditOffer {
        match claim {
            Ok(_) => EditOffer::Offered,
            Err(Refusal::Ledger) => EditOffer::TooMany,
            Err(_) => EditOffer::TooLarge,
        }
    }
}

/// Whether a Photo capture opens the editor: the setting asks for it, `calm`
/// is not on (Quiet mode, Focus or a presentation), and the still can be
/// edited.
pub(super) fn opens_editor(after: CaptureAfter, calm: bool, offer: EditOffer) -> bool {
    after == CaptureAfter::Editor && !calm && offer == EditOffer::Offered
}

/// Whether `calm`, as the bar last drew it, holds windows back, or a
/// presentation does. One the bar still shows may be over: a module's own
/// program reads it at its start alone, so it is always asked about.
fn holds_windows_back(calm: Calm, presenting: impl FnOnce() -> bool) -> bool {
    (calm.is_on() && calm != Calm::Presenting) || presenting()
}

impl AppState {
    /// Whether `image` can be edited with the editors open now.
    pub(super) fn edit_offer(&self, image: &ImagePixels) -> EditOffer {
        EditOffer::of(self.snap_editors.ledger().claim(image.width(), image.height()))
    }

    /// Whether Quiet mode, Focus or a presentation holds windows back. Quiet
    /// mode and Focus are read from the state the bar last drew (cached, not
    /// asked of the system); a presentation is asked of Windows now, and when
    /// Windows does not answer in time its last answer stands. With none
    /// ever, the person is taken to be presenting: the chip shows, with Edit.
    pub(super) fn calm_now(&self) -> bool {
        holds_windows_back(self.status.quiet.calm, presenting_now)
    }

    /// The chip's Edit: the saved capture opens in the editor, or the image
    /// the history kept of one that was not saved. The limits are checked as
    /// it is clicked, against the editors open then; the chip goes only once
    /// the editor is open, and a failure says so on its line.
    pub(super) fn edit_from_chip(&mut self) {
        let chip = &self.screen_tool.snap_chip;
        let Some(kept) = chip.kept.as_ref() else {
            return;
        };
        let id = kept.history.as_ref().map(|note| note.id().clone());
        let (saved, screen, pixels) = (kept.path(), chip.screen, kept.outcome.pixels);
        let request = match (saved, id) {
            (Some(path), id) => Some(EditRequest { id, path: path.clone(), saved: Some(path), near: screen, pixels, from_chip: true }),
            (None, Some(id)) => self.history_edit_target_of(&id).map(|target| {
                EditRequest { id: Some(target.id), path: target.path, saved: None, near: screen, pixels: target.pixels, from_chip: true }
            }),
            (None, None) => None,
        };
        match request {
            Some(request) => self.edit_still(request),
            None => self.say_edit_line(EditFailure::NotRead, screen),
        }
    }

    /// Edit on the chip of a saved recording: the video editor opens on the
    /// file, on the screen the chip is on, and the chip goes once it is open.
    pub(super) fn edit_recording_from_chip(&mut self, path: std::path::PathBuf) {
        let near = self.screen_tool.snap_chip.screen;
        self.edit_recording(VideoRequest { path, history: None, near, from_chip: true });
    }

    /// Say on a line of the chip, on `screen`, why an Edit did not open an
    /// editor; a delay counting down keeps the chip.
    pub(in crate::app::state) fn say_edit_line(&mut self, failure: EditFailure, screen: Option<ScreenRectangle>) {
        let key = match failure {
            EditFailure::TooLarge => SNAP_TOO_LARGE,
            EditFailure::TooMany => SNAP_TOO_MANY,
            EditFailure::NotRead => SNAP_NOT_EDITED,
        };
        let text = self.catalog().text(key).to_owned();
        let Some(screen) = screen.filter(|_| self.screen_tool.snap_delay.is_none()) else {
            return eprintln!("hexway: an Edit did not open an editor ({failure:?}) and no chip can say so");
        };
        self.hide_snap_chip();
        self.show_snap_chip(ChipFace::Line { mark: NoteMark::Info, text, action: None }, screen, false);
    }

    /// The editor an Edit asked for is open: the chip it came from goes.
    pub(in crate::app::state) fn close_chip_for_edit(&mut self) {
        self.hide_snap_chip();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditOffer, holds_windows_back, opens_editor};
    use crate::app::quiet::Calm;
    use crate::config::{CaptureAfter, QuietUntil};
    use crate::screen_tools::{PixelLedger, Refusal};

    #[test]
    fn the_editor_opens_only_when_asked_for_nobody_is_presenting_and_the_still_fits() {
        let offers = [EditOffer::Offered, EditOffer::TooLarge, EditOffer::TooMany];
        for after in [CaptureAfter::Editor, CaptureAfter::Chip] {
            for calm in [false, true] {
                for offer in offers {
                    let expected = after == CaptureAfter::Editor && !calm && offer == EditOffer::Offered;
                    assert_eq!(opens_editor(after, calm, offer), expected, "{after:?} calm {calm} {offer:?}");
                }
            }
        }
        assert!(opens_editor(CaptureAfter::Editor, false, EditOffer::Offered));
        assert!(!opens_editor(CaptureAfter::Editor, true, EditOffer::Offered), "Quiet mode: the chip");
        assert!(!opens_editor(CaptureAfter::Chip, false, EditOffer::Offered), "Copy and save: the chip");
    }

    #[test]
    fn a_presentation_that_ended_since_the_bar_drew_it_holds_nothing_back() {
        assert!(!holds_windows_back(Calm::Presenting, || false), "over, whatever was drawn");
        assert!(holds_windows_back(Calm::Presenting, || true));
        assert!(holds_windows_back(Calm::Off, || true), "begun since");
        assert!(!holds_windows_back(Calm::Off, || false));
        let asked = || panic!("Quiet mode needs no second reason");
        assert!(holds_windows_back(Calm::Quiet(QuietUntil::ByHand), asked));
    }

    #[test]
    fn a_still_over_64_mp_is_too_large_and_one_past_the_128_mp_ledger_is_too_many() {
        let mut ledger = PixelLedger::new();
        assert_eq!(EditOffer::of(ledger.claim(1920, 1080)), EditOffer::Offered);
        assert_eq!(EditOffer::of(ledger.claim(8000, 8001)), EditOffer::TooLarge, "one row past 64 MP");
        assert!(ledger.claim(8000, 8000).is_ok());
        assert_eq!(EditOffer::of(ledger.claim(8000, 8000)), EditOffer::TooMany, "the ledger is full");
        assert_eq!(EditOffer::of(Err(Refusal::StillSize)), EditOffer::TooLarge);
    }
}
