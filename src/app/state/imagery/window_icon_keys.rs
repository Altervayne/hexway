//! The keys the device holds window-own icons under. A window's icon is asked
//! for under a key that carries its revision. The older revision's image stays
//! on the device, and is drawn, until the newest key's answer arrives; then
//! the superseded keys go with their failed and unavailable marks, so they do
//! not pile up. An answer for a key no longer tracked (retired while in
//! flight, or its window gone) is dropped.

// -- Crate Imports --
use super::super::AppState;
use super::IconState;
use crate::app::windows::flyout_refresh::rebuilds_rows;
use crate::platform::ForeignWindow;
use crate::render::RenderDevice;
use crate::ui::{HeldRevision, IconOf, IconRequest, WindowFlyout};

/// A window-own icon's key with the window, revision and size it was asked
/// for, and in which order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Asked {
    bits: isize,
    process_id: u32,
    revision: u32,
    pixels: u32,
    key: u64,
    seq: u64,
    /// Its image is on the device.
    held: bool,
}

impl Asked {
    /// Whether `other` is for the same window at the same size.
    fn same_slot(&self, other: &Asked) -> bool {
        (self.bits, self.process_id, self.pixels) == (other.bits, other.process_id, other.pixels)
    }
}

/// The window-own icon keys asked for so far.
#[derive(Debug, Default)]
pub(in crate::app::state) struct WindowIconKeys {
    asked: Vec<Asked>,
    next: u64,
}

impl WindowIconKeys {
    /// Note the window-own icons among `wanted`. Returns the keys of the
    /// windows `tracked` no longer finds (by handle bits and process), now of
    /// no use.
    pub(in crate::app::state) fn note(&mut self, wanted: &[IconRequest], tracked: impl Fn(isize, u32) -> bool) -> Vec<u64> {
        for request in wanted {
            let IconOf::Window { bits, process_id, revision, .. } = request.of else {
                continue;
            };
            if self.asked.iter().any(|asked| asked.key == request.key) {
                continue;
            }
            self.next += 1;
            let seq = self.next;
            self.asked.push(Asked { bits, process_id, revision, pixels: request.pixels, key: request.key, seq, held: false });
        }
        let mut gone = Vec::new();
        self.asked.retain(|asked| {
            let there = tracked(asked.bits, asked.process_id);
            if !there {
                gone.push(asked.key);
            }
            there
        });
        gone
    }

    /// Whether `key` is one a window-own icon is still asked for under.
    pub(in crate::app::state) fn tracks(&self, key: u64) -> bool {
        self.asked.iter().any(|asked| asked.key == key)
    }

    /// The answer for `key` arrived, `uploaded` when its image is now on the
    /// device. When it is the newest asked for its window and size, returns
    /// the keys it supersedes, which are no longer tracked.
    pub(in crate::app::state) fn answered(&mut self, key: u64, uploaded: bool) -> Vec<u64> {
        let Some(at) = self.asked.iter().position(|asked| asked.key == key) else {
            return Vec::new();
        };
        self.asked[at].held = uploaded;
        let answered = self.asked[at];
        let newest = self.asked.iter().filter(|asked| asked.same_slot(&answered)).all(|asked| asked.seq <= answered.seq);
        if !newest {
            return Vec::new();
        }
        let mut superseded = Vec::new();
        self.asked.retain(|asked| {
            let older = asked.same_slot(&answered) && asked.key != key;
            if older {
                superseded.push(asked.key);
            }
            !older
        });
        superseded
    }

    /// For each size the window's icon is held at, the newest revision other
    /// than `revision`, the one now asked for, whose image the device holds
    /// at that size; by size.
    pub(in crate::app::state) fn earlier(&self, (bits, process_id): (isize, u32), revision: u32) -> Vec<HeldRevision> {
        let held = |asked: &&Asked| asked.held && asked.revision != revision && (asked.bits, asked.process_id) == (bits, process_id);
        let mut newest: Vec<(u64, HeldRevision)> = Vec::new();
        for asked in self.asked.iter().filter(held) {
            let found = HeldRevision { pixels: asked.pixels, revision: asked.revision };
            match newest.iter_mut().find(|(_, kept)| kept.pixels == asked.pixels) {
                Some(kept) if kept.0 < asked.seq => *kept = (asked.seq, found),
                Some(_) => {}
                None => newest.push((asked.seq, found)),
            }
        }
        let mut earlier: Vec<HeldRevision> = newest.into_iter().map(|(_, held)| held).collect();
        earlier.sort_by_key(|held| held.pixels);
        earlier
    }
}

