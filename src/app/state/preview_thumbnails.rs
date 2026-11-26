//! The live thumbnails in the window list surface: a preview's cards and a
//! hive card's zones. Before each draw, the surface learns the size each
//! shown window's thumbnail shows it at, in its own DIPs: its visible frame,
//! or the frame a minimized window restores to while minimized previews are
//! on. A window that asks not to be captured, a minimized one with them off,
//! or one whose frame cannot be read, shows its icon or its zone's plate
//! instead. The windows it shows are captured with their generations; after
//! the draw, each thumbnail is registered, moved, or dropped to match, and one
//! DWM refuses (a minimized window it keeps no image of) is drawn without. A
//! minimized window's registered link carries the size of DWM's image of it,
//! which then lays out its card, and only then do the cards say "Minimized".
//! Nothing is registered while the surface is hidden, and nothing shows until
//! the panel has arrived, since a thumbnail cannot fade or slide with it.

// -- Crate Imports --
use super::AppState;
use crate::platform::{ForeignWindow, ScreenRectangle, ThumbnailLink};
use crate::render::{DpiScale, LogicalRect, LogicalSize};
use crate::ui::{PreviewSource, WindowFlyout};

impl AppState {
    /// Before a draw: the shown windows, captured, and their sizes for the
    /// cards and zones.
    pub(super) fn capture_flyout_windows(&mut self, dpi: u32) {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let minimized_previews = self.settings.effective.window_list.minimized_previews;
        let Some(flyout) = &mut self.flyout.flyout else {
            return;
        };
        let model = &self.windows.model;
        let entries: Vec<_> = flyout
            .previewed_windows()
            .into_iter()
            .filter_map(|id| model.entry(id as isize))
            .collect();
        self.flyout.shown = entries
            .iter()
            .map(|entry| (entry.window(), entry.generation))
            .collect();
        if !flyout.shows_previews() {
            return;
        }
        let (refused, links) = (&self.flyout.preview.refused, &self.flyout.thumbnails);
        let sources = entries
            .iter()
            .filter(|entry| !refused.contains(&(entry.bits() as u64)))
            .filter_map(|entry| {
                let id = entry.bits() as u64;
                let frame = entry.window().preview_frame()?;
                let image = links.iter().find(|(linked, _)| *linked == id).and_then(|(_, link)| link.image_size());
                let (width, height) = shown_size((frame.width, frame.height), frame.minimized, image);
                let size = LogicalSize {
                    width: scale.physical_to_logical(width),
                    height: scale.physical_to_logical(height),
                };
                let shown = shows_frame(minimized_previews, frame.minimized)
                    && size.width >= 1.0
                    && size.height >= 1.0;
                let source = PreviewSource { size, minimized: frame.minimized };
                shown.then_some((id, source))
            })
            .collect();
        flyout.set_sources(sources, scale);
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

    /// After a draw: each card's or zone's thumbnail registered, placed,
    /// shown once the panel has arrived, and dropped when its card or zone is
    /// gone.
    pub(super) fn sync_thumbnails(&mut self) {
        self.keep_peek_on_shown();
        let minimized = self.settings.effective.window_list.minimized_previews;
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
        let (mut refused, mut resized, mut minimized_shown) = (false, false, false);
        for (id, rect) in wanted {
            if !instance.thumbnails.iter().any(|(linked, _)| *linked == id) {
                let source = instance
                    .shown
                    .iter()
                    .find(|(window, _)| window.bits() as u64 == id)
                    .map(|(window, _)| *window);
                let registered = source
                    .and_then(|source| ThumbnailLink::register(instance.handle, source, minimized));
                match (registered, source) {
                    (Some(link), Some(source)) => {
                        if let Some(image) = link.image_size() {
                            minimized_shown = true;
                            let guess = source.preview_frame().map(|frame| (frame.width, frame.height));
                            resized |= image_differs(guess, image);
                        }
                        instance.thumbnails.push((id, link));
                    }
                    _ => {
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
        // A card whose thumbnail DWM refused shows its icon instead, and a
        // zone its plate; a minimized window's card is sized again by DWM's
        // image of it, and says "Minimized" once one shows.
        let grew = minimized_shown && instance.flyout.as_mut().is_some_and(WindowFlyout::grow_for_minimized);
        if refused || resized || grew {
            self.place_and_draw_flyout();
        }
    }
}

/// Whether a window shows live: a minimized one only while minimized
/// previews are on.
fn shows_frame(minimized_previews: bool, minimized: bool) -> bool {
    minimized_previews || !minimized
}

/// The size a window's thumbnail is laid out for, in physical pixels: the
/// size of DWM's image of a minimized window once registered, else `guess`.
fn shown_size(guess: (i32, i32), minimized: bool, image: Option<(i32, i32)>) -> (i32, i32) {
    image.filter(|_| minimized).unwrap_or(guess)
}

/// Whether DWM's image of a minimized window differs from the size its card
/// was first laid out for: a snapped window, or a maximized one's overhang.
fn image_differs(guess: Option<(i32, i32)>, image: (i32, i32)) -> bool {
    guess != Some(image)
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{image_differs, shown_size, shows_frame};

    #[test]
    fn a_minimized_window_shows_live_only_while_minimized_previews_are_on() {
        assert!(shows_frame(true, true));
        assert!(shows_frame(true, false));
        assert!(shows_frame(false, false), "a window in view always shows");
        assert!(!shows_frame(false, true));
    }

    #[test]
    fn a_minimized_card_takes_the_size_of_dwm_s_image_once_registered() {
        let placement = (1216, 800);
        assert_eq!(shown_size(placement, true, None), placement, "the first guess");
        assert_eq!(shown_size(placement, true, Some((960, 1392))), (960, 1392), "a snapped window");
        assert_eq!(shown_size(placement, false, Some((960, 1392))), placement, "restored since");
        assert!(image_differs(Some(placement), (960, 1392)));
        assert!(image_differs(Some((2560, 1392)), (2576, 1408)), "a maximized window's overhang");
        assert!(image_differs(None, (960, 1392)));
        assert!(!image_differs(Some(placement), placement), "no second layout");
    }
}
