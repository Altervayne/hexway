//! App icons asked for before the installed apps are known. An app that is
//! not packaged may be a shortcut to a network path, which only the apps
//! list tells, so its icon waits here rather than going to the shell. When
//! the list lands, each is given its shortcut's target: one behind the
//! network is answered as having no icon on the UI thread, the rest are
//! queued at their rank. A packaged app, a path and every other kind go out
//! at once. None waits forever: when the list read fails, or the list has
//! not landed `WAIT_FOR_APPS` after the first held ask, the held asks go out
//! unscreened at their rank.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::super::imagery_work::{ImageryJob, ImageryResult, ImageryWork, behind_network};
use crate::platform::{IconResult, IconSource};

/// How long a held ask waits for the apps list before it goes out
/// unscreened.
const WAIT_FOR_APPS: Duration = Duration::from_secs(10);

/// The jobs waiting for the apps list.
#[derive(Default)]
pub(in crate::app::state) struct AwaitingApps {
    held: Vec<ImageryJob>,
    /// When the first of `held` was held.
    since: Option<Instant>,
}

impl AwaitingApps {
    /// Hold `job`, at `now`, while the apps are not `known` and it is a
    /// non-packaged app's icon; otherwise give it back to go out now.
    pub(in crate::app::state) fn hold(&mut self, job: ImageryJob, known: bool, now: Instant) -> Option<ImageryJob> {
        let waits = matches!(&job.work, ImageryWork::Icon { source: IconSource::App(name), .. } if !name.contains('!'));
        if known || !waits {
            return Some(job);
        }
        self.since.get_or_insert(now);
        self.held.retain(|held| held.key != job.key);
        self.held.push(job);
        None
    }

    /// Whether a job under `key` is held.
    pub(in crate::app::state) fn holds(&self, key: u64) -> bool {
        self.held.iter().any(|held| held.key == key)
    }

    /// Whether the held asks have waited `WAIT_FOR_APPS` by `now`.
    pub(in crate::app::state) fn overdue(&self, now: Instant) -> bool {
        self.since.is_some_and(|since| now.saturating_duration_since(since) >= WAIT_FOR_APPS)
    }

    /// Every held job, unscreened, as asked.
    pub(in crate::app::state) fn release_unscreened(&mut self) -> Vec<ImageryJob> {
        self.since = None;
        std::mem::take(&mut self.held)
    }

    /// Give every held job its shortcut's target by `link_of`, and part them
    /// into those to queue and those behind the network.
    pub(in crate::app::state) fn release(&mut self, link_of: impl Fn(&str) -> Option<String>) -> (Vec<ImageryJob>, Vec<ImageryJob>) {
        let mut held = self.release_unscreened();
        for job in &mut held {
            if let ImageryWork::Icon { source: IconSource::App(name), link_target, .. } = &mut job.work {
                *link_target = link_of(name);
            }
        }
        held.into_iter().partition(|job| !matches!(&job.work, ImageryWork::Icon { link_target: Some(target), .. } if behind_network(target)))
    }
}

impl AppState {
    /// The apps list landed: queue the app icons that waited for it at
    /// their ranks, and answer those behind the network as having none.
    pub(in crate::app::state) fn ask_awaiting_app_icons(&mut self) {
        self.icons.rechecks.apps_landed();
        let lookup = &self.windows.lookup;
        let (to_queue, behind) = self.icons.awaiting_apps.release(|name| lookup.app_named(name).and_then(|app| app.link_target.clone()));
        self.queue_released(to_queue);
        let settled = !behind.is_empty();
        if let Some(imagery) = &mut self.workers.imagery {
            for job in behind {
                imagery.settle(job, ImageryResult::Pixels(IconResult::Unavailable));
            }
        }
        if settled {
            self.drain_icons();
        }
    }

    /// The apps list could not be read: the held app icons go out
    /// unscreened, and the recheck lane waits for it no longer.
    pub(in crate::app::state) fn release_awaiting_app_icons(&mut self) {
        self.icons.rechecks.apps_landed();
        let held = self.icons.awaiting_apps.release_unscreened();
        self.queue_released(held);
    }

    /// The held app icons go out unscreened once they waited too long for
    /// the apps list, which may still land. Checked on the clock's tick and
    /// each drain.
    pub(in crate::app::state) fn release_overdue_app_icons(&mut self) {
        if self.icons.awaiting_apps.overdue(Instant::now()) {
            let held = self.icons.awaiting_apps.release_unscreened();
            self.queue_released(held);
        }
    }

