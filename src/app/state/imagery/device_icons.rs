//! Icons across a lost render device. The new device holds no image, so the
//! first page's kept pixels go back at once and every other icon is asked for
//! again, from the icon pack first. An ask a worker still holds (waiting for
//! the pack, queued for a lane, or out on one) stays as it is: its answer
//! uploads to the new device, and asking again would send the shell the same
//! job twice. A key the recheck already covered this run is not checked again.

// -- Crate Imports --
use super::super::AppState;
use super::IconState;

impl IconState {
    /// Keep as asked only the keys `pending` says a worker still holds, and
    /// those held back until the apps list lands.
    pub(super) fn keep_pending(&mut self, pending: impl Fn(u64) -> bool) {
        let awaiting = &self.awaiting_apps;
        self.in_flight.retain(|key| pending(*key) || awaiting.holds(*key));
    }
}

impl AppState {
    /// A new device holds no image: put the first page's back, and let every
    /// other icon be asked for again.
    pub(in crate::app::state) fn restore_icons(&mut self) {
        let imagery = self.workers.imagery.as_ref();
        self.icons.keep_pending(|key| imagery.is_some_and(|imagery| imagery.pending(key)));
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::IconState;
    use crate::app::state::imagery_work::{ImageryJob, ImageryWork};
    use crate::platform::{IconPass, IconSource};
    use std::time::Instant;

    #[test]
    fn an_ask_held_back_for_the_apps_list_stays_asked() {
        let source = IconSource::App("Contoso.App".to_owned());
        let job = ImageryJob { key: 7, work: ImageryWork::Icon { source, pixels: 2, pass: IconPass::Cached, link_target: None } };
        let mut icons = IconState { in_flight: vec![7, 8], ..IconState::default() };
        assert!(icons.awaiting_apps.hold(job, false, Instant::now()).is_none(), "held for the list");
        icons.keep_pending(|_| false);
        assert_eq!(icons.in_flight, [7]);
    }

    #[test]
    fn only_the_asks_a_worker_still_holds_stay_asked() {
        let mut icons = IconState { in_flight: vec![7, 8, 9], ..IconState::default() };
        icons.keep_pending(|key| key == 8);
        assert_eq!(icons.in_flight, [8]);
        icons.keep_pending(|_| false);
        assert!(icons.in_flight.is_empty(), "with no worker, every key is asked again");
    }
}
