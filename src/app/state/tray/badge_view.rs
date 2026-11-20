//! What each window list button, row and card shows of the badge book,
//! joined to the window model at every refresh and never kept across one:
//! a group's newest overlay and worst progress, a window's own. The overlay
//! pictures come through the imagery worker from the tray's own copies, not
//! re-inked, at each bar's exact device size for both sizes an overlay draws
//! at, each kept under its take and sequence so no take ever shows another
//! take's picture; when one arrives, the bars and the open surface draw
//! again, and one that arrives after its take ended is not kept.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery::Priority;
use super::super::imagery_work::{ImageryJob, ImageryWork};
use crate::app::quiet::Calm;
use crate::app::windows::badge_rules::{badge_of, group_overlay, group_progress};
use crate::app::windows::calls::group_call;
use crate::app::windows::model::WindowEntry;
use crate::platform::{BadgeSnapshot, TrayIconCopy};
use crate::render::DpiScale;
use crate::tray::{BadgeRecord, Progress, ProgressState};
use crate::ui::{CallShown, LaneState, OverlayShown, ProgressShown, SlotBadge, overlay_picture_key, progress_percent};

/// The sides an overlay draws at, in DIPs.
const OVERLAY_SIDES: [f32; 2] = [12.0, 16.0];

/// A progress as the lanes and words show it.
fn shown(progress: Progress) -> ProgressShown {
    let state = match progress.state {
        ProgressState::Normal => LaneState::Normal,
        ProgressState::Paused => LaneState::Paused,
        ProgressState::Error => LaneState::Error,
        ProgressState::Indeterminate => LaneState::Unknown,
    };
    ProgressShown { state, value: progress.value }
}

/// `progress` with its value only as precise as its words: the same
/// percent always gives the same value, and no value when the words name none.
fn as_words(progress: ProgressShown) -> ProgressShown {
    match progress.state {
        LaneState::Normal | LaneState::Paused => {
            let percent = progress_percent(progress.value.unwrap_or(0));
            ProgressShown { value: Some((percent * 65535 / 100) as u16), ..progress }
        }
        LaneState::Error | LaneState::Unknown => ProgressShown { value: None, ..progress },
    }
}

/// `badge` as a window list surface shows it: no overlay while `hidden`,
/// the progress only as precise as its words, and its call as a still plate,
/// none during `focus`.
fn surface_view(badge: SlotBadge, hidden: bool, focus: bool) -> SlotBadge {
    let call = badge.call.filter(|_| !focus).map(|call| CallShown { breath: None, ..call });
    SlotBadge { overlay: badge.overlay.filter(|_| !hidden), progress: badge.progress.map(as_words), call }
}

/// Whether overlays hide: during Focus, or with Windows' own switch off.
pub(super) fn overlays_hidden(calm: Calm, switch_off: bool) -> bool {
    switch_off || matches!(calm, Calm::Focus { .. })
}

/// The overlay `record` of `book` shows, with the one before it on the same
/// window from `previous`.
fn overlay_shown(book: &BadgeSnapshot, record: &BadgeRecord<Arc<TrayIconCopy>>, previous: &[(isize, u64)]) -> Option<OverlayShown> {
    let sequence = record.overlay.as_ref()?.sequence;
    let previous = previous.iter().find(|(window, _)| *window == record.window).map(|(_, previous)| *previous);
    Some(OverlayShown { epoch: book.role_epoch, sequence, previous })
}

/// Every overlay picture of `book` at both sides and at each of the
/// `scales`, but those `skip` names.
fn overlay_jobs(book: &BadgeSnapshot, scales: &[u32], skip: impl Fn(u64) -> bool) -> Vec<ImageryJob> {
    let mut jobs = Vec::new();
    for overlay in book.records.iter().filter_map(|record| record.overlay.as_ref()) {
        for dpi in scales {
            for dips in OVERLAY_SIDES {
                let pixels = DpiScale::from_dots_per_inch(*dpi).logical_to_physical(dips).max(1) as u32;
                let key = overlay_picture_key(book.role_epoch, overlay.sequence, pixels);
                if !skip(key) {
                    let (copy, sequence) = (Arc::clone(&overlay.picture), overlay.sequence);
                    jobs.push(ImageryJob { key, work: ImageryWork::OverlayPicture { copy, pixels, sequence } });
                }
            }
        }
    }
    jobs
}