    /// Queue `jobs` let go from the wait at their ranks, and hand out.
    fn queue_released(&mut self, jobs: Vec<ImageryJob>) {
        if jobs.is_empty() {
            return;
        }
        for job in jobs {
            let (key, priority) = (job.key, self.icon_priority(job.key));
            self.trace_ask(&job);
            if !self.workers.imagery.as_mut().is_some_and(|imagery| imagery.queue(job, priority)) {
                self.icons.in_flight.retain(|held| *held != key);
            }
        }
        if let Some(imagery) = &mut self.workers.imagery {
            imagery.hand_out();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AwaitingApps, ImageryJob, ImageryWork, WAIT_FOR_APPS};
    use crate::platform::{IconPass, IconSource};
    use std::time::{Duration, Instant};

    fn icon(key: u64, source: IconSource) -> ImageryJob {
        ImageryJob { key, work: ImageryWork::Icon { source, pixels: 24, pass: IconPass::Cached, link_target: None } }
    }

    fn app(key: u64, name: &str) -> ImageryJob {
        icon(key, IconSource::App(name.to_owned()))
    }

    fn keys(jobs: &[ImageryJob]) -> Vec<u64> {
        jobs.iter().map(|job| job.key).collect()
    }

    #[test]
    fn an_app_asked_before_the_list_lands_waits_and_is_screened_when_it_lands() {
        let (mut awaiting, now) = (AwaitingApps::default(), Instant::now());
        assert!(awaiting.hold(app(1, "Contoso.Share.Tool"), false, now).is_none(), "not handed out before the list");
        assert!(awaiting.hold(app(2, "Contoso.Local.Tool"), false, now).is_none());
        assert!(awaiting.hold(app(2, "Contoso.Local.Tool"), false, now).is_none(), "asked again, held once");
        assert!(awaiting.hold(app(3, "Contoso.Store_8wekyb3d8bbwe!App"), false, now).is_some(), "a packaged app is no shortcut");
        assert!(awaiting.hold(icon(4, IconSource::Path(r"\\server\share\tool.exe".to_owned())), false, now).is_some(), "a path goes now");
        assert!(awaiting.hold(app(5, "Contoso.Later.Tool"), true, now).is_some(), "once the list is known, an app goes now");
        let link_of = |name: &str| match name {
            "Contoso.Share.Tool" => Some(r"\\server\share\tool.exe".to_owned()),
            "Contoso.Local.Tool" => Some(r"C:\Tools\tool.exe".to_owned()),
            _ => None,
        };
        let (to_queue, behind) = awaiting.release(link_of);
        assert_eq!(keys(&to_queue), [2], "a local shortcut is queued");
        assert_eq!(keys(&behind), [1], "one behind the network has no icon");
        let Some(ImageryWork::Icon { link_target, .. }) = to_queue.first().map(|job| &job.work) else {
            panic!("an icon was queued");
        };
        assert_eq!(link_target.as_deref(), Some(r"C:\Tools\tool.exe"), "and carries its target");
        let (to_queue, behind) = awaiting.release(link_of);
        assert!(to_queue.is_empty() && behind.is_empty(), "released once");
        assert!(!awaiting.overdue(now + WAIT_FOR_APPS), "nothing held, nothing overdue");
    }

    #[test]
    fn held_asks_go_out_unscreened_once_the_list_is_overdue() {
        let (mut awaiting, first) = (AwaitingApps::default(), Instant::now());
        assert!(awaiting.hold(app(1, "Contoso.Share.Tool"), false, first).is_none());
        assert!(awaiting.hold(app(2, "Contoso.Local.Tool"), false, first + Duration::from_secs(9)).is_none());
        assert!(!awaiting.overdue(first + WAIT_FOR_APPS - Duration::from_millis(1)), "timed from the first held ask");
        assert!(awaiting.overdue(first + WAIT_FOR_APPS));
        let released = awaiting.release_unscreened();
        assert_eq!(keys(&released), [1, 2], "in the order asked, each queued at its rank by the caller");
        assert!(released.iter().all(|job| matches!(&job.work, ImageryWork::Icon { link_target: None, .. })), "unscreened, as before the wait");
        assert!(!awaiting.overdue(first + WAIT_FOR_APPS * 2), "the clock restarts with the next held ask");
    }

    #[test]
    fn a_failed_list_read_lets_every_held_ask_go_unscreened() {
        let mut awaiting = AwaitingApps::default();
        assert!(awaiting.hold(app(1, "Contoso.Share.Tool"), false, Instant::now()).is_none());
        assert_eq!(keys(&awaiting.release_unscreened()), [1], "let go at once, not after the wait");
        assert!(awaiting.release_unscreened().is_empty());
    }
}
