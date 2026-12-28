//! Taking the imagery workers' answers on the UI thread, which frees each
//! shell lane for its next job, handed out once the answers are through:
//! pixels upload to the device, a cache miss is queued again in full at its
//! rank, and a source the shell has no icon
//! for is marked so its row keeps its initial. Each surface that draws a
//! settled key repaints once: the bars, the window list surface by the keys
//! its own rows draw, the status window while it shows the tray's face, the
//! balloon banners that show a tray picture that settled, the open quick ring,
//! Start and Settings.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
use super::super::status::StatusKind;
use super::window_icon_keys::WindowIconKeys;
use crate::platform::{IconPass, IconResult};

/// What became of one of the worker's answers on the UI thread.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum IconAnswer {
    /// Its pixels are on the device.
    Uploaded,
    /// The device could not take its pixels: asked for again once it can.
    NotTaken,
    /// The shell's cache missed: asked for again in full.
    Missed,
    /// The shell has no icon for it: it keeps its initial.
    Unavailable,
}

/// Whether `answer` settles its key, so what draws the key draws again: as
/// its image, or as the initial an image will not replace.
fn settles(answer: IconAnswer) -> bool {
    matches!(answer, IconAnswer::Uploaded | IconAnswer::Unavailable)
}

/// Whether the window list surface draws again: something the bars draw
/// settled (its rows carry the same badges), or a key that settled is one
/// its rows draw.
fn flyout_repaints(settled: &[u64], flyout_keys: &[u64], settled_for_bars: bool) -> bool {
    settled_for_bars || settled.iter().any(|key| flyout_keys.contains(key))
}

/// What draws again for the tray pictures of `serials` that settled:
/// whether the status window does, while it shows the hidden icons' face
/// from the chevron or the keyboard, and the serials of the banners that
/// show one of them, of those `banners` show.
fn tray_repaints(serials: &[u64], (visible, opened_for): (bool, Option<StatusKind>), banners: &[u64]) -> (bool, Vec<u64>) {
    let face = !serials.is_empty() && visible && opened_for == Some(StatusKind::Tray);
    (face, banners.iter().copied().filter(|serial| serials.contains(serial)).collect())
}

/// Whether `job` is a window's icon whose key `keys` no longer tracks: it was
/// retired while out, or its window is gone. Its image is of no use, so the
/// answer uploads nothing and marks nothing.
fn retired_window_icon(job: &ImageryJob, keys: &WindowIconKeys) -> bool {
    matches!(job.work, ImageryWork::WindowIcon { .. }) && !keys.tracks(job.key)
}

/// The serial of a tray picture `job` asked for.
fn tray_serial(job: &ImageryJob) -> Option<u64> {
    match job.work {
        ImageryWork::TrayPicture { serial, .. } => Some(serial),
        _ => None,
    }
}