impl AppState {
    /// `window`'s own icon as it is now, the revision still held drawn until
    /// the new one lands.
    pub(in crate::app::state) fn window_icon(&self, window: ForeignWindow) -> IconOf {
        match self.windows.model.icon_of(window) {
            IconOf::Window { bits, process_id, revision, .. } => IconOf::Window {
                bits,
                process_id,
                revision,
                earlier: self.icons.window_keys.earlier((bits, process_id), revision).into(),
            },
            other => other,
        }
    }

    /// Whether the open surface shows the own icon of the window with `bits`
    /// and rebuilds its rows when windows change, so a redraw repaints it.
    pub(in crate::app::state) fn shows_window_icon(&self, bits: isize) -> bool {
        let rebuilt = |flyout: &WindowFlyout| rebuilds_rows(flyout.kind(), flyout.picking().is_some());
        self.flyout.visible && self.flyout.flyout.as_ref().is_some_and(|flyout| rebuilt(flyout) && flyout.shows_window_icon(bits))
    }

    /// Let go of the icons under `keys`: their images, the marks that they
    /// will not come, and any ask still out for them.
    pub(in crate::app::state) fn retire_window_icons(&mut self, keys: &[u64]) {
        retire(&self.render_device, &mut self.icons, keys);
        self.forget_icon_asks(keys);
    }

    /// Let go of the asks for `keys` still waiting for the icon pack or a
    /// shell lane: no surface draws them any more.
    pub(in crate::app::state) fn forget_icon_asks(&mut self, keys: &[u64]) {
        if let (false, Some(imagery)) = (keys.is_empty(), &mut self.workers.imagery) {
            let forgotten = imagery.forget(keys);
            self.icons.in_flight.retain(|key| !forgotten.contains(key));
        }
    }
}

