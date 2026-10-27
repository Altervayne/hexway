//! Notice chips and balloon banners leaving for good: each fades out in
//! place, clicks passing through, held by the exit book until its fade has
//! run, then destroyed; at once without motion.

// -- Crate Imports --
use super::super::AppState;
use super::super::screens::NoticeWindow;
use super::super::tray::BannerWindow;
use super::SurfaceId;
use crate::render::{MotionScale, Presence};
use crate::ui::motion::CHIP;

impl AppState {
    /// Let a notice chip go: it fades out in place, clicks passing through,
    /// and is destroyed once its fade has run; at once without motion.
    pub(in crate::app::state) fn let_notice_go(&mut self, notice: Option<NoticeWindow>) {
        let Some(notice) = notice.filter(|_| self.exit_motion() != MotionScale::Off) else {
            return;
        };
        let serial = self.exits.next_serial();
        self.exits.notices.hold(serial, notice);
        self.leave_for_good(SurfaceId::Notice(serial));
    }

    /// Let a balloon banner go, as a notice chip does.
    pub(in crate::app::state) fn let_banner_go(&mut self, banner: Option<BannerWindow>) {
        let Some(banner) = banner.filter(|_| self.exit_motion() != MotionScale::Off) else {
            return;
        };
        let serial = self.exits.next_serial();
        self.exits.banners.hold(serial, banner);
        self.leave_for_good(SurfaceId::Balloon(serial));
    }

    /// Fade the window held as `id` out in place; one that cannot fade is
    /// destroyed at once.
    fn leave_for_good(&mut self, id: SurfaceId) {
        if !self.begin_exit(id, Presence::FadeOut(CHIP.exit), (false, None)) {
            self.finish_exit(id);
        }
    }
}