impl AppState {
    /// Take the worker's icons: upload what came, ask again for what the
    /// cache missed.
    pub(in crate::app::state) fn drain_icons(&mut self) {
        let Some(imagery) = &mut self.workers.imagery else {
            return;
        };
        let device = &self.render_device;
        let (outcomes, released) = imagery.take_answers(|key| device.holds_image(key), Instant::now());
        self.icons.in_flight.retain(|key| !released.contains(key));
        self.release_overdue_app_icons();
        let flyout_keys = self.open_flyout_icon_keys();
        let mut settled_keys = Vec::new();
        let mut settled_for_bars = false;
        let mut tray_settled = Vec::new();
        let mut failure = None;
        let mut again = Vec::new();
        for ImageryOutcome { job, result } in outcomes {
            let result = match result {
                ImageryResult::Pixels(result) => result,
                answer => {
                    self.on_imagery_answer(job.key, answer);
                    continue;
                }
            };
            if self.badge_picture_stale(&job) {
                continue;
            }
            self.icons.in_flight.retain(|key| *key != job.key);
            if retired_window_icon(&job, &self.icons.window_keys) || self.thumbnail_freed(&job) {
                continue;
            }
            let window_icon = matches!(job.work, ImageryWork::WindowIcon { .. });
            let key = job.key;
            let answer = match result {
                IconResult::Pixels(pixels) => {
                    let upload = (!self.render_device_lost).then(|| self.render_device.upload_image(job.key, &pixels));
                    let taken = matches!(upload, Some(Ok(())));
                    if let Some(Err(error)) = upload {
                        failure = Some(error);
                    }
                    if taken {
                        let tray = self.tray_picture_arrived(&job);
                        tray_settled.extend(tray_serial(&job).filter(|_| tray));
                        settled_for_bars |= self.windows.bar_icon_keys.contains(&job.key)
                            | self.status_image_arrived(job.key)
                            | tray
                            | self.badge_picture_settled(&job)
                            | self.thumb_picture_answered(job.key);
                        if self.icons.first_page.contains(&job.key) {
                            self.icons.kept.retain(|(key, _)| *key != job.key);
                            self.icons.kept.push((job.key, pixels));
                        }
                        IconAnswer::Uploaded
                    } else {
                        self.tray_picture_not_taken(job.key);
                        self.badge_picture_not_taken(&job);
                        IconAnswer::NotTaken
                    }
                }
                IconResult::NotCached => {
                    if let ImageryWork::Icon { source, pixels, link_target, .. } = job.work {
                        let work = ImageryWork::Icon { source, pixels, pass: IconPass::Full, link_target };
                        again.push(ImageryJob { key: job.key, work });
                    }
                    IconAnswer::Missed
                }
                IconResult::Unavailable => {
                    self.icons.unavailable.retain(|(key, _)| *key != job.key);
                    self.icons.unavailable.push((job.key, Instant::now()));
                    self.render_device.mark_image_failed(job.key);
                    let tray = match &job.work {
                        ImageryWork::TrayPicture { serial, .. } => self.tray_picture_refused(job.key, *serial),
                        _ => false,
                    };
                    tray_settled.extend(tray_serial(&job).filter(|_| tray));
                    let badge = self.badge_picture_refused(job.key) | self.thumb_picture_answered(job.key);
                    settled_for_bars |= self.windows.bar_icon_keys.contains(&job.key) | self.status_image_refused(job.key) | tray | badge;
                    IconAnswer::Unavailable
                }
            };
            if settles(answer) {
                settled_keys.push(key);
                // The newest answer for a window's icon ends the wait for it:
                // the images it supersedes go.
                if window_icon {
                    let retired = self.icons.window_keys.answered(key, matches!(answer, IconAnswer::Uploaded));
                    self.retire_window_icons(&retired);
                }
            }
        }
        for job in again {
            let key = job.key;
            let priority = self.icon_priority(key);
            self.trace_ask(&job);
            if self.workers.imagery.as_mut().is_some_and(|imagery| imagery.queue(job, priority)) {
                self.icons.in_flight.push(key);
            }
        }
        // Once, after the misses are queued, so a bar's full pass never
        // waits behind a prefetch handed out before it.
        if let Some(imagery) = &mut self.workers.imagery {
            imagery.hand_out();
        }
        if let Some(error) = failure {
            self.note_render_failure("icon upload failed", &error);
        }
        if settled_for_bars {
            for bar in &self.bars {
                bar.handle.invalidate_all();
            }
        }
        if self.flyout.visible && flyout_repaints(&settled_keys, &flyout_keys, settled_for_bars) {
            self.flyout.handle.invalidate_all();
        }
        let status = (self.status_flyout.visible, self.status_flyout.opened_for.map(|(_, kind)| kind));
        let (face, banners) = tray_repaints(&tray_settled, status, &self.banner_serials());
        if face {
            self.status_flyout.handle.invalidate_all();
        }
        if !banners.is_empty() {
            self.redraw_banners(&banners);
        }
        self.ring_pictures_settled(&settled_keys);
        self.shelf_pictures_settled(&settled_keys);
        let settled = !settled_keys.is_empty();
        if settled && self.start.visible {
            self.start.start.icons_arrived();
            self.start.handle.invalidate_all();
        }
        if let (true, Some(instance)) = (settled, self.settings_app.instance.as_ref()) {
            instance.handle.invalidate_all();
        }
        self.note_icon_trace();
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IconAnswer, ImageryJob, ImageryWork, StatusKind, WindowIconKeys, flyout_repaints, retired_window_icon, settles, tray_repaints};
    use crate::platform::ForeignWindow;
    use crate::ui::{IconOf, IconRequest};

