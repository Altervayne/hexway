//! What a window's preview card carries from the badge book beside its
//! badges: the words its app gave its overlay, shown only while the overlay
//! itself would show, and the buttons it added under its preview, the
//! hidden ones left out. A toolbar belongs to a window by its handle bits and
//! process, as a badge does. A button's icon is decoded through the imagery
//! worker at each bar's exact size for its 16 DIP box, and a list's image is
//! put on the device as the app drew it, each under its toolbar's change, so
//! a newer set never shows an older picture; what becomes of them is kept in
//! `badge_pictures`. A click goes to the window's
//! app as the taskbar's does.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery::Priority;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use super::badge_view::overlays_hidden;
use crate::app::windows::badge_rules::{badge_of, is_entry};
use crate::platform::{ForeignWindow, ImagePixels, TrayIconCopy, press_thumb_button};
use crate::render::DpiScale;
use crate::tray::{BUTTON_DISABLED, BUTTON_DISMISSES, BUTTON_HIDDEN, BUTTON_NO_PLATE, BUTTON_SHOWS_ONLY, ThumbBar, ThumbButton};
use crate::ui::{ThumbButtonShown, ThumbPicture, WindowCard, thumb_image_key, thumb_picture_key};

/// A toolbar button's picture's side, in DIPs.
const PICTURE: f32 = 16.0;

/// The picture `button`, at `slot` of `bar` in the take `epoch`, shows: its
/// icon first, else its image when the list holds it.
fn picture_of(button: &ThumbButton<Arc<TrayIconCopy>>, slot: usize, bar: &ThumbBar<Arc<TrayIconCopy>>, epoch: u64) -> Option<ThumbPicture> {
    if button.icon.is_some() {
        return Some(ThumbPicture::Icon { epoch, sequence: bar.sequence, slot: slot as u32 });
    }
    let index = button.image?;
    let held = bar.strip.as_ref().is_some_and(|strip| (index as usize) < strip.images.len());
    held.then(|| ThumbPicture::Image(thumb_image_key(epoch, bar.sequence, index)))
}

/// `bar`'s buttons as a card shows them, the hidden ones left out.
fn shown_buttons(bar: &ThumbBar<Arc<TrayIconCopy>>, epoch: u64) -> Vec<ThumbButtonShown> {
    let flag = |button: &ThumbButton<_>, flag: u32| button.flags & flag != 0;
    bar.buttons
        .iter()
        .enumerate()
        .filter(|(_, button)| !flag(button, BUTTON_HIDDEN))
        .map(|(slot, button)| ThumbButtonShown {
            id: button.id,
            picture: picture_of(button, slot, bar, epoch),
            tip: button.tip.as_ref().map(|tip| tip.as_str().to_owned()),
            disabled: flag(button, BUTTON_DISABLED),
            plate: !flag(button, BUTTON_NO_PLATE),
            interactive: !flag(button, BUTTON_SHOWS_ONLY),
            dismiss: flag(button, BUTTON_DISMISSES),
        })
        .collect()
}

impl AppState {
    /// What the preview card of the window with `bits` carries beside its
    /// badges.
    pub(in crate::app::state) fn window_card(&self, bits: isize) -> WindowCard {
        let Some(entry) = self.windows.model.entry(bits) else {
            return WindowCard::default();
        };
        let book = &self.tray.badges.book;
        let hidden = overlays_hidden(self.status.quiet.calm, self.tray.badges.overlays_hidden);
        let description = badge_of(entry, &book.records)
            .and_then(|record| record.overlay.as_ref())
            .and_then(|overlay| overlay.description.as_ref())
            .filter(|_| !hidden)
            .map(|text| text.as_str().to_owned());
        let bar = book.thumb_bars.iter().find(|bar| is_entry(entry, bar.window, bar.process));
        WindowCard { description, buttons: bar.map(|bar| shown_buttons(bar, book.role_epoch)).unwrap_or_default() }
    }