impl AppState {
    /// What the windows `entries` show together: the newest overlay, the
    /// worst progress, and the first call in order over that progress.
    pub(in crate::app::state) fn entries_badge(&self, entries: &[&WindowEntry]) -> SlotBadge {
        let side = &self.tray.badges;
        let records: Vec<_> = entries.iter().filter_map(|entry| badge_of(entry, &side.book.records)).collect();
        let overlay = group_overlay(&records).and_then(|record| overlay_shown(&side.book, record, &side.previous));
        let progress = group_progress(&records);
        let call = group_call(entries, progress.map(|progress| progress.state));
        SlotBadge { overlay, progress: progress.map(shown), call }
    }

    /// `badge` as a window list surface shows it: no overlay while Focus or
    /// Windows' own switch hides them, and the progress only as its words
    /// read, so a surface draws again only when they change.
    pub(in crate::app::state) fn surface_badge(&self, badge: SlotBadge) -> SlotBadge {
        let calm = self.status.quiet.calm;
        surface_view(badge, overlays_hidden(calm, self.tray.badges.overlays_hidden), matches!(calm, Calm::Focus { .. }))
    }

    /// What the window with `bits` shows.
    pub(in crate::app::state) fn window_badge(&self, bits: isize) -> SlotBadge {
        match self.windows.model.entry(bits) {
            Some(entry) => self.entries_badge(&[entry]),
            None => SlotBadge::default(),
        }
    }

    /// Ask for every overlay picture the book holds, at both sides and the
    /// scale of every bar and of Start, that the device lacks and no request
    /// is out for.
    pub(in crate::app::state) fn request_overlay_pictures(&mut self) {
        let mut scales: Vec<u32> = self.bars.iter().map(|bar| bar.dpi).collect();
        self.request_thumb_pictures(&scales);
        scales.push(self.start.dpi);
        scales.sort_unstable();
        scales.dedup();
        let Some(imagery) = &mut self.workers.imagery else {
            return;
        };
        let side = &mut self.tray.badges;
        let device = &self.render_device;
        let skip = |key: u64| side.skips(key, device.holds_image(key));
        let jobs = overlay_jobs(&side.book, &scales, skip);
        for job in jobs {
            let key = job.key;
            if imagery.ask(job, Priority::Bar) {
                side.asked.push(key);
            }
        }
    }

    /// Whether `job` is an overlay picture no request is out for any more:
    /// one of a take of the role since given back.
    pub(in crate::app::state) fn badge_picture_stale(&self, job: &ImageryJob) -> bool {
        self.tray.badges.turns_away(job)
    }

    /// The overlay picture of `job` is on the device: its surfaces draw
    /// again. Returns whether the badges asked for it.
    pub(in crate::app::state) fn badge_picture_settled(&mut self, job: &ImageryJob) -> bool {
        match job.work {
            ImageryWork::OverlayPicture { sequence, .. } => self.tray.badges.arrived(job.key, sequence),
            _ => false,
        }
    }

    /// The overlay picture under `key` never decodes: it is not asked for
    /// again, and its surfaces draw again without it.
    pub(in crate::app::state) fn badge_picture_refused(&mut self, key: u64) -> bool {
        self.tray.badges.refuse(key, &self.render_device)
    }

