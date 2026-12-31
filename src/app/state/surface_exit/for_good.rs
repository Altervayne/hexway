//! Notice chips, balloon banners and quick rings leaving for good: each fades
//! out in place, clicks passing through, held by the exit book until its fade
//! has run, then destroyed; at once without motion.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::super::AppState;
use super::super::ring::{RingWindow, gone_at};
use super::super::screens::NoticeWindow;
use super::super::tray::BannerWindow;
use super::SurfaceId;
use crate::render::{MotionScale, Presence, Timing};
use crate::ui::motion::{CHIP, MENU};

impl AppState {
    /// Let a notice chip go: it fades out in place, clicks passing through,
    /// and is destroyed once its fade has run; at once without motion.
    pub(in crate::app::state) fn let_notice_go(&mut self, notice: Option<NoticeWindow>) {
        if let Some(notice) = notice.filter(|_| self.exit_motion() != MotionScale::Off) {
            let serial = self.exits.next_serial();
            self.exits.notices.hold(serial, notice);
            self.leave_for_good(SurfaceId::Notice(serial), CHIP.exit);
        }
        // Those over it come down.
        self.stand_chips();
    }

    /// Let a balloon banner go, as a notice chip does.
    pub(in crate::app::state) fn let_banner_go(&mut self, banner: Option<BannerWindow>) {
        let Some(banner) = banner.filter(|_| self.exit_motion() != MotionScale::Off) else {
            return;
        };
        let serial = self.exits.next_serial();
        self.exits.banners.hold(serial, banner);
        self.leave_for_good(SurfaceId::Balloon(serial), CHIP.exit);
    }

    /// Let a closed ring go, as a menu leaves; one with a mouse button down
    /// on it keeps taking the clicks, unseen, until that button is up.
    pub(in crate::app::state) fn let_ring_go(&mut self, mut ring: RingWindow) {
        let motion = self.exit_motion();
        let still = motion == MotionScale::Off;
        if still && !ring.button_down() {
            return;
        }
        let leave = if still { Presence::Hidden } else { Presence::FadeOut(MENU.exit) };
        if ring.surface.set_presence(leave, motion).and_then(|()| ring.surface.commit()).is_err() {
            return;
        }
        let serial = self.exits.next_serial();
        self.exits.rings.hold(serial, ring);
        self.book_ring_exit(serial);
    }

    /// Take the closed ring held as `serial` out of sight at once while a
    /// button is down on it. Returns whether it is one, and unseen.
    pub(super) fn keep_ring_unseen(&mut self, serial: u64) -> bool {
        let held = self.exits.rings.get_mut(serial).filter(|ring| ring.button_down());
        held.is_some_and(|ring| {
            let hidden = ring.surface.set_presence(Presence::Hidden, MotionScale::Off);
            hidden.and_then(|()| ring.surface.commit()).is_ok()
        })
    }

    /// Book the end of the closed ring held as `serial`: clicks pass through
    /// it unless a button is down on it.
    pub(in crate::app::state) fn book_ring_exit(&mut self, serial: u64) {
        let Some(ring) = self.exits.rings.get(serial) else {
            return;
        };
        let button_down = ring.button_down();
        ring.handle.set_click_through(!button_down);
        let now = Instant::now();
        let gone = gone_at(now, ring.surface.presence_remaining(now), button_down);
        self.exits.begin(SurfaceId::Ring(serial), gone);
        self.arm_exit_timer();
    }

    /// Fade the window held as `id` out in place over `exit`; one that cannot
    /// fade is destroyed at once.
    fn leave_for_good(&mut self, id: SurfaceId, exit: Timing) {
        if !self.begin_exit(id, Presence::FadeOut(exit), (false, None)) {
            self.finish_exit(id);
        }
    }
}
