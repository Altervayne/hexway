//! Stills a newer capture replaced while their answers were awaited: the
//! capture and its chip move on to the newer one, but a replaced still may
//! already be encoded, or being saved, so its history entry waits here for
//! its late answer. One encoded and not being saved has nothing more coming
//! but its clipboard's answer, so it is noted at once with its image. A save
//! that lands notes it pointing at the file, or points an entry already
//! written at it; a save that fails, or an encoding with no save to follow,
//! notes it with its image. The book keeps the newest few; an older one is
//! let go unnoted.

// -- Std Imports --
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::Arc;

// -- Crate Imports --
use super::entries::{CaptureNote, CaptureWrite};

/// How many replaced stills wait at most.
const KEPT: usize = 4;

/// A late answer for a replaced still.
#[derive(Debug, PartialEq, Eq)]
pub(in crate::app) enum LateAnswer {
    /// Its PNG, or none when it could not be encoded.
    Encoded(Option<Arc<[u8]>>),
    /// The file it was saved to, or none when the save failed.
    Saved(Option<PathBuf>),
}

/// A replaced still waiting for its answer.
struct Waiting {
    serial: u64,
    note: CaptureNote,
    png: Option<Arc<[u8]>>,
    /// A save was asked for it: its answer is the one to wait for.
    saving: bool,
}

/// The replaced stills waiting, oldest first.
#[derive(Default)]
pub(in crate::app) struct ReplacedCaptures {
    waiting: VecDeque<Waiting>,
}

impl ReplacedCaptures {
    /// The still `serial` was replaced, with its PNG once encoded and
    /// whether a save was asked for it: what to note now, if anything.
    pub(in crate::app) fn replaced(&mut self, serial: u64, mut note: CaptureNote, png: Option<Arc<[u8]>>, saving: bool) -> CaptureWrite {
        if png.is_some() && !saving {
            return note.write(None, png.as_ref());
        }
        self.waiting.push_back(Waiting { serial, note, png, saving });
        if self.waiting.len() > KEPT {
            self.waiting.pop_front();
        }
        CaptureWrite::Nothing
    }