    /// The overlay or toolbar picture of `job` came while the device could
    /// not take it: it is asked for again once the device can.
    pub(in crate::app::state) fn badge_picture_not_taken(&mut self, job: &ImageryJob) {
        match job.work {
            ImageryWork::OverlayPicture { .. } => {
                self.tray.badges.not_taken(job.key);
            }
            ImageryWork::ThumbPicture { .. } => {
                self.thumb_picture_answered(job.key);
            }
            _ => {}
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::badge_pictures::PictureShelf;
    use super::super::tray_badges::BadgeSide;
    use super::{ImageryJob, ImageryWork};
    use super::{as_words, overlay_jobs, overlay_shown, overlays_hidden, shown, surface_view};
    use crate::app::quiet::Calm;
    use crate::config::QuietUntil;
    use crate::platform::{BadgeSnapshot, TrayIconCopy};
    use crate::tray::{BadgeRecord, Overlay, ProcessStamp, Progress, ProgressState};
    use crate::ui::{CallKind, CallShown, LaneState, OverlayShown, ProgressShown, SlotBadge, overlay_picture_key, progress_percent};
    use std::sync::Arc;

    /// A device that writes down the pictures it lets go of.
    #[derive(Default)]
    struct Device(std::cell::RefCell<Vec<u64>>);

    impl PictureShelf for Device {
        fn drop_pictures(&self, keys: &[u64]) {
            self.0.borrow_mut().extend_from_slice(keys);
        }

        fn forget_refusals(&self, _: &[u64]) {}
    }

    /// The book of the take `role_epoch` with `window`'s overlay `picture`
    /// at `sequence`.
    fn book_of(role_epoch: u64, window: isize, sequence: u64, picture: &Arc<TrayIconCopy>) -> BadgeSnapshot {
        let overlay = Overlay { picture: Arc::clone(picture), sequence, confirmed: 0, description: None };
        let record = BadgeRecord { window, process: ProcessStamp { id: 1, started: 1 }, overlay: Some(overlay), progress: None };
        BadgeSnapshot { role_epoch, held: true, round: 0, records: vec![record], ..BadgeSnapshot::default() }
    }

    #[test]
    fn a_new_take_s_overlay_shows_its_own_picture_and_the_last_take_s_are_let_go() {
        let (first, second) = (Arc::new(TrayIconCopy::for_test()), Arc::new(TrayIconCopy::for_test()));
        let mut side = BadgeSide { book: book_of(1, 10, 1, &first), ..BadgeSide::default() };
        for job in overlay_jobs(&side.book, &[96, 144], |_| false) {
            side.asked.push(job.key);
            assert!(side.arrived(job.key, 1));
        }
        let first_take: Vec<u64> = side.held.iter().map(|(key, _)| *key).collect();
        assert_eq!(first_take.len(), 4, "both sides at both scales");
        let device = Device::default();
        side.give_back(&device);
        assert_eq!(*device.0.borrow(), first_take, "the last take's pictures leave the device");
        side.book = book_of(2, 20, 1, &second);
        let shown = overlay_shown(&side.book, &side.book.records[0], &side.previous).expect("an overlay");
        assert_eq!(shown, OverlayShown { epoch: 2, sequence: 1, previous: None });
        let key = overlay_picture_key(shown.epoch, shown.sequence, 16);
        assert!(!first_take.contains(&key), "the same sequence in a new take names another picture");
        let jobs = overlay_jobs(&side.book, &[96], |key| first_take.contains(&key));
        let job = jobs.iter().find(|job| job.key == key).expect("asked for, whatever the device still holds");
        let ImageryWork::OverlayPicture { copy, pixels, sequence } = &job.work else {
            panic!("an overlay picture");
        };
        assert!(Arc::ptr_eq(copy, &second), "the new window's own picture");
        assert_eq!((*pixels, *sequence), (16, 1));
    }

    #[test]
    fn every_overlay_is_asked_for_at_both_sides_and_each_scale_but_what_is_skipped() {
        let picture = Arc::new(TrayIconCopy::for_test());
        let book = book_of(3, 10, 4, &picture);
        let pixels = |jobs: &[ImageryJob]| -> Vec<u32> {
            jobs.iter()
                .map(|job| match job.work {
                    ImageryWork::OverlayPicture { pixels, .. } => pixels,
                    _ => 0,
                })
                .collect()
        };
        assert_eq!(pixels(&overlay_jobs(&book, &[96, 144], |_| false)), [12, 16, 18, 24]);
        let held = overlay_picture_key(3, 4, 16);
        assert_eq!(pixels(&overlay_jobs(&book, &[96], |key| key == held)), [12]);
        let cleared = BadgeSnapshot { records: Vec::new(), ..book };
        assert!(overlay_jobs(&cleared, &[96], |_| false).is_empty());
    }

    #[test]
    fn a_window_s_overlay_names_the_one_before_it_on_that_window_only() {
        let picture = Arc::new(TrayIconCopy::for_test());
        let book = book_of(5, 10, 8, &picture);
        let previous = [(11, 2), (10, 6)];
        assert_eq!(overlay_shown(&book, &book.records[0], &previous), Some(OverlayShown { epoch: 5, sequence: 8, previous: Some(6) }));
        assert_eq!(overlay_shown(&book, &book.records[0], &previous[..1]).and_then(|shown| shown.previous), None);
        let mut bare = book.records[0].clone();
        bare.overlay = None;
        assert_eq!(overlay_shown(&book, &bare, &previous), None);
    }

    #[test]
    fn each_book_state_joins_as_its_own_lane_state() {
        let of = |state: ProgressState| shown(Progress { state, value: Some(7), sequence: 1, confirmed: 0 });
        assert_eq!(of(ProgressState::Normal).state, LaneState::Normal);
        assert_eq!(of(ProgressState::Paused).state, LaneState::Paused);
        assert_eq!(of(ProgressState::Error).state, LaneState::Error);
        assert_eq!(of(ProgressState::Indeterminate).state, LaneState::Unknown);
        assert_eq!(of(ProgressState::Error).value, Some(7), "the value comes along");
    }

    #[test]
    fn focus_or_windows_switch_hide_overlays_on_surfaces_and_keep_progress() {
        let focus = Calm::Focus { started: 0, until: 60 };
        assert!(overlays_hidden(focus, false));
        assert!(overlays_hidden(Calm::Off, true));
        assert!(!overlays_hidden(Calm::Off, false));
        assert!(!overlays_hidden(Calm::Quiet(QuietUntil::ByHand), false), "Quiet mode keeps them");
        assert!(!overlays_hidden(Calm::Presenting, false));
        let badge = SlotBadge {
            overlay: Some(OverlayShown { epoch: 1, sequence: 2, previous: None }),
            progress: Some(ProgressShown { state: LaneState::Error, value: None }),
            call: None,
        };
        let hidden = surface_view(badge, true, false);
        assert_eq!((hidden.overlay, hidden.progress), (None, badge.progress));
        assert_eq!(surface_view(badge, false, false).overlay, badge.overlay);
    }

    #[test]
    fn a_surface_shows_a_call_still_and_none_during_focus() {
        let calling = SlotBadge { call: Some(CallShown { kind: CallKind::Error, breath: Some(4) }), ..SlotBadge::default() };
        assert_eq!(surface_view(calling, false, false).call, Some(CallShown { kind: CallKind::Error, breath: None }));
        assert_eq!(surface_view(calling, true, false).call.map(|call| call.kind), Some(CallKind::Error), "the switch hides overlays only");
        assert_eq!(surface_view(calling, true, true).call, None, "Focus shows the lane alone");
    }

    #[test]
    fn a_surface_keeps_a_value_only_as_precise_as_its_words() {
        for value in 0..=u16::MAX {
            let progress = ProgressShown { state: LaneState::Normal, value: Some(value) };
            let kept = as_words(progress).value.expect("a value");
            assert_eq!(progress_percent(kept), progress_percent(value), "{value}");
        }
        let near = |value: u16| as_words(ProgressShown { state: LaneState::Paused, value: Some(value) });
        assert_eq!(near(19660), near(19700), "both read 30");
        assert_ne!(near(19660), near(20400));
        let error = as_words(ProgressShown { state: LaneState::Error, value: Some(9) });
        assert_eq!(error.value, None);
    }
}
