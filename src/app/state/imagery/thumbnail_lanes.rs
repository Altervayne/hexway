//! The lanes the imagery worker hands shell jobs to: those for icons and
//! pictures, and two of their own for file thumbnails, so a thumbnail that is
//! slow or never comes holds back no icon. Both are `ShellLanes`; a job goes
//! to one by its work.

// -- Std Imports --
use std::sync::atomic::AtomicBool;
use std::time::Instant;

// -- Crate Imports --
use super::super::imagery_work::{ImageryJob, ImageryOutcome, ImageryWork};
use super::job_queue::Priority;
use super::shell_lanes::ShellLanes;
use super::slow_sources::SlowSource;
use crate::app::workers::WorkerSpawnError;

/// The thumbnail lanes, by the names their threads and the icon trace give
/// them.
pub(super) const THUMBNAIL_LANES: [&str; 2] = ["thumbnail", "thumbnail-2"];

pub(super) struct Lanes {
    icons: ShellLanes,
    thumbnails: ShellLanes,
}

impl Lanes {
    pub(super) fn new(icons: ShellLanes, thumbnails: ShellLanes) -> Lanes {
        Lanes { icons, thumbnails }
    }

    /// Start the lanes `names` for icons, and the thumbnail lanes, each as
    /// `ShellLanes::spawn` does.
    pub(super) fn spawn<Serve>(
        names: &[&'static str],
        notify: impl Fn() + Clone + Send + 'static,
        make_serve: impl Fn(&'static str) -> Serve,
    ) -> Result<Lanes, WorkerSpawnError>
    where
        Serve: FnMut(ImageryJob, &AtomicBool) -> ImageryOutcome + Send + 'static,
    {
        let icons = ShellLanes::spawn(names, notify.clone(), &make_serve)?;
        Ok(Lanes::new(icons, ShellLanes::spawn(&THUMBNAIL_LANES, notify, make_serve)?))
    }

    /// `icons` beside thumbnail lanes that wake nobody, for a test.
    #[cfg(test)]
    pub(super) fn beside(icons: ShellLanes) -> Lanes {
        let thumbnails = ShellLanes::spawn(&THUMBNAIL_LANES, || {}, |_| super::super::imagery_work::serve);
        Lanes::new(icons, thumbnails.expect("thumbnail lanes"))
    }

    /// Queue `job` at `priority` for its lanes. Returns false when they have
    /// all stopped.
    pub(super) fn queue(&mut self, job: ImageryJob, priority: Priority) -> bool {
        let lanes = if matches!(job.work, ImageryWork::Thumbnail { .. }) { &mut self.thumbnails } else { &mut self.icons };
        lanes.queue(job, priority)
    }

    pub(super) fn hand_out(&mut self) {
        self.icons.hand_out();
        self.thumbnails.hand_out();
    }

    pub(super) fn promote(&mut self, key: u64, priority: Priority) {
        self.icons.promote(key, priority);
        self.thumbnails.promote(key, priority);
    }

    pub(super) fn holds(&self, key: u64) -> bool {
        self.icons.holds(key) || self.thumbnails.holds(key)
    }

    pub(super) fn forget(&mut self, keys: &[u64]) -> Vec<u64> {
        let mut forgotten = self.icons.forget(keys);
        forgotten.extend(self.thumbnails.forget(keys));
        forgotten
    }

    pub(super) fn take(&mut self) -> Vec<ImageryOutcome> {
        let mut outcomes = self.icons.take();
        outcomes.extend(self.thumbnails.take());
        outcomes
    }

    /// The stamps of the images taken; a thumbnail has none.
    pub(super) fn take_stamps(&mut self) -> Vec<(u64, [u64; 2])> {
        self.icons.take_stamps()
    }

    pub(super) fn slow_sources(&self) -> &[SlowSource] {
        self.icons.slow_sources()
    }

    pub(super) fn signal_stop(&self) {
        self.icons.signal_stop();
        self.thumbnails.signal_stop();
    }

    pub(super) fn finish_by(&mut self, deadline: Instant) {
        self.icons.finish_by(deadline);
        self.thumbnails.finish_by(deadline);
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ImageryJob, ImageryOutcome, ImageryWork, Lanes, Priority, ShellLanes, THUMBNAIL_LANES};
    use crate::app::state::imagery_work::ImageryResult;
    use crate::platform::IconResult;
    use std::sync::Arc;
    use std::sync::mpsc::channel;

    #[test]
    fn a_thumbnail_that_never_comes_holds_back_no_icon() {
        let icons = ShellLanes::spawn(&["icon-test"], || {}, |_| {
            |job: ImageryJob, _: &_| ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) }
        });
        let (release, held) = channel::<()>();
        let held = Arc::new(std::sync::Mutex::new(held));
        let thumbnails = ShellLanes::spawn(&THUMBNAIL_LANES, || {}, |_| {
            let held = Arc::clone(&held);
            move |job: ImageryJob, _: &_| {
                let _ = held.lock().expect("the gate").recv();
                ImageryOutcome { job, result: ImageryResult::Pixels(IconResult::Unavailable) }
            }
        });
        let mut lanes = Lanes::new(icons.expect("spawned"), thumbnails.expect("spawned"));
        let thumbnail = |key| ImageryJob { key, work: ImageryWork::Thumbnail { path: "a.png".into(), size: (136, 96) } };
        for key in [1, 2, 3] {
            assert!(lanes.queue(thumbnail(key), Priority::InView));
        }
        assert!(lanes.queue(ImageryJob { key: 4, work: ImageryWork::AccountPicture { size: (1, 1) } }, Priority::InView));
        lanes.hand_out();
        let mut answered = Vec::new();
        while answered.is_empty() {
            std::thread::yield_now();
            answered = lanes.take();
        }
        assert_eq!(answered.iter().map(|outcome| outcome.job.key).collect::<Vec<_>>(), [4]);
        assert!(lanes.holds(1) && lanes.holds(3), "the thumbnails still wait");
        drop(release);
    }
}
