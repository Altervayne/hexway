//! What an editor may hold: the size of a still it opens, the pixels all open
//! editors share, how many marks, steps and characters a document takes. A
//! limit refuses the one past it and changes nothing.

/// The most pixels a still may have to open in an editor (64 MP, decimal):
/// the same count the decoder and the clipboard copy accept.
pub const OPEN_PIXELS: usize = 64_000_000;

/// The most pixels the bases of every open editor may hold together (128 MP).
pub const LEDGER_PIXELS: usize = 2 * OPEN_PIXELS;

/// The most marks in one document.
pub const MAX_MARKS: usize = 2000;

/// The most step badges in one document.
pub const MAX_STEPS: usize = 99;

/// The most characters in one text mark.
pub const MAX_TEXT_CHARS: usize = 1000;

/// The most points one pen or highlighter stroke keeps.
pub const MAX_STROKE_POINTS: usize = 4096;

// ###########
// # Refusal #
// ###########

/// The limit a request ran into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A still with no pixel, or one past the open cap.
    StillSize,
    /// The open editors already hold the shared pixel budget.
    Ledger,
    /// The document holds its most marks.
    Marks,
    /// The document holds its most step badges.
    Steps,
    /// A text mark past its most characters.
    Text,
    /// A crop with no pixel of the still in it.
    EmptyCrop,
    /// A mark that is not in the document.
    NoSuchMark,
    /// A coordinate or width that is not a real number.
    NotFinite,
    /// An edit that would turn a mark into another kind.
    KindChanged,
    /// A cut that would leave no part of the recording.
    EmptyCut,
    /// A time span that is empty or reaches past the end of the recording.
    Span,
    /// A video crop under the least size the encoder takes, or with none of
    /// the picture in it.
    CropTooSmall,
}

/// The pixel count of a `width` by `height` still, or the refusal when it is
/// empty or past the open cap.
pub fn open_pixels(width: u32, height: u32) -> Result<usize, Refusal> {
    let pixels = u64::from(width) * u64::from(height);
    match usize::try_from(pixels) {
        Ok(count) if count > 0 && count <= OPEN_PIXELS => Ok(count),
        _ => Err(Refusal::StillSize),
    }
}

// ##########
// # Ledger #
// ##########

/// The pixels the open editors' bases hold, against the shared cap.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelLedger {
    held: usize,
}

impl PixelLedger {
    pub const fn new() -> PixelLedger {
        PixelLedger { held: 0 }
    }

    /// Takes the pixels of a `width` by `height` still, and returns the count to
    /// give back on close. Nothing is taken when the still is too large to open
    /// or the budget cannot hold it.
    pub fn claim(&mut self, width: u32, height: u32) -> Result<usize, Refusal> {
        let pixels = open_pixels(width, height)?;
        if self.held + pixels > LEDGER_PIXELS {
            return Err(Refusal::Ledger);
        }
        self.held += pixels;
        Ok(pixels)
    }

    /// Gives back what `claim` returned. Giving back more than is held is a
    /// caller's bug; the count stops at zero.
    pub fn release(&mut self, pixels: usize) {
        debug_assert!(pixels <= self.held, "released more pixels than were claimed");
        self.held = self.held.saturating_sub(pixels);
    }

    pub fn held(&self) -> usize {
        self.held
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LEDGER_PIXELS, OPEN_PIXELS, PixelLedger, Refusal, open_pixels};

    #[test]
    fn a_still_opens_up_to_the_cap_and_not_one_pixel_past() {
        assert_eq!(open_pixels(8000, 8000), Ok(OPEN_PIXELS));
        assert_eq!(open_pixels(8000, 8001), Err(Refusal::StillSize));
        assert_eq!(open_pixels(0, 100), Err(Refusal::StillSize));
        assert_eq!(open_pixels(u32::MAX, u32::MAX), Err(Refusal::StillSize));
    }

    #[test]
    fn the_ledger_refuses_the_still_that_passes_its_budget_and_takes_it_back_on_release() {
        let mut ledger = PixelLedger::new();
        let first = ledger.claim(8000, 8000).expect("the first 64 MP");
        let second = ledger.claim(8000, 8000).expect("the second 64 MP");
        assert_eq!(ledger.held(), LEDGER_PIXELS);
        assert_eq!(ledger.claim(1, 1), Err(Refusal::Ledger));
        assert_eq!(ledger.held(), LEDGER_PIXELS, "a refusal takes nothing");
        ledger.release(first);
        assert!(ledger.claim(1, 1).is_ok());
        ledger.release(second);
        assert_eq!(ledger.held(), 1);
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "released more pixels")]
    fn releasing_more_than_was_claimed_is_caught() {
        let mut ledger = PixelLedger::new();
        ledger.release(5);
    }
}