    /// The late `answer` for still `serial`: what to note, if anything. An
    /// answer for a still not waiting here is not this book's.
    pub(in crate::app) fn answered(&mut self, serial: u64, answer: LateAnswer) -> CaptureWrite {
        let Some(index) = self.waiting.iter().position(|waiting| waiting.serial == serial) else {
            return CaptureWrite::Nothing;
        };
        if matches!(answer, LateAnswer::Encoded(Some(_))) && self.waiting[index].saving {
            return CaptureWrite::Nothing;
        }
        let Some(Waiting { mut note, png, .. }) = self.waiting.remove(index) else {
            return CaptureWrite::Nothing;
        };
        match answer {
            LateAnswer::Saved(saved) => note.write(saved.as_deref(), png.as_ref()),
            LateAnswer::Encoded(png) => note.write(None, png.as_ref()),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{KEPT, LateAnswer, ReplacedCaptures};
    use crate::app::module_history::entries::{CaptureNote, CaptureWrite};
    use crate::config::CaptureMode;
    use crate::config::module_history::{EntryBody, EntryId};
    use std::path::{Path, PathBuf};
    use std::sync::Arc;

    // 2026-11-13T09:00:00Z.
    const AT: i64 = 1_794_560_400;

    fn note(counter: u16) -> CaptureNote {
        CaptureNote::new(EntryId::from_parts(AT, 7, counter).expect("in range"), AT, CaptureMode::Screen, (1920, 1080))
    }

    fn png() -> Option<Arc<[u8]>> {
        Some(Arc::from(&b"\x89PNG"[..]))
    }

    fn file_of(write: &CaptureWrite) -> Option<PathBuf> {
        let CaptureWrite::Add(entry, _) = write else { return None };
        let EntryBody::Screenshot(shot) = &entry.body else { return None };
        shot.file.as_ref().map(|file| file.path.clone())
    }

    #[test]
    fn a_still_replaced_while_it_is_saved_is_noted_with_its_file_when_the_save_lands() {
        let mut book = ReplacedCaptures::default();
        assert_eq!(book.replaced(1, note(1), png(), true), CaptureWrite::Nothing, "its save is still out");
        assert_eq!(book.answered(1, LateAnswer::Encoded(png())), CaptureWrite::Nothing, "the save, not the encoding, decides");
        let saved = PathBuf::from(r"C:\Pictures\Screenshots\Screenshot 1.png");
        let write = book.answered(1, LateAnswer::Saved(Some(saved.clone())));
        assert_eq!(file_of(&write), Some(saved));
        assert!(matches!(write, CaptureWrite::Add(_, None)), "pointing at the file, keeping no image");
        assert_eq!(book.answered(1, LateAnswer::Saved(None)), CaptureWrite::Nothing, "noted once");
    }

    #[test]
    fn a_still_replaced_before_its_encoding_is_noted_with_its_image_when_the_png_comes() {
        let mut book = ReplacedCaptures::default();
        assert_eq!(book.replaced(2, note(2), None, false), CaptureWrite::Nothing);
        let write = book.answered(2, LateAnswer::Encoded(png()));
        assert!(matches!(write, CaptureWrite::Add(_, Some(_))), "{write:?}");
        let mut failed = ReplacedCaptures::default();
        failed.replaced(3, note(3), None, false);
        assert_eq!(failed.answered(3, LateAnswer::Encoded(None)), CaptureWrite::Nothing, "nothing was made");
        assert_eq!(failed.answered(3, LateAnswer::Encoded(png())), CaptureWrite::Nothing, "and it is gone");
    }

    #[test]
    fn a_still_encoded_and_not_saved_is_noted_as_it_is_replaced() {
        let mut book = ReplacedCaptures::default();
        assert!(matches!(book.replaced(4, note(4), png(), false), CaptureWrite::Add(_, Some(_))));
        assert_eq!(book.answered(4, LateAnswer::Saved(None)), CaptureWrite::Nothing, "nothing waits");
        let mut failed = ReplacedCaptures::default();
        failed.replaced(5, note(5), png(), true);
        assert!(matches!(failed.answered(5, LateAnswer::Saved(None)), CaptureWrite::Add(_, Some(_))), "a failed save keeps the image");
    }

    #[test]
    fn a_still_already_noted_is_pointed_at_the_folder_it_was_saved_into_after_its_chip_moved_on() {
        let mut noted = note(6);
        assert!(matches!(noted.write(None, png().as_ref()), CaptureWrite::Add(..)), "noted with its image at its chip");
        let mut book = ReplacedCaptures::default();
        assert_eq!(book.replaced(6, noted, png(), true), CaptureWrite::Nothing, "saved into a chosen folder, then replaced");
        let chosen = Path::new(r"\\slow\share\Screenshot.png");
        let write = book.answered(6, LateAnswer::Saved(Some(chosen.to_owned())));
        assert_eq!(write, CaptureWrite::Saved(noted_id(6), chosen.to_owned()));
    }

    fn noted_id(counter: u16) -> EntryId {
        EntryId::from_parts(AT, 7, counter).expect("in range")
    }

    #[test]
    fn the_book_keeps_the_newest_few_and_ignores_answers_it_does_not_hold() {
        let mut book = ReplacedCaptures::default();
        for serial in 0..=KEPT as u64 {
            book.replaced(serial, note(serial as u16), None, true);
        }
        let saved = || LateAnswer::Saved(Some(PathBuf::from(r"C:\Pictures\Screenshot.png")));
        assert_eq!(book.answered(0, saved()), CaptureWrite::Nothing, "the oldest was let go");
        assert!(matches!(book.answered(1, saved()), CaptureWrite::Add(..)), "the next one still waited");
        assert!(matches!(book.answered(KEPT as u64, LateAnswer::Saved(None)), CaptureWrite::Nothing), "no image, no file: nothing");
        assert_eq!(book.answered(99, LateAnswer::Saved(None)), CaptureWrite::Nothing);
    }
}
