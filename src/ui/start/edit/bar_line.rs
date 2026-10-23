//! The line the page bar says for five seconds, in the page indicator's
//! place: a change with its Undo, or with Redo when it says an undo; what
//! nothing can undo, with neither; or the tiles a short screen shows on
//! another page, with a chip that turns to it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::ui::start::Start;

/// How long the line stays.
const FOOTER_LINE: Duration = Duration::from_secs(5);

/// A line in the page bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::ui::start) struct FooterLine {
    pub(in crate::ui::start) text: String,
    pub(in crate::ui::start) until: Instant,
    pub(in crate::ui::start) offers_redo: bool,
    /// It offers a step of the history, Undo or Redo.
    pub(in crate::ui::start) offers_step: bool,
    /// Its chip turns to this page instead.
    pub(in crate::ui::start) shows_page: Option<usize>,
}

impl Start {
    /// Say `text` in the page bar, with Undo, for five seconds.
    pub fn announce(&mut self, text: String, now: Instant) {
        self.arrange.footer = Some(FooterLine {
            text,
            until: now + FOOTER_LINE,
            offers_redo: false,
            offers_step: true,
            shows_page: None,
        });
    }

    /// Say `text` in the page bar for five seconds, with a chip that turns
    /// to `page`.
    pub(in crate::ui::start) fn say_with_show(&mut self, text: String, page: usize, now: Instant) {
        self.announce(text, now);
        if let Some(line) = self.arrange.footer.as_mut() {
            line.offers_step = false;
            line.shows_page = Some(page);
        }
    }
}
