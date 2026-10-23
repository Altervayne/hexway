//! Taking a layout from the application, and saying what reading it had to
//! move: a tile on a cell it could not have, a tile with no room on its
//! page, shown on a later one, or an item with no room in its tab, shown on
//! its page, until the next edit writes where it shows. The page bar says it
//! once for each change, never at every open, with no Undo, as it says any
//! line nothing can undo; Settings says it too, through the application.
//! Apart, and only in Start: the tiles this screen's rows cannot show, on a
//! later page, with a chip that turns to it; and what deleting a page takes
//! with it, counted from where the file keeps each tile.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::config::{LayoutNotice, StartItem, StartLayout, fit_layout};
use crate::locale::PluralKey;
use crate::ui::copy::Phrase;
use crate::ui::start::Start;

/// Tiles with no room on their page. Page: where the first one shows.
const SPILLED: PluralKey<1> = PluralKey::new("start.layout.spilled", ["page"]);
/// Tiles that moved off a cell they could not have, on their own page.
const MOVED: PluralKey<0> = PluralKey::new("start.layout.moved", []);
/// Items with no room in their tab, shown on its page.
const EVICTED: PluralKey<0> = PluralKey::new("start.layout.evicted", []);
/// Tiles in rows this screen does not show. Page: where the first one shows.
const FITTED: PluralKey<1> = PluralKey::new("start.layout.fitted", ["page"]);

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
    /// Take `layout` as this screen's rows show it (`fit_layout`), each tile
    /// named in this open's language, and say in the page bar what reading
    /// it moved, or what this screen shows away from home, when that
    /// changed.
    pub(in crate::ui::start) fn take_layout(&mut self, layout: StartLayout, now: Instant) {
        let fitted = fit_layout(layout, self.geometry().rows);
        let notice = fitted.layout.notice;
        self.layout = fitted.layout;
        self.arrange.homes = fitted.homes;
        super::super::apps::name_app_tiles(&mut self.layout, &self.apps);
        super::super::tiles::name_worded_items(&mut self.layout, self.catalog);
        if notice == self.arrange.notice {
            return;
        }
        let before = std::mem::replace(&mut self.arrange.notice, notice);
        let records = LayoutNotice { fitted: 0, fitted_on: None, ..notice };
        let records_before = LayoutNotice { fitted: 0, fitted_on: None, ..before };
        if let Some(words) = layout_notice_words(&notice).filter(|_| records != records_before) {
            self.say(words.render(self.catalog), now);
        } else if let Some(page) = notice.fitted_on.filter(|_| notice.fitted > 0) {
            let words = Phrase::counted(FITTED, notice.fitted).with("page", (page + 1).to_string());
            self.say_with_show(words.render(self.catalog), page, now);
        }
    }

    /// Say `text` in the page bar, with nothing to undo, for five seconds.
    pub(in crate::ui::start) fn say(&mut self, text: String, now: Instant) {
        self.announce(text, now);
        if let Some(line) = self.arrange.footer.as_mut() {
            line.offers_step = false;
        }
    }

    /// Every tile `settings.ini` keeps on page `page`, wherever this screen
    /// shows it: those visiting a later page counted, those visiting from an
    /// earlier one not; a group's and a tab's too, shown or not.
    pub(in crate::ui::start) fn tiles_stored_on(&self, page: usize) -> usize {
        let mut count = 0;
        for (shown, on_page) in self.layout.pages.iter().enumerate() {
            for (index, item) in on_page.items.iter().enumerate() {
                let home = self.arrange.homes.get(shown).and_then(|homes| *homes.get(index)?);
                if home.map_or(shown, |home| home.page) == page {
                    count += tiles_held(item);
                }
            }
        }
        count
    }

    /// Whether the page shown is one no file keeps: added to hold items
    /// visiting from rows this screen lacks.
    pub(in crate::ui::start) fn page_only_visits(&self) -> bool {
        let unrecorded = self.layout.pages.get(self.page).is_some_and(|page| page.record.is_none());
        let visited = self.arrange.homes.get(self.page).is_some_and(|homes| homes.iter().any(Option::is_some));
        unrecorded && visited
    }
}

/// The tiles `item` holds: its own, a group's and its tabs', shown or not.
fn tiles_held(item: &StartItem) -> usize {
    let hidden: usize = std::iter::once(item)
        .chain(item.tabs().iter().flat_map(|tab| &tab.items))
        .map(|item| match item {
            StartItem::Folder { hidden, .. } => *hidden,
            _ => 0,
        })
        .sum();
    item.tiles().count() + hidden
}
