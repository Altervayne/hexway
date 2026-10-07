//! Icons, from the imagery worker to the device. Start says which icons its
//! view wants at the exact pixel size; each one the device does not hold and
//! no request is out for goes to the worker, first from the shell's cache and
//! then, if that misses, extracted. The pixels upload on the UI thread. The
//! first page's icons keep a copy in memory, so a rebuilt device shows them
//! at once; everything else is asked for again as it is wanted. A source the
//! shell cannot give an icon for keeps its initial.

// -- Std Imports --
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::AppState;
use crate::app::request_worker::{
    OutcomeQueue, RequestWorker, ServeOrder, outcome_queue, take_outcomes,
};
use crate::config::resolve_start_layout;
use crate::error::Error;
use crate::platform::{IconPass, IconResult, IconSource, ImagePixels, SystemEvent, shell_icon};
use crate::render::DpiScale;
use crate::ui::{IconOf, IconRequest, page_icon_requests};

/// How long a source the shell had no icon for keeps its initial before the
/// icon is asked for again: a drive may come back, an app may be repaired.
const UNAVAILABLE_RETRY: Duration = Duration::from_secs(60);

/// One icon to extract.
pub(in crate::app) struct IconJob {
    key: u64,
    source: IconSource,
    pixels: u32,
    pass: IconPass,
}

/// What the worker found for one icon.
pub(in crate::app) struct IconOutcome {
    job: IconJob,
    result: IconResult,
}

/// The imagery worker and the queue it answers through.
pub(in crate::app) struct ImageryWorker {
    pub(in crate::app) worker: RequestWorker<IconJob>,
    pub(in crate::app) outcomes: OutcomeQueue<IconOutcome>,
}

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

fn serve(job: IconJob, _: &AtomicBool) -> IconOutcome {
    let result = shell_icon(&job.source, job.pixels, job.pass);
    IconOutcome { job, result }
}

fn source_of(of: &IconOf) -> IconSource {
    match of {
        IconOf::App(name) => IconSource::App(name.clone()),
        IconOf::Path(path) => IconSource::Path(path.clone()),
    }
}

impl AppState {
    /// Start the imagery worker.
    pub(super) fn spawn_imagery_worker(&mut self) -> Result<(), Error> {
        let outcomes = outcome_queue();
        let poster = self.host.handle().worker_poster();
        let worker = RequestWorker::spawn(
            "imagery",
            ServeOrder::NewestFirst,
            std::sync::Arc::clone(&outcomes),
            move || {
                if let Err(error) = poster.post_signal(SystemEvent::WorkResultsReady) {
                    eprintln!("hexway: an icon could not be reported: {error}");
                }
            },
            serve,
        )
        .map_err(crate::app::Error::from)?;
        self.workers.imagery = Some(ImageryWorker { worker, outcomes });
        Ok(())
    }

    /// Ask for every icon Start's view wants that the device lacks.
    pub(super) fn request_wanted_icons(&mut self) {
        if !self.start.visible || self.render_device_lost {
            return;
        }
        let scale = DpiScale::from_dots_per_inch(self.start.dpi);
        let wanted = self.start.start.wanted_icons(scale);
        self.request_icons(wanted);
    }

    fn request_icons(&mut self, wanted: Vec<IconRequest>) {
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
            let job = IconJob {
                key: request.key,
                source: source_of(&request.of),
                pixels: request.pixels,
                pass: IconPass::Cached,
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
        let mut uploaded = false;
        let mut failure = None;
        let mut again = Vec::new();
        for IconOutcome { job, result } in outcomes {
            self.icons.in_flight.retain(|key| *key != job.key);
            match result {
                IconResult::Pixels(pixels) => {
                    if self.render_device_lost {
                        continue;
                    }
                    if let Err(error) = self.render_device.upload_image(job.key, &pixels) {
                        failure = Some(error);
                        continue;
                    }
                    if self.icons.first_page.contains(&job.key) {
                        self.icons.kept.retain(|(key, _)| *key != job.key);
                        self.icons.kept.push((job.key, pixels));
                    }
                    uploaded = true;
                }
                IconResult::NotCached => again.push(IconJob {
                    pass: IconPass::Full,
                    ..job
                }),
                IconResult::Unavailable => {
                    self.icons.unavailable.retain(|(key, _)| *key != job.key);
                    self.icons.unavailable.push((job.key, Instant::now()));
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
        if uploaded && self.start.visible {
            self.start.start.icons_arrived();
            self.start.handle.invalidate_all();
        }
    }

    /// The installed apps changed: an icon the shell had none for may exist
    /// now.
    pub(super) fn forget_unavailable_icons(&mut self) {
        self.icons.unavailable.clear();
    }

    /// A new device holds no image: put the first page's back, and let every
    /// other icon be asked for again.
    pub(super) fn restore_icons(&mut self) {
        self.icons.in_flight.clear();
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
