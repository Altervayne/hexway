//! The windows a surface previews live and where each thumbnail goes: a
//! preview's cards, each in its well, and a hive card's open members, each in
//! its zone of the miniature. The application hands back each window's size
//! as its thumbnail shows it, which also sets its card's width; a window it
//! leaves out shows its icon on the widest card and the plain plate in a
//! zone. A card whose window shows DWM's image from
//! when it minimized says so under its title, which grows the title rows as
//! the progress words do, once that image has registered: a window that
//! started minimized has none and leaves the rows as they were.

// -- Crate Imports --
use super::card_toolbar::toolbar_width;
use super::cards::{CardRows, PreviewSource, card_thumbnail, card_width, least_card_width, well_of};
use super::flyout::WindowFlyout;
use super::rows::FlyoutRow;
use crate::render::{DpiScale, LogicalPoint, LogicalRect, LogicalSize};

impl WindowFlyout {
    /// Whether the windows show as cards.
    pub fn shows_cards(&self) -> bool {
        self.cards.is_some()
    }

    /// The window whose card is under `position`, in window DIPs, by id;
    /// none in a list or a hive card.
    pub fn card_window_at(&self, position: LogicalPoint) -> Option<u64> {
        self.cards.as_ref()?;
        let (index, _) = self.hit(position)?;
        match self.rows.get(index)? {
            FlyoutRow::Window { id, .. } => Some(*id),
            _ => None,
        }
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

    /// Take each previewed window as its thumbnail shows it, by window id,
    /// its size read at `scale`; a window left out shows its icon or its
    /// plate. Returns whether any changed.
    pub fn set_sources(&mut self, sources: Vec<(u64, PreviewSource)>, scale: DpiScale) -> bool {
        let changed = self.sources != sources || self.sources_scale != scale;
        self.sources = sources;
        self.sources_scale = scale;
        changed
    }

    /// Each card's width, in the order of the window rows: its window's
    /// shape, or the widest card for a window that shows its icon; held
    /// since the surface showed, so no card changes width under the pointer
    /// and a window resized since letterboxes in its card until the next
    /// preview.
    pub(super) fn card_widths(&self) -> Vec<f32> {
        self.rows
            .iter()
            .filter_map(|row| match row {
                FlyoutRow::Window { id, card, .. } => {
                    let held = self.held_widths.iter().flatten().find(|(window, _)| window == id);
                    let least = least_card_width(toolbar_width(card.buttons.len()));
                    Some(held.map_or_else(|| card_width(self.source_of(*id), least, self.sources_scale), |(_, width)| *width))
                }
                _ => None,
            })
            .collect()
    }

    /// The surface has shown: hold each card's width for as long as it
    /// stays open. A window that comes later takes its own.
    pub fn hold_card_widths(&mut self) {
        if self.held_widths.is_some() || !self.shows_cards() {
            return;
        }
        let ids = self.rows.iter().filter_map(|row| match row {
            FlyoutRow::Window { id, .. } => Some(*id),
            _ => None,
        });
        self.held_widths = Some(ids.zip(self.card_widths()).collect());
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
                    Some((*id, card_thumbnail(well_of(card), source, scale)))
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
        let scale = DpiScale::from_dots_per_inch(96);
        preview.set_sources(vec![(1, source(false)), (2, source(true))], scale);
        assert!(!preview.grown.words, "nothing grows before DWM's image registers");
        assert!(preview.grow_for_minimized());
        assert!(preview.grown.words);
        assert!(!preview.grow_for_minimized(), "grown once");
        assert!(!preview.shows_minimized(0) && preview.shows_minimized(1));
        preview.set_sources(vec![(1, source(false))], scale);
        assert!(preview.grown.words, "the panel never shrinks under the pointer");
        assert!(!preview.shows_minimized(1), "a window refused since shows its icon");
        assert_eq!(preview.thumbnails(scale).iter().map(|(id, _)| *id).collect::<Vec<_>>(), [1]);
        assert_eq!(preview.previewed_windows(), [1, 2]);
    }

    fn sized(width: f32, height: f32) -> PreviewSource {
        PreviewSource { size: LogicalSize { width, height }, minimized: false }
    }

    #[test]
    fn the_cards_keep_their_widths_once_shown_and_their_thumbnails_are_the_cards_own_fit() {
        use super::super::cards::{card_thumbnail, well_of};
        let rows = vec![window(1), window(2)];
        let mut preview = WindowFlyout::preview(rows, BarStyle::Premium, None, CardLayout::Row, Catalog::english());
        let scale = DpiScale::from_dots_per_inch(144);
        preview.set_sources(vec![(1, sized(1600.0, 900.0)), (2, sized(1024.0, 768.0))], scale);
        let widths = preview.card_widths();
        for width in &widths {
            let pixels = width * 1.5;
            assert!((pixels - pixels.round()).abs() < 0.01, "{width} on whole pixels at 150 percent");
        }
        let boxes = preview.boxes();
        for (id, hole) in preview.thumbnails(scale) {
            let card = boxes[id as usize - 1].1;
            let source = preview.source_of(id).expect("shown live");
            assert_eq!(hole, card_thumbnail(well_of(card), source, scale), "{id}: the card's own fit");
        }
        preview.hold_card_widths();
        preview.set_sources(vec![(1, sized(600.0, 1200.0)), (2, sized(1024.0, 768.0))], scale);
        assert_eq!(preview.card_widths(), widths, "a window resized since keeps its card");
        let card = preview.boxes()[0].1;
        let hole = preview.thumbnails(scale)[0].1;
        assert!(hole.left >= card.left && hole.right <= card.right, "it letterboxes in it");
        preview.set_rows(vec![window(1), window(2), window(3)]);
        preview.set_sources(vec![(3, sized(600.0, 1200.0))], scale);
        assert_eq!(preview.card_widths()[..2], widths[..], "the shown cards hold");
        assert_eq!(preview.card_widths()[2], 168.0, "a window come since takes its own shape");
    }

    #[test]
    fn a_mixed_row_of_cards_takes_each_window_s_shape_and_fills_every_well() {
        let rows = vec![window(1), window(2), window(3), window(4)];
        let mut preview = WindowFlyout::preview(rows, BarStyle::Premium, None, CardLayout::Row, Catalog::english());
        assert_eq!(preview.card_widths(), [224.0; 4], "the widest cards before any size is known");
        for dots in [96, 120, 144, 168, 192, 240] {
            let scale = DpiScale::from_dots_per_inch(dots);
            let sources = vec![(1, sized(1600.0, 900.0)), (2, sized(1024.0, 768.0)), (3, sized(600.0, 1200.0))];
            preview.set_sources(sources, scale);
            let widths = preview.card_widths();
            assert!(widths[1] < widths[0] && widths[2] == 168.0 && widths[3] == 224.0, "{dots} {widths:?}");
            let panel = preview.panel_size();
            assert!((panel.width - (16.0 + widths.iter().sum::<f32>() + 24.0)).abs() < 0.01, "{dots}");
            let boxes = preview.boxes();
            for (id, hole) in preview.thumbnails(scale) {
                let card = boxes[id as usize - 1].1;
                assert!((hole.top - (card.top + 10.0)).abs() <= scale.device_pixel(), "{dots} {id}");
                if id < 3 {
                    let bands = (hole.left - card.left - 10.0, card.right - 10.0 - hole.right);
                    assert!(bands.0.abs() <= scale.device_pixel() && bands.1.abs() <= scale.device_pixel(), "{dots} {id} {bands:?}");
                }
            }
            let narrow = boxes[2].1;
            let close = super::super::cards::close_of(narrow);
            let middle = crate::render::LogicalPoint { x: (close.left + close.right) / 2.0, y: (close.top + close.bottom) / 2.0 };
            assert_eq!(preview.hit(middle), Some((2, true)), "the close button follows its card");
        }
    }
}
