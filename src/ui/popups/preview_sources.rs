//! The windows a surface previews live and where each thumbnail goes: a
//! preview's cards, each in its well, and a hive card's open members, each in
//! its zone of the miniature. The application hands back each window's size
//! as its thumbnail shows it; a window it leaves out shows its icon on a card
//! and the plain plate in a zone. A card whose window shows DWM's image from
//! when it minimized says so under its title, which grows the title rows as
//! the progress words do, once that image has registered: a window that
//! started minimized has none and leaves the rows as they were.

// -- Crate Imports --
use super::cards::{CardRows, PreviewSource, thumbnail_fit, well_of};
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::render::{DpiScale, LogicalRect, LogicalSize};

impl WindowFlyout {
    /// Whether the windows show as cards.
    pub fn shows_cards(&self) -> bool {
        self.cards.is_some()
    }

    /// Whether any window shows live: as cards, or in a hive card's zones.
    pub fn shows_previews(&self) -> bool {
        self.shows_cards() || self.miniature().is_some()
    }

    /// The windows the surface shows, by id: its window rows, then the open
    /// members in a hive card's zones.
    pub fn previewed_windows(&self) -> Vec<u64> {
        let rows = self.rows.iter().filter_map(|row| match row {
            FlyoutRow::Window { id, .. } => Some(*id),
            _ => None,
        });
        let zones = self.miniature().into_iter().flat_map(|(miniature, _)| {
            miniature.zones.iter().filter_map(|zone| zone.window)
        });
        let mut windows: Vec<u64> = rows.collect();
        for window in zones {
            if !windows.contains(&window) {
                windows.push(window);
            }
        }
        windows
    }

    /// Take each previewed window as its thumbnail shows it, by window id; a
    /// window left out shows its icon or its plate. Returns whether any
    /// changed.
    pub fn set_sources(&mut self, sources: Vec<(u64, PreviewSource)>) -> bool {
        let changed = self.sources != sources;
        self.sources = sources;
        changed
    }

    /// A minimized window's image now shows: the cards' title rows grow for
    /// "Minimized". Returns whether they grew; a hive card has none.
    pub fn grow_for_minimized(&mut self) -> bool {
        if !self.shows_cards() || self.grown.words {
            return false;
        }
        self.grown = self.grown.with(CardRows { words: true, toolbar: false });
        true
    }

    /// Where each live thumbnail goes, by window id, in window DIPs.
    pub fn thumbnails(&self, scale: DpiScale) -> Vec<(u64, LogicalRect)> {
        if self.cards.is_none() {
            return self.zone_thumbnails(scale);
        }
        self.boxes()
            .into_iter()
            .filter_map(|(index, card)| match &self.rows[index] {
                FlyoutRow::Window { id, .. } => {
                    let source = self.source_of(*id)?;
                    Some((*id, thumbnail_fit(well_of(card), source, scale)))
                }
                _ => None,
            })
            .collect()
    }

    /// The size window `id` shows at, while it shows live.
    pub(super) fn source_of(&self, id: u64) -> Option<LogicalSize> {
        self.sources
            .iter()
            .find(|(window, _)| *window == id)
            .map(|(_, source)| source.size)
    }

    /// Whether the card of row `index` shows DWM's image of a minimized
    /// window.
    pub(super) fn shows_minimized(&self, index: usize) -> bool {
        let Some(FlyoutRow::Window { id, .. }) = self.rows.get(index) else {
            return false;
        };
        self.sources
            .iter()
            .any(|(window, source)| window == id && source.minimized)
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::cards::{CardLayout, PreviewSource};
    use super::super::flyout::WindowFlyout;
    use super::super::rows::FlyoutRow;
    use crate::config::BarStyle;
    use crate::locale::Catalog;
    use crate::render::{DpiScale, LogicalSize};

    fn window(id: u64) -> FlyoutRow {
        FlyoutRow::Window {
            id,
            own_icon: None,
            icon: None,
            initial: 'N',
            title: format!("Window {id}"),
            active: false,
            hung: false,
            closable: true,
            badge: Default::default(),
            card: Default::default(),
        }
    }

    fn source(minimized: bool) -> PreviewSource {
        PreviewSource { size: LogicalSize { width: 800.0, height: 600.0 }, minimized }
    }

    #[test]
    fn a_minimized_card_grows_the_title_rows_and_says_so_only_on_its_own_card() {
        let rows = vec![window(1), window(2)];
        let mut preview = WindowFlyout::preview(rows, BarStyle::Premium, None, CardLayout::Row, Catalog::english());
        assert!(!preview.grown.words);
        preview.set_sources(vec![(1, source(false)), (2, source(true))]);
        assert!(!preview.grown.words, "nothing grows before DWM's image registers");
        assert!(preview.grow_for_minimized());
        assert!(preview.grown.words);
        assert!(!preview.grow_for_minimized(), "grown once");
        assert!(!preview.shows_minimized(0) && preview.shows_minimized(1));
        preview.set_sources(vec![(1, source(false))]);
        assert!(preview.grown.words, "the panel never shrinks under the pointer");
        assert!(!preview.shows_minimized(1), "a window refused since shows its icon");
        let scale = DpiScale::from_dots_per_inch(96);
        assert_eq!(preview.thumbnails(scale).iter().map(|(id, _)| *id).collect::<Vec<_>>(), [1]);
        assert_eq!(preview.previewed_windows(), [1, 2]);
    }
}