    /// Ask for every toolbar icon the book holds at each of `scales` that the
    /// device lacks and no request is out for, and put on the device every
    /// image of a list a button shows.
    pub(in crate::app::state) fn request_thumb_pictures(&mut self, scales: &[u32]) {
        let side = &mut self.tray.badges;
        let epoch = side.book.role_epoch;
        let device = &self.render_device;
        let mut jobs = Vec::new();
        for bar in &side.book.thumb_bars {
            for (slot, button) in bar.buttons.iter().enumerate() {
                match (&button.icon, picture_of(button, slot, bar, epoch)) {
                    (Some(copy), Some(picture)) => {
                        for dpi in scales {
                            let pixels = DpiScale::from_dots_per_inch(*dpi).logical_to_physical(PICTURE).max(1) as u32;
                            let key = thumb_picture_key(picture, pixels);
                            if !device.holds_image(key) && !side.thumb_asked.contains(&key) && !jobs.iter().any(|(job, _): &(ImageryJob, u64)| job.key == key) {
                                jobs.push((ImageryJob { key, work: ImageryWork::ThumbPicture { copy: Arc::clone(copy), pixels } }, bar.sequence));
                            }
                        }
                    }
                    (None, Some(ThumbPicture::Image(key))) if !device.holds_image(key) => {
                        let strip = bar.strip.as_ref().zip(button.image);
                        let image = strip.and_then(|(strip, index)| Some((strip, strip.images.get(index as usize)?)));
                        if let Some(pixels) = image.and_then(|(strip, bytes)| ImagePixels::new(strip.width, strip.height, bytes.to_vec())) {
                            if device.upload_image(key, &pixels).is_ok() {
                                side.thumb_held.push((key, bar.sequence));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        let Some(imagery) = &mut self.workers.imagery else {
            return;
        };
        for (job, sequence) in jobs {
            let key = job.key;
            if imagery.ask(job, Priority::Bar) {
                side.thumb_asked.push(key);
                side.thumb_held.push((key, sequence));
            }
        }
    }

    /// The picture under `key` was answered, on the device or not: whether
    /// a toolbar asked for it.
    pub(in crate::app::state) fn thumb_picture_answered(&mut self, key: u64) -> bool {
        let asked = &mut self.tray.badges.thumb_asked;
        let before = asked.len();
        asked.retain(|held| *held != key);
        before != asked.len()
    }

    /// The person clicked the toolbar button `id` under `window`'s preview.
    pub(in crate::app::state) fn press_thumb_button(&self, window: ForeignWindow, id: u32) {
        press_thumb_button(window, id);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{picture_of, shown_buttons};
    use crate::platform::TrayIconCopy;
    use crate::tray::{ImageStrip, ProcessStamp, ThumbBar, ThumbButton};
    use crate::ui::{ThumbPicture, thumb_image_key};
    use std::sync::Arc;

    fn button(id: u32, icon: bool, image: Option<u32>, flags: u32) -> ThumbButton<Arc<TrayIconCopy>> {
        ThumbButton { id, image, icon: icon.then(|| Arc::new(TrayIconCopy::for_test())), tip: None, flags }
    }

    fn bar(buttons: Vec<ThumbButton<Arc<TrayIconCopy>>>, images: usize) -> ThumbBar<Arc<TrayIconCopy>> {
        let strip = ImageStrip { width: 16, height: 16, images: (0..images).map(|_| Arc::from(vec![0u8; 1024])).collect() };
        ThumbBar { window: 1, process: ProcessStamp { id: 1, started: 1 }, buttons, strip: Some(Arc::new(strip)), sequence: 9 }
    }

    #[test]
    fn an_icon_wins_then_an_image_the_list_holds_then_nothing() {
        let held = bar(vec![button(1, true, Some(0), 0), button(2, false, Some(1), 0), button(3, false, Some(5), 0), button(4, false, None, 0)], 2);
        let pictures: Vec<_> = held.buttons.iter().enumerate().map(|(slot, shown)| picture_of(shown, slot, &held, 3)).collect();
        assert_eq!(pictures[0], Some(ThumbPicture::Icon { epoch: 3, sequence: 9, slot: 0 }));
        assert_eq!(pictures[1], Some(ThumbPicture::Image(thumb_image_key(3, 9, 1))));
        assert_eq!((pictures[2], pictures[3]), (None, None), "past the list, or none given");
        let edge = button(5, false, Some(2), 0);
        assert_eq!(picture_of(&edge, 0, &held, 3), None, "an index equal to the list's length is past it");
        let last = button(6, false, Some(1), 0);
        assert!(picture_of(&last, 0, &held, 3).is_some(), "the last image");
    }

    #[test]
    fn hidden_buttons_are_left_out_and_each_flag_reads_as_the_card_needs() {
        let flagged = bar(vec![button(1, true, None, 0x1 | 0x2), button(2, true, None, 0x8), button(3, true, None, 0x4 | 0x10)], 0);
        let shown = shown_buttons(&flagged, 1);
        assert_eq!(shown.iter().map(|button| button.id).collect::<Vec<_>>(), [1, 3]);
        assert!(shown[0].disabled && shown[0].dismiss && shown[0].plate && shown[0].interactive);
        assert!(!shown[1].plate && !shown[1].interactive && !shown[1].disabled);
        assert_eq!(shown[1].picture, Some(ThumbPicture::Icon { epoch: 1, sequence: 9, slot: 2 }), "its own place, the hidden one counted");
    }
}
