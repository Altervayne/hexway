//! Keeping the Windows taskbar hidden while Hexway holds its place. Explorer
//! shows its hidden taskbar on every layout pass (an app docking, a screen
//! changing, Hexway's own bars re-docking): each pass is hidden again, never
//! counted against the takeover, and only Explorer answering every hide at
//! once for 10 s stops the hiding. A restarted Explorer reads auto-hide off,
//! so its new taskbar gets auto-hide back before it is hidden. After every
//! change to Explorer's taskbar, Hexway's bars re-dock, since Explorer's
//! strip comes and goes under them, again on the layout passes that follow
//! while Explorer releases its strip, and its tray looks again so it ends up
//! first, also on every layout pass, since Explorer raises its tray window
//! on one without showing its taskbar. Each second, a hold the restore guard already gave back is
//! followed, and a record deleted mid-hold is written again. A taskbar
//! window Explorer showed with no show event heard (one shown before the
//! listening began, or one that stays shown through later passes) is hidden
//! by level: on every layout pass, at every look at the bands, and each
//! second; too many of those in a short span mean Hexway no longer hears
//! Explorer's shows, and give the taskbar back. Only the held
//! Explorer's windows: a restarted Explorer's wait
//! until its auto-hide is back. A window shown on purpose to free a bar
//! pushed off its edge is neither heard nor hidden while it is exempt.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{
    BandStep, HELD, HoldLook, RehideStep, ShellHands, WayBack, fight_detail, look_at_hold, rehide_after_restart, restart_detail,
    unix_now,
};
use crate::platform::{HangTestThread, TaskbarShowWatch, TrayOrder, hang_for_test, trace_start, windows_taskbar_process};
use crate::ui::LineOffer;
use crate::ui::settings_copy as copy;

/// The bars re-dock after a layout pass at most this often, so their own
/// re-dock never feeds the passes it answers.
const REDOCK_EVERY: Duration = Duration::from_secs(2);

impl AppState {
    /// Listen for Explorer showing its taskbar while Hexway hides it; that
    /// Explorer's windows are the ones the looks hide by level.
    pub(super) fn watch_taskbar(&mut self) {
        let process = windows_taskbar_process();
        self.takeover.explorer = process;
        let watched = self.takeover.watch.as_ref().map(TaskbarShowWatch::process);
        if process.is_some() && process == watched {
            return;
        }
        self.takeover.watch = process.and_then(TaskbarShowWatch::start);
        match (process, &self.takeover.watch) {
            (_, Some(_)) => {}
            (None, None) => eprintln!("hexway: Explorer shows no taskbar to listen to"),
            (Some(_), None) => eprintln!(
                "hexway: the Windows taskbar showing again cannot be heard; while it is held, the next look hides it"
            ),
        }
    }

    /// Explorer showed a window of its taskbar.
    pub(in crate::app::state) fn on_taskbar_shown(&mut self) {
        if !self.takeover.phase.holds() || !HELD.holds() {
            return;
        }
        let now = self.takeover.clock();
        match self.takeover.rehide.shown(now) {
            RehideStep::Hide { new_pass } => {
                if let Some(explorer) = self.takeover.explorer {
                    self.hide_shown_taskbars(explorer, "show");
                }
                let due = self.takeover.redocked_at.is_none_or(|at| now.saturating_sub(at) >= REDOCK_EVERY);
                if new_pass && due {
                    self.after_taskbar_changed();
                } else {
                    self.tray_look_again();
                }
            }
            RehideStep::GiveUp => {
                eprintln!("hexway: the Windows taskbar keeps coming back, so it is left visible");
                let taken_at = self.takeover.hold.map_or(unix_now(), |hold| hold.taken_at);
                trace_start("sustained fight", || fight_detail(unix_now() - taken_at));
                self.bring_taskbar_back(WayBack::ShownAgain);
                self.say_taskbar_line(copy::TASKBAR_KEEPS_COMING_BACK, Some(LineOffer::RetryTaskbar));
            }
        }
    }

