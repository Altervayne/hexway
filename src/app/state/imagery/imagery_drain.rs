//! Taking the imagery worker's answers on the UI thread: pixels upload to the
//! device, a cache miss is asked for again in full, and a source the shell
//! has no icon for is marked so its row keeps its initial. Each surface that
//! draws a settled key repaints once: the bars, the window list surface by
//! the keys its own rows draw, Start and Settings.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork};
use crate::app::request_worker::take_outcomes;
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

impl AppState {
    /// Take the worker's icons: upload what came, ask again for what the
    /// cache missed.
    pub(in crate::app::state) fn drain_icons(&mut self) {
        let Some(imagery) = &self.workers.imagery else {
            return;
        };
        let outcomes = take_outcomes(&imagery.outcomes);
        let flyout_keys = self.open_flyout_icon_keys();
        let mut settled_keys = Vec::new();
        let mut settled_for_bars = false;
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
            let key = job.key;
            let answer = match result {
                IconResult::Pixels(pixels) => {
                    let upload = (!self.render_device_lost).then(|| self.render_device.upload_image(job.key, &pixels));
                    let taken = matches!(upload, Some(Ok(())));
                    if let Some(Err(error)) = upload {
                        failure = Some(error);
                    }
                    if taken {
                        settled_for_bars |= self.windows.bar_icon_keys.contains(&job.key)
                            | self.status_image_arrived(job.key)
                            | self.tray_picture_arrived(job.key)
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
                    if let ImageryWork::Icon { source, pixels, .. } = job.work {
                        let work = ImageryWork::Icon {
                            source,
                            pixels,
                            pass: IconPass::Full,
                        };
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
                    let badge = self.badge_picture_refused(job.key) | self.thumb_picture_answered(job.key);
                    settled_for_bars |= self.windows.bar_icon_keys.contains(&job.key) | self.status_image_refused(job.key) | tray | badge;
                    IconAnswer::Unavailable
                }
            };
            if settles(answer) {
                settled_keys.push(key);
            }
        }
        for job in again {
            let key = job.key;
            if self
                .workers
                .imagery
                .as_ref()
                .is_some_and(|imagery| imagery.worker.request(job))
            {
                self.icons.in_flight.push(key);
            }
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
        let settled = !settled_keys.is_empty();
        if settled && self.start.visible {
            self.start.start.icons_arrived();
            self.start.handle.invalidate_all();
        }
        if let (true, Some(instance)) = (settled, self.settings_app.instance.as_ref()) {
            instance.handle.invalidate_all();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{IconAnswer, flyout_repaints, settles};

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
}
