//! The live thumbnails in the window list surface's cards. Before each draw,
//! the surface learns each shown window's visible size in its own DIPs (a
//! minimized window, or one whose frame cannot be read, shows its icon
//! instead) and the windows it shows are captured with their generations;
//! after it, each card's thumbnail is registered, moved, or dropped to match.
//! Nothing is registered while the surface is hidden, and nothing shows until
//! the panel has arrived, since a thumbnail cannot fade or slide with it.

// -- Crate Imports --
use super::AppState;
use crate::platform::{ForeignWindow, ScreenRectangle, ThumbnailLink};
use crate::render::{DpiScale, LogicalRect, LogicalSize};
use crate::ui::FlyoutRow;

impl AppState {
    /// Before a draw: the shown windows, captured, and their sizes for the
    /// cards.
    pub(super) fn capture_flyout_windows(&mut self, dpi: u32) {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let Some(flyout) = &mut self.flyout.flyout else {
            return;
        };
        let ids: Vec<u64> = flyout
            .rows()
            .iter()
            .filter_map(|row| match row {
                FlyoutRow::Window { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        let model = &self.windows.model;
        let entries: Vec<_> = ids
            .iter()
            .filter_map(|id| model.entry(*id as isize))
            .collect();
        self.flyout.shown = entries
            .iter()
            .map(|entry| (entry.window(), entry.generation))
            .collect();
        if !flyout.shows_cards() {
            return;
        }
        let refused = &self.flyout.preview.refused;
        let sources = entries
            .iter()
            .filter(|entry| !entry.reading.flags.minimized)
            .filter(|entry| !refused.contains(&(entry.bits() as u64)))
            .filter_map(|entry| {
                let part = entry.window().visible_part()?;
                let size = LogicalSize {
                    width: scale.physical_to_logical(part.width()),
                    height: scale.physical_to_logical(part.height()),
                };
                (size.width >= 1.0 && size.height >= 1.0).then_some((entry.bits() as u64, size))
            })
            .collect();
        flyout.set_sources(sources);
    }

    /// The window the surface showed as `id`, while it is still that window.
    pub(super) fn shown_window(&self, id: u64) -> Option<ForeignWindow> {
        let (window, generation) = self
            .flyout
            .shown
            .iter()
            .find(|(window, _)| window.bits() as u64 == id)?;
        let same = self
            .windows
            .model
            .entry_of(*window)
            .is_some_and(|entry| entry.generation == *generation);
        (same && window.is_alive()).then_some(*window)
    }

    /// After a draw: each card's thumbnail registered, placed, shown once the
    /// panel has arrived, and dropped when its card is gone.
    pub(super) fn sync_thumbnails(&mut self) {
        let instance = &mut self.flyout;
        let Some(flyout) = instance.flyout.as_ref().filter(|_| instance.visible) else {
            instance.thumbnails.clear();
            return;
        };
        let scale = DpiScale::from_dots_per_inch(instance.handle.dpi());
        let wanted = flyout.thumbnails(scale);
        instance
            .thumbnails
            .retain(|(id, _)| wanted.iter().any(|(kept, _)| kept == id));
        let mut refused = false;
        for (id, rect) in wanted {
            if !instance.thumbnails.iter().any(|(linked, _)| *linked == id) {
                let source = instance
                    .shown
                    .iter()
                    .find(|(window, _)| window.bits() as u64 == id)
                    .map(|(window, _)| *window);
                match source.and_then(|source| ThumbnailLink::register(instance.handle, source)) {
                    Some(link) => instance.thumbnails.push((id, link)),
                    None => {
                        instance.preview.refused.push(id);
                        refused = true;
                        continue;
                    }
                }
            }
            let shown = instance.preview.motion.thumbnails_show();
            if let Some((_, link)) = instance.thumbnails.iter().find(|(linked, _)| *linked == id) {
                link.show(shown.then(|| physical(rect, scale)));
            }
        }
        // A card whose thumbnail DWM refused shows its icon instead.
        if refused {
            self.place_and_draw_flyout();
        }
    }
}

/// A rect in the surface's DIPs, in its client pixels.
fn physical(rect: LogicalRect, scale: DpiScale) -> ScreenRectangle {
    ScreenRectangle {
        left: scale.logical_to_physical(rect.left),
        top: scale.logical_to_physical(rect.top),
        right: scale.logical_to_physical(rect.right),
        bottom: scale.logical_to_physical(rect.bottom),
    }
}