    /// Explorer restarted. Its new taskbar reads auto-hide off and reserves
    /// its strip, so auto-hide goes back on as Hexway set it, Explorer is
    /// given a bounded wait to release the strips, then the new windows
    /// hide, and its new process is watched; the bars renew their bands
    /// after this.
    pub(in crate::app::state) fn rehide_after_shell_restart(&mut self) {
        let Some(hold) = self.takeover.hold.filter(|_| self.takeover.phase.holds() && HELD.holds()) else {
            return;
        };
        let explorer_before = self.takeover.explorer;
        rehide_after_restart(self, &hold);
        let new_process = self.takeover.explorer != explorer_before;
        let heard = self.takeover.watch.is_some();
        trace_start("restart re-hide", || restart_detail(new_process, heard));
        self.tray_look_again();
        self.start_band_check();
    }

    /// Explorer's taskbar changed under the bars: they renegotiate their
    /// bands, and the tray looks again.
    pub(super) fn after_taskbar_changed(&mut self) {
        let now = self.takeover.clock();
        self.takeover.redocked_at = Some(now);
        if self.takeover.band.taskbar_changed(now) == BandStep::Renegotiate {
            self.renegotiate_bands();
        }
        self.start_band_check();
        self.tray_look_again();
    }

    /// A layout pass: an appbar moved or the work area changed. Explorer may
    /// have raised its tray window without showing its taskbar, so the tray
    /// looks again; and while Explorer's strip is still being released after
    /// a change, the bands renegotiate once more.
    pub(in crate::app::state) fn on_appbar_layout(&mut self) {
        self.look_at_taskbar_hold("layout");
        let holds = self.takeover.phase.holds();
        let answer = self.takeover.band.answer_layout_pass(self.takeover.clock(), holds);
        if answer.look_again {
            self.tray_look_again();
        }
        if answer.band == BandStep::Renegotiate {
            self.renegotiate_bands();
        }
    }

    /// Run every bar's full negotiation with the shell again: query, set,
    /// move.
    pub(super) fn renegotiate_bands(&mut self) {
        for index in 0..self.bars.len() {
            let (bounds, dpi) = (self.bars[index].monitor_bounds, self.bars[index].handle.dpi());
            if let Err(error) = self.bars[index].reassert_at(bounds, dpi) {
                self.note_render_failure("bar re-dock failed", &error);
            }
            self.draw_bar_now(index);
        }
    }

    /// Have the tray look at its window's place now and twice more.
    fn tray_look_again(&self) {
        if let Some(host) = self.tray.role.host() {
            host.order(TrayOrder::LookAgain);
        }
    }

    /// Look at the hold, `by` naming the look: while it stands, whatever
    /// window of the held Explorer's taskbar shows is hidden.
    pub(super) fn look_at_taskbar_hold(&mut self, by: &'static str) -> HoldLook {
        let (phase, explorer) = (self.takeover.phase, self.takeover.explorer);
        look_at_hold(self, phase, &HELD, explorer, by)
    }

    /// A second passed: a hold the restore guard gave back is followed; while
    /// one stands, a taskbar window that shows unheard is hidden, too many
    /// of those give the taskbar back, and a record deleted is written again.
    pub(super) fn check_hold(&mut self) {
        match self.look_at_taskbar_hold("tick") {
            HoldLook::Beside => {}
            HoldLook::GivenBack => self.bring_taskbar_back(WayBack::Panic),
            HoldLook::Held { .. } => {
                if self.judge_show_events() {
                    return;
                }
                hang_for_test(HangTestThread::Ui);
                self.rewrite_deleted_record();
            }
        }
    }

    /// The record was deleted mid-hold: it is written again.
    fn rewrite_deleted_record(&mut self) {
        let gone = self.takeover.record.as_ref().is_some_and(|record| !record.path().exists());
        if let (true, Some(hold)) = (gone, self.takeover.hold) {
            eprintln!("hexway: the note about Windows' taskbar was deleted, so it is written again");
            let installation = self.takeover.installation.clone().unwrap_or_default();
            if let Some(record) = self.takeover.record.as_mut() {
                record.read(&installation);
            }
            if !self.write_hold(&hold) {
                eprintln!("hexway: the note about Windows' taskbar could not be written again");
            }
        }
    }
}
