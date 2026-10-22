//! Taking a layout from the application, and saying what reading it had to
//! move: a tile on a cell it could not have, a tile with no room on its
//! page, shown on a later one, or an item with no room in its tab, shown on
//! its page, until the next edit writes where it shows. The
//! footer says it once for each change, never at every open, with no Undo,
//! as it says any line nothing can undo; Settings says it too, through the
//! application.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{LayoutNotice, StartLayout};
use crate::locale::PluralKey;
use crate::ui::copy::Phrase;
use crate::ui::start::Start;

/// Tiles with no room on their page. Page: where the first one shows.
const SPILLED: PluralKey<1> = PluralKey::new("start.layout.spilled", ["page"]);
/// Tiles that moved off a cell they could not have, on their own page.
const MOVED: PluralKey<0> = PluralKey::new("start.layout.moved", []);
/// Items with no room in their tab, shown on its page.
const EVICTED: PluralKey<0> = PluralKey::new("start.layout.evicted", []);

/// What reading a layout had to move, worded; `None` when it moved nothing.
pub fn layout_notice_words(notice: &LayoutNotice) -> Option<Phrase> {
    if let Some(page) = notice.landed_on.filter(|_| notice.spilled > 0) {
        return Some(Phrase::counted(SPILLED, notice.spilled).with("page", (page + 1).to_string()));
    }
    if notice.evicted > 0 {
        return Some(Phrase::counted(EVICTED, notice.evicted));
    }
    (notice.moved > 0).then(|| Phrase::counted(MOVED, notice.moved))
}

impl Start {
    /// Take `layout`, each tile named in this open's language, and say in the
    /// footer what reading it moved, when that changed.
    pub(in crate::ui::start) fn take_layout(&mut self, layout: StartLayout, now: Instant) {
        let notice = layout.notice;
        self.layout = layout;
        super::super::apps::name_app_tiles(&mut self.layout, &self.apps);
        super::super::tiles::name_worded_items(&mut self.layout, self.catalog);
        if notice == self.arrange.notice {
            return;
        }
        self.arrange.notice = notice;
        if let Some(words) = layout_notice_words(&notice) {
            self.say(words.render(self.catalog), now);
        }
    }

    /// Say `text` in the footer, with nothing to undo, for five seconds.
    pub(in crate::ui::start) fn say(&mut self, text: String, now: Instant) {
        self.announce(text, now);
        if let Some(line) = self.arrange.footer.as_mut() {
            line.offers_step = false;
        }
    }
}
