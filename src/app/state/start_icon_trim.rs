//! What Start lets go of when it hides. Start, the bars, the window list
//! surface, the status panel, the quick ring and Settings draw from the
//! device's one image cache, and an app's icon at a given pixel size has the
//! same key wherever it shows. A hide drops only the keys Start's view asked for since it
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

/// The image keys each surface draws as Start hides, surface by surface.
struct DrawnKeys {
    /// Start's first page and the page it shows.
    start: Vec<u64>,
    /// The bars' icons and pictures, their tray pictures and status images.
    bars: Vec<u64>,
    /// The open window list surface's rows.
    flyout: Vec<u64>,
    /// The open status panel's images and tray pictures.
    panel: Vec<u64>,
    /// The badge and toolbar pictures held for the bars and previews.
    badges: Vec<u64>,
    /// The settings window's pictures.
    settings: Vec<u64>,
    /// The open quick ring's pictures.
    ring: Vec<u64>,
}

/// What a hide keeps: every key any surface draws.
fn kept_keys(drawn: &DrawnKeys) -> Vec<u64> {
    let DrawnKeys { start, bars, flyout, panel, badges, settings, ring } = drawn;
    [&start[..], &bars[..], &flyout[..], &panel[..], &badges[..], &settings[..], &ring[..]].concat()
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
    /// surface draws, with the asks for them still waiting. The bars' keys
    /// must be current: a window opened while Start showed has its icon
    /// there.
    pub(super) fn trim_icons(&mut self) {
        let keep = kept_keys(&self.drawn_keys());
        let asked = std::mem::take(&mut self.icons.start_asked);
        let leftovers = start_leftovers(&asked, &keep);
        self.render_device.drop_images(&leftovers);
        self.forget_icon_asks(&leftovers);
    }

    /// The image keys Start, the bars, the open window list surface, the open
    /// status panel, the badges, Settings and the open quick ring draw.
    fn drawn_keys(&self) -> DrawnKeys {
        let mut start = self.icons.first_page.clone();
        let start_scale = DpiScale::from_dots_per_inch(self.start.dpi);
        start.extend(self.start.start.wanted_icons(start_scale).iter().map(|request| request.key));
        let mut bars = self.windows.bar_icon_keys.clone();
        for bar in &self.bars {
            let scale = DpiScale::from_dots_per_inch(bar.dpi);
            bars.extend(bar.bar.wanted_status_images(scale).iter().map(status_image_key));
            bars.extend(bar.bar.wanted_tray_pictures(scale).into_iter().map(|(.., key)| key));
        }
        let mut panel = Vec::new();
        if self.status_flyout.visible {
            let scale = DpiScale::from_dots_per_inch(self.status_flyout.handle.dpi());
            match &self.status_flyout.panel {
                Some(StatusPanel::QuickSettings(shown)) => panel.extend(shown.wanted_images(scale).iter().map(status_image_key)),
                Some(StatusPanel::Media(shown)) => panel.extend(shown.wanted_images(scale).iter().map(status_image_key)),
                Some(StatusPanel::Tray(shown)) => panel.extend(shown.wanted_pictures(scale).into_iter().map(|(.., key)| key)),
                Some(StatusPanel::Calendar(_) | StatusPanel::History(_) | StatusPanel::Hexboard(_)) | None => {}
            }
        }
        let held = &self.tray.badges;
        let settings = self.settings_app.instance.as_ref().map(|instance| instance.view.wanted_pictures());
        DrawnKeys {
            start,
            bars,
            flyout: self.open_flyout_icon_keys(),
            panel,
            badges: held.held.iter().chain(&held.thumb_held).map(|(key, _)| *key).collect(),
            settings: settings.unwrap_or_default().iter().map(|request| request.key).collect(),
            ring: self.ring.pictures().to_vec(),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DrawnKeys, kept_keys, start_leftovers};

    #[test]
    fn a_key_any_surface_draws_is_kept_the_open_window_list_s_included() {
        let drawn = DrawnKeys {
            start: vec![2],
            bars: vec![3],
            flyout: vec![4],
            panel: vec![5],
            badges: vec![6],
            settings: vec![7],
            ring: vec![8],
        };
        let asked = [1, 2, 3, 4, 5, 6, 7, 8];
        assert_eq!(start_leftovers(&asked, &kept_keys(&drawn)), [1], "only what Start alone drew goes");
    }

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
