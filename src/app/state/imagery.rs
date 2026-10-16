//! Icons, from the imagery worker to the device. Start says which icons its
//! view wants at the exact pixel size; each one the device does not hold and
//! no request is out for goes to the worker, first from the shell's cache and
//! then, if that misses, extracted. The pixels upload on the UI thread. The
//! first page's icons keep a copy in memory, so a rebuilt device shows them
//! at once; everything else is asked for again as it is wanted. An icon on
//! its way shows as loading; a source the shell cannot give an icon for is
//! marked on the device and keeps its initial. A tile's own picture goes
//! the same way, decoded for its exact box; one that cannot be read leaves
//! the tile its automatic look.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::imagery_work::{ImageryJob, ImageryOutcome, ImageryResult, ImageryWork, work_of};
use super::setup::START_BUTTON_IMPORT;
use crate::app::request_worker::take_outcomes;
use crate::config::resolve_start_layout;
use crate::platform::{IconPass, IconResult, ImagePixels};
use crate::render::DpiScale;
use crate::ui::{IconRequest, page_icon_requests};

/// How long a source the shell had no icon for keeps its initial before the
/// icon is asked for again: a drive may come back, an app may be repaired.
const UNAVAILABLE_RETRY: Duration = Duration::from_secs(60);

/// What the UI thread tracks of icons.
#[derive(Default)]
pub(super) struct IconState {
    in_flight: Vec<u64>,
    /// Keys the shell had no icon for, and when: their tiles keep their
    /// initials for a while.
    unavailable: Vec<(u64, Instant)>,
    first_page: Vec<u64>,
    /// The first page's pixels, for a rebuilt device.
    kept: Vec<(u64, ImagePixels)>,
}

impl AppState {
    /// Ask for every icon Start's view wants that the device lacks.
    pub(super) fn request_wanted_icons(&mut self) {
        if !self.start.visible || self.render_device_lost {
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.start.dpi);
        let wanted = self.start.start.wanted_icons(scale);
        self.request_icons(wanted);
    }

    pub(super) fn request_icons(&mut self, wanted: Vec<IconRequest>) {
        let Some(imagery) = &self.workers.imagery else {
            return;
        };
        for request in wanted {
            let known = self.render_device.holds_image(request.key)
                || self.icons.in_flight.contains(&request.key)
                || self
                    .icons
                    .unavailable
                    .iter()
                    .any(|(key, at)| *key == request.key && at.elapsed() < UNAVAILABLE_RETRY);
            if known {
                continue;
            }
            let model = &self.windows.model;
            let window_of = |bits: isize, process_id: u32| {
                model
                    .entry(bits)
                    .map(|entry| entry.window())
                    .filter(|window| window.process_id() == process_id)
            };
            let Some(work) = work_of(
                &request.of,
                request.pixels,
                self.runs.images_folder.as_ref(),
                &window_of,
            ) else {
                self.render_device.mark_image_failed(request.key);
                continue;
            };
            let job = ImageryJob {
                key: request.key,
                work,
            };
            if imagery.worker.request(job) {
                self.icons.in_flight.push(request.key);
            }
        }
    }

    /// Ask, once the apps are known, for the first page's icons at Start's
    /// scale, so the first open draws icons rather than initials.
    pub(super) fn prefetch_first_page_icons(&mut self) {
        self.icons_prefetched = true;
        let layout = resolve_start_layout(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
        );
        let Some(page) = layout.pages.first() else {
            return;
        };
        let wanted = page_icon_requests(page, DpiScale::from_dots_per_inch(self.start.dpi));
        self.icons.first_page = wanted.iter().map(|request| request.key).collect();
        self.request_icons(wanted);
    }

    /// Take the worker's icons: upload what came, ask again for what the
    /// cache missed.
    pub(super) fn drain_icons(&mut self) {
        let Some(imagery) = &self.workers.imagery else {
            return;
        };
        let outcomes = take_outcomes(&imagery.outcomes);
        let mut settled = false;
        let mut settled_for_bars = false;
        let mut failure = None;
        let mut again = Vec::new();
        for ImageryOutcome { job, result } in outcomes {
            let result = match result {
                ImageryResult::Pixels(result) => result,
                ImageryResult::Imported(imported) if job.key == START_BUTTON_IMPORT => {
                    self.on_start_button_imported(imported);
                    continue;
                }
                ImageryResult::Imported(imported) => {
                    self.on_picture_imported(imported);
                    continue;
                }
            };
            if self.badge_picture_stale(&job) {
                continue;
            }
            self.icons.in_flight.retain(|key| *key != job.key);
            match result {
                IconResult::Pixels(pixels) => {
                    let upload = (!self.render_device_lost).then(|| self.render_device.upload_image(job.key, &pixels));
                    let taken = matches!(upload, Some(Ok(())));
                    if let Some(Err(error)) = upload {
                        failure = Some(error);
                    }
                    if !taken {
                        // The device could not take it: asked for again once it can.
                        self.tray_picture_not_taken(job.key);
                        self.badge_picture_not_taken(&job);
                        continue;
                    }
                    settled_for_bars |= self.windows.bar_icon_keys.contains(&job.key)
                        | self.status_image_arrived(job.key)
                        | self.tray_picture_arrived(job.key)
                        | self.badge_picture_settled(&job)
                        | self.thumb_picture_answered(job.key);
                    if self.icons.first_page.contains(&job.key) {
                        self.icons.kept.retain(|(key, _)| *key != job.key);
                        self.icons.kept.push((job.key, pixels));
                    }
                    settled = true;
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
                    settled = true;
                }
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
            if self.flyout.visible {
                self.flyout.handle.invalidate_all();
            }
        }
        if settled && self.start.visible {
            self.start.start.icons_arrived();
            self.start.handle.invalidate_all();
        }
        if let (true, Some(instance)) = (settled, self.settings_app.instance.as_ref()) {
            instance.handle.invalidate_all();
        }
    }

    /// The installed apps changed: an icon the shell had none for may exist
    /// now.
    pub(super) fn forget_unavailable_icons(&mut self) {
        self.icons.unavailable.clear();
        self.render_device.forget_failed_images();
    }

    /// A new device holds no image: put the first page's back, and let every
    /// other icon be asked for again.
    pub(super) fn restore_icons(&mut self) {
        self.icons.in_flight.clear();
        for (key, _) in &self.icons.unavailable {
            self.render_device.mark_image_failed(*key);
        }
        for (key, pixels) in &self.icons.kept {
            if let Err(error) = self.render_device.upload_image(*key, pixels) {
                eprintln!("hexway: an icon could not be restored: {error}");
            }
        }
    }

    /// Start hides: keep only the first page's icons and the page it shows.
    pub(super) fn trim_icons(&mut self) {
        let scale = DpiScale::from_dots_per_inch(self.start.dpi);
        let mut keep = self.icons.first_page.clone();
        keep.extend(
            self.start
                .start
                .wanted_icons(scale)
                .iter()
                .map(|request| request.key),
        );
        self.render_device.trim_images(&keep);
    }
}
