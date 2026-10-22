//! What Start lets go of when it hides. Start, the bars, the window list
//! surface, the status panel and Settings draw from the device's one image
//! cache, and an app's icon at a given pixel size has the same key wherever
//! it shows. A hide drops only the keys Start's view asked for since it
//! showed, and of those never one another surface still draws: an image
//! evicted from under a bar draws as loading until the worker brings it back.

// -- Crate Imports --
use super::AppState;
use crate::render::DpiScale;
use crate::ui::{StatusImage, StatusPanel};

/// The keys of `asked` that are not in `keep`.
pub(super) fn start_leftovers(asked: &[u64], keep: &[u64]) -> Vec<u64> {
    asked.iter().copied().filter(|key| !keep.contains(key)).collect()
}

fn status_image_key(image: &StatusImage) -> u64 {
    match image {
        StatusImage::Art { key, .. } => *key,
        StatusImage::Icon(request) => request.key,
    }
}

impl AppState {
    /// Start hides: let go of the icons its view asked for since it showed,
    /// but the first page's, the page it shows, and every one another
    /// surface draws. The bars' keys must be current: a window opened while
    /// Start showed has its icon there.
    pub(super) fn trim_icons(&mut self) {
        let scale = DpiScale::from_dots_per_inch(self.start.dpi);
        let mut keep = self.icons.first_page.clone();
        keep.extend(self.start.start.wanted_icons(scale).iter().map(|request| request.key));
        keep.extend(self.keys_drawn_elsewhere());
        let asked = std::mem::take(&mut self.icons.start_asked);
        self.render_device.drop_images(&start_leftovers(&asked, &keep));
    }

    /// The image keys the bars, the open window list surface, the open
    /// status panel, the badges and Settings draw.
    fn keys_drawn_elsewhere(&self) -> Vec<u64> {
        let mut keys = self.windows.bar_icon_keys.clone();
        let mut status = Vec::new();
        for bar in &self.bars {
            let scale = DpiScale::from_dots_per_inch(bar.dpi);
            status.extend(bar.bar.wanted_status_images(scale));
            keys.extend(bar.bar.wanted_tray_pictures(scale).into_iter().map(|(.., key)| key));
        }
        if let (true, Some(flyout), Some((opened_on, _))) = (self.flyout.visible, &self.flyout.flyout, self.flyout.opened_for) {
            if let Some(bar) = self.bars.iter().find(|bar| bar.handle == opened_on) {
                let scale = DpiScale::from_dots_per_inch(bar.dpi);
                keys.extend(flyout.wanted_icons(scale).iter().map(|request| request.key));
            }
        }
        if self.status_flyout.visible {
            let scale = DpiScale::from_dots_per_inch(self.status_flyout.handle.dpi());
            match &self.status_flyout.panel {
                Some(StatusPanel::QuickSettings(panel)) => status.extend(panel.wanted_images(scale)),
                Some(StatusPanel::Media(panel)) => status.extend(panel.wanted_images(scale)),
                Some(StatusPanel::Tray(panel)) => keys.extend(panel.wanted_pictures(scale).into_iter().map(|(.., key)| key)),
                Some(StatusPanel::Calendar(_)) | None => {}
            }
        }
        keys.extend(status.iter().map(status_image_key));
        let badges = &self.tray.badges;
        keys.extend(badges.held.iter().chain(&badges.thumb_held).map(|(key, _)| *key));
        if let Some(instance) = &self.settings_app.instance {
            keys.extend(instance.view.wanted_pictures().iter().map(|request| request.key));
        }
        keys
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::start_leftovers;

    #[test]
    fn only_what_start_alone_asked_for_is_let_go() {
        let (shown, on_bars) = ([2], [3]);
        let keep: Vec<u64> = shown.iter().chain(&on_bars).copied().collect();
        assert_eq!(start_leftovers(&[1, 2, 3, 4], &keep), [1, 4], "a key a bar draws stays");
    }

    #[test]
    fn a_key_start_never_asked_for_is_never_let_go() {
        assert!(!start_leftovers(&[1, 2, 3, 4], &[2, 3]).contains(&9), "a tray picture's key");
        assert!(start_leftovers(&[], &[2]).is_empty(), "nothing asked, nothing let go");
    }
}