    #[test]
    fn an_answer_for_a_window_icon_no_longer_tracked_is_dropped_and_other_work_is_not() {
        let window = ForeignWindow::for_test(1, 7);
        let of = IconOf::Window { bits: 1, process_id: 7, revision: 0, earlier: Box::default() };
        let ask = IconRequest { key: 9, of, pixels: 16 };
        let window_job = |key| ImageryJob { key, work: ImageryWork::WindowIcon { window, pixels: 16 } };
        let mut keys = WindowIconKeys::default();
        keys.note(&[ask], |_, _| true);
        assert!(!retired_window_icon(&window_job(9), &keys), "a key still asked for is taken");
        assert!(retired_window_icon(&window_job(10), &keys), "a key never asked for");
        assert_eq!(keys.note(&[], |_, _| false), [9], "the window went");
        assert!(retired_window_icon(&window_job(9), &keys), "so its answer in flight is dropped");
        let other = ImageryJob { key: 9, work: ImageryWork::AccountPicture { size: (1, 1) } };
        assert!(!retired_window_icon(&other, &keys), "only a window's icon is held to its key");
    }

    #[test]
    fn an_upload_or_an_icon_that_will_not_come_settles_its_key() {
        assert!(settles(IconAnswer::Uploaded));
        assert!(settles(IconAnswer::Unavailable), "the plate turns into its initial");
        assert!(!settles(IconAnswer::NotTaken), "still on its way");
        assert!(!settles(IconAnswer::Missed), "asked for again in full");
    }

    #[test]
    fn the_surface_repaints_for_a_key_its_rows_draw_or_for_the_bars() {
        assert!(flyout_repaints(&[7], &[7], false), "a member's icon arrived");
        assert!(!flyout_repaints(&[7], &[3], false), "an icon it does not draw");
        assert!(flyout_repaints(&[7], &[], true), "something the bars draw");
        assert!(!flyout_repaints(&[], &[7], false), "nothing settled");
    }

    #[test]
    fn a_tray_picture_repaints_the_status_window_only_while_it_shows_the_tray_s_face() {
        let face = |serials: &[u64], status| tray_repaints(serials, status, &[]).0;
        assert!(face(&[5], (true, Some(StatusKind::Tray))), "the face is open");
        assert!(!face(&[5], (false, Some(StatusKind::Tray))), "the face closed");
        assert!(!face(&[5], (false, None)), "nothing opened");
        assert!(!face(&[5], (true, Some(StatusKind::Calendar))), "another panel shows");
        assert!(!face(&[5], (true, Some(StatusKind::QuickSettings))), "another panel shows");
        assert!(!face(&[], (true, Some(StatusKind::Tray))), "no tray picture settled");
    }

    #[test]
    fn a_tray_picture_redraws_only_the_banners_that_show_it() {
        assert_eq!(tray_repaints(&[5, 7], (false, None), &[3, 5, 7]).1, [5, 7]);
        assert!(tray_repaints(&[5], (true, Some(StatusKind::Tray)), &[3]).1.is_empty(), "another icon's banner stays");
        assert!(tray_repaints(&[], (false, None), &[3]).1.is_empty());
    }
}