/// Drop the images under `keys` from `device`, with every mark and ask the UI
/// thread and the device keep for them.
fn retire(device: &RenderDevice, icons: &mut IconState, keys: &[u64]) {
    if keys.is_empty() {
        return;
    }
    device.drop_images(keys);
    device.forget_failed_images_of(keys);
    icons.unavailable.retain(|(key, _)| !keys.contains(key));
    icons.in_flight.retain(|key| !keys.contains(key));
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IconState, WindowIconKeys, retire};
    use crate::platform::ImagePixels;
    use crate::render::RenderDevice;
    use crate::ui::{IconOf, IconRequest};
    use std::time::Instant;

    #[test]
    fn retiring_drops_the_image_its_failed_mark_its_unavailable_note_and_its_ask() {
        let device = RenderDevice::new().expect("a render device");
        let pixels = ImagePixels::new(1, 1, vec![0; 4]).expect("one pixel");
        device.upload_image(5, &pixels).expect("uploaded");
        device.mark_image_failed(6);
        device.mark_image_failed(8);
        let mut icons = IconState::default();
        icons.unavailable.extend([(6, Instant::now()), (8, Instant::now())]);
        icons.in_flight.extend([6, 8]);
        retire(&device, &mut icons, &[5, 6]);
        assert!(!device.holds_image(5), "the image is dropped");
        assert!(!device.image_marked_failed(6), "its failed mark goes");
        assert_eq!(icons.unavailable.iter().map(|(key, _)| *key).collect::<Vec<_>>(), [8], "its unavailable note goes");
        assert_eq!(icons.in_flight, [8], "and an ask still out for it");
        assert!(device.image_marked_failed(8), "another key's mark stays");
    }

    /// A request whose key tells its window, revision and size apart.
    fn request(bits: isize, revision: u32, pixels: u32) -> IconRequest {
        let of = IconOf::Window { bits, process_id: 7, revision, earlier: Box::default() };
        IconRequest { key: (bits as u64) << 40 | u64::from(revision) << 16 | u64::from(pixels), of, pixels }
    }

    fn all(_: isize, _: u32) -> bool {
        true
    }

    #[test]
    fn the_old_key_stays_until_the_newest_answer_arrives_and_goes_with_it() {
        let mut keys = WindowIconKeys::default();
        assert!(keys.note(&[request(1, 0, 16), request(2, 0, 16)], all).is_empty());
        assert!(keys.answered(request(1, 0, 16).key, true).is_empty(), "the first answer supersedes nothing");
        assert_eq!(earlier_at(&keys, 1, 16), Some(0), "revision 0 is held while 1 is asked for");
        assert!(keys.note(&[request(1, 1, 16)], all).is_empty(), "asking again retires nothing");
        assert!(keys.tracks(request(1, 0, 16).key), "the old key is still tracked, so still drawn");
        assert_eq!(keys.answered(request(1, 1, 16).key, true), [request(1, 0, 16).key], "the new answer retires the old");
        assert!(!keys.tracks(request(1, 0, 16).key));
        assert!(keys.tracks(request(2, 0, 16).key), "another window keeps its key");
        assert_eq!(earlier_at(&keys, 2, 16), Some(1));
        assert_eq!(earlier_at(&keys, 1, 16), None, "nothing earlier is held now");
    }

    /// The revision `keys` says is held for window 1 at `pixels`, while `revision` is asked for.
    fn earlier_at(keys: &WindowIconKeys, revision: u32, pixels: u32) -> Option<u32> {
        keys.earlier((1, 7), revision).iter().find(|held| held.pixels == pixels).map(|held| held.revision)
    }

    #[test]
    fn only_an_image_the_device_holds_is_an_earlier_one_even_when_a_newer_ask_is_out() {
        let mut keys = WindowIconKeys::default();
        keys.note(&[request(1, 0, 16), request(1, 1, 16), request(1, 2, 16)], all);
        keys.answered(request(1, 0, 16).key, true);
        assert_eq!(earlier_at(&keys, 2, 16), Some(0), "revision 1 was asked for but never answered");
        keys.answered(request(1, 1, 16).key, false);
        assert_eq!(earlier_at(&keys, 2, 16), Some(0), "an unavailable icon holds no image");
        assert_eq!(earlier_at(&keys, 0, 16), None, "the revision asked for is never its own earlier");
    }

    #[test]
    fn the_earlier_revision_is_the_newest_held_at_each_size_on_its_own() {
        let mut keys = WindowIconKeys::default();
        keys.note(&[request(1, 0, 16), request(1, 0, 24)], all);
        keys.answered(request(1, 0, 16).key, true);
        keys.answered(request(1, 0, 24).key, true);
        keys.note(&[request(1, 1, 16), request(1, 1, 24)], all);
        keys.answered(request(1, 1, 16).key, true);
        keys.note(&[request(1, 2, 16), request(1, 2, 24)], all);
        assert_eq!(earlier_at(&keys, 2, 16), Some(1), "revision 1 is on the device at 16");
        assert_eq!(earlier_at(&keys, 2, 24), Some(0), "but not at 24, where revision 0 still is");
        assert_eq!(earlier_at(&keys, 2, 32), None, "no image at a size never asked");
        let sizes: Vec<u32> = keys.earlier((1, 7), 2).iter().map(|held| held.pixels).collect();
        assert_eq!(sizes, [16, 24], "by size");
        assert!(keys.earlier((2, 7), 2).is_empty(), "another window has none");
    }

    #[test]
    fn an_answer_that_is_not_the_newest_retires_nothing_and_a_retired_key_is_no_longer_tracked() {
        let mut keys = WindowIconKeys::default();
        keys.note(&[request(1, 0, 16)], all);
        keys.answered(request(1, 0, 16).key, true);
        keys.note(&[request(1, 1, 16)], all);
        keys.note(&[request(1, 2, 16)], all);
        assert!(keys.answered(request(1, 1, 16).key, true).is_empty(), "a newer ask is still out");
        assert!(keys.tracks(request(1, 0, 16).key), "so the old image stays");
        let retired = keys.answered(request(1, 2, 16).key, false);
        assert_eq!(retired, [request(1, 0, 16).key, request(1, 1, 16).key], "an unavailable icon also ends the wait");
        assert!(!keys.tracks(request(1, 1, 16).key), "a late answer for it is dropped");
        assert!(keys.answered(request(1, 1, 16).key, true).is_empty());
    }

    #[test]
    fn each_size_is_its_own_slot_and_a_window_that_is_gone_takes_its_keys_along() {
        let mut keys = WindowIconKeys::default();
        keys.note(&[request(1, 0, 16), request(1, 0, 24)], all);
        keys.note(&[request(1, 1, 16)], all);
        assert_eq!(keys.answered(request(1, 1, 16).key, true), [request(1, 0, 16).key], "the 24 DIP key is another slot's");
        assert!(keys.tracks(request(1, 0, 24).key));
        let app = IconOf::App("x".to_owned());
        let other = IconRequest { key: 99, of: app, pixels: 16 };
        let gone = keys.note(&[other, request(2, 0, 16)], |bits, _| bits != 1);
        assert_eq!(gone.len(), 2, "both of the window's keys");
        assert!(gone.contains(&request(1, 1, 16).key) && gone.contains(&request(1, 0, 24).key));
        assert!(!keys.tracks(99), "another kind of icon is never tracked");
        assert!(keys.tracks(request(2, 0, 16).key));
    }
}
