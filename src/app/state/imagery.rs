//! Icons, from the imagery worker to the device. Start says which icons its
//! view wants at the exact pixel size; each one the device does not hold and
//! no request is out for goes to the worker, first from the shell's cache and
//! then, if that misses, extracted. The pixels upload on the UI thread. The
//! first page's icons keep a copy in memory, so a rebuilt device shows them
//! at once; everything else is asked for again as it is wanted. An icon on
//! its way shows as loading; a source the shell cannot give an icon for is
//! marked on the device and keeps its initial. A tile's own picture goes
//! the same way, decoded for its exact box; one that cannot be read leaves
//! the tile its automatic look. Its answers are taken in `imagery_drain`.

// Submodules.
mod imagery_drain;
mod window_icon_keys;
#[cfg(test)]
mod work_tests;

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use super::icon_trace::{self, Kind, Milestone};
use super::imagery_work::{ImageryJob, ImageryWork, work_of};
use window_icon_keys::WindowIconKeys;
use crate::config::resolve_start_layout;
use crate::platform::{IconSource, ImagePixels};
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
    pub(super) first_page: Vec<u64>,
    /// The keys Start's view asked for since it last hid.
    pub(super) start_asked: Vec<u64>,
    /// The first page's pixels, for a rebuilt device.
    kept: Vec<(u64, ImagePixels)>,
    /// The first page's icons were asked for once the apps were known.
    pub(super) prefetched: bool,
    /// The keys window-own icons were asked for under.
    window_keys: WindowIconKeys,
}

impl AppState {
    /// Ask for every icon Start's view wants that the device lacks.
    pub(super) fn request_wanted_icons(&mut self) {
        if !self.start.visible || self.render_device_lost {
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.start.dpi);
        let wanted = self.start.start.wanted_icons(scale);
        for request in &wanted {
            if !self.icons.start_asked.contains(&request.key) {
                self.icons.start_asked.push(request.key);
            }
        }
        self.request_icons(wanted);
    }

    pub(super) fn request_icons(&mut self, wanted: Vec<IconRequest>) {
        if self.workers.imagery.is_none() {
            return;
        }
        // A window that is gone frees its icons; one that redrew keeps its
        // old image until the new one lands (`imagery_drain`).
        let model = &self.windows.model;
        let tracked = |bits: isize, process_id: u32| {
            model.entry(bits).is_some_and(|entry| entry.window().process_id() == process_id)
        };
        let gone = self.icons.window_keys.note(&wanted, tracked);
        self.retire_window_icons(&gone);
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
            self.trace_ask(&job);
            if imagery.worker.request(job) {
                self.icons.in_flight.push(request.key);
            }
        }
    }

    /// Tell the icon trace, when it runs, that `job` is handed over now and
    /// whom it is for.
    fn trace_ask(&self, job: &ImageryJob) {
        if !icon_trace::is_on() {
            return;
        }
        let kind = match &job.work {
            ImageryWork::WindowIcon { .. } => Kind::WindowIcon,
            ImageryWork::Icon { source: IconSource::Jump(_), .. } => Kind::JumpList,
            ImageryWork::Picture { .. } | ImageryWork::AccountPicture { .. } => Kind::Picture,
            _ if self.windows.bar_icon_keys.contains(&job.key) => Kind::Bar,
            _ if self.icons.first_page.contains(&job.key) || self.icons.start_asked.contains(&job.key) => Kind::StartTile,
            _ => Kind::Other,
        };
        icon_trace::stamp(job.key, kind, matches!(job.work, ImageryWork::Icon { source: IconSource::App(_), .. }));
    }

    /// Mark the icon trace's milestones that the device's images now
    /// settle, and write what it holds. Nothing runs while it is off.
    pub(super) fn note_icon_trace(&self) {
        let milestones = [
            (Milestone::BarIconsSettled, &self.windows.bar_icon_keys, true),
            (Milestone::StartFirstPageSettled, &self.icons.first_page, self.icons.prefetched),
        ];
        for (milestone, keys, asked) in milestones {
            let answered = |key: &u64| {
                self.render_device.holds_image(*key) || self.icons.unavailable.iter().any(|(unavailable, _)| unavailable == key)
            };
            if icon_trace::wants(milestone) && asked && !keys.is_empty() && keys.iter().all(answered) {
                icon_trace::milestone(milestone);
            }
        }
        icon_trace::flush();
    }

    /// Ask, once the apps are known, for the first page's icons at Start's
    /// scale, so the first open draws icons rather than initials.
    pub(super) fn prefetch_first_page_icons(&mut self) {
        self.icons.prefetched = true;
        let layout = resolve_start_layout(
            self.settings.session.store().start(),
            &self.settings.effective.launcher.entries,
        );
        let Some(page) = layout.pages.first() else {
            return;
        };
        let scale = DpiScale::from_dots_per_inch(self.start.dpi);
        let wanted = page_icon_requests(page, scale, self.start.start.app_list());
        self.icons.first_page = wanted.iter().map(|request| request.key).collect();
        self.request_icons(wanted);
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
}
