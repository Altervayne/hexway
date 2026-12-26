//! The self-checks of what Hexway asks of Explorer with no documented
//! contract, on the UI side. A take checks the bars' appbar copy before
//! Hexway's tray is first, then that its tray window comes first, the probe
//! icon, and that Explorer's tray names a window for apps' badges, whose
//! failure only routes badges off. While held, taskbar windows found shown
//! whose show event never came count toward giving the taskbar back. A tray
//! command for the desktop or the Run dialog is looked at for a second after
//! each use; one that opened nothing gives way to its chord for the session.
//! The keyboard given back from the hidden taskbar is looked at once, best
//! effort, and only traced. A probe icon inconclusive twice, unanswered or
//! sent while Hexway's tray window did not stay first, says one line on
//! stderr and passes. Every other failure says one line, the Windows build
//! in it, on stderr and in `shell-bands.log`.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use crate::app::takeover::{
    BandsLog, CommandStep, LOG_FILE_NAME, ProbeVerdict, ShellTouch, TakeStage, TouchOutcome, UnheardShows, WayBack, forced_failure,
    judge_appbar_copy, judge_icon_probes, judge_tray_command, probe_verdict_word, touch_detail, touch_failed_line, touch_inconclusive_line,
    verdict,
};
use crate::platform::{
    CopyReading, TimerId, TrayOrder, WindowHandle, await_tray_first, end_tray_command_look, explorer_names_taskband,
    forget_unheard_finds, hidden_taskbar_front, look_at_tray_command, probe_tray_icon, settle_unheard_shows, stop_tray_commands,
    trace_probe_detail, trace_start,
};

/// The repeating look at a tray command just asked for, and how often.
const TRAY_COMMAND_TIMER: TimerId = TimerId(70);
const TRAY_COMMAND_POLL: Duration = Duration::from_millis(100);
/// How long the look waits for the command to be posted at all: it goes
/// out from a posted message, or as its chord instead.
const POSTED_WAIT: Duration = Duration::from_secs(2);

/// What the UI keeps for the checks.
#[derive(Debug, Default)]
pub(super) struct TouchSide {
    /// The unheard shows of the hold that stands.
    unheard: UnheardShows,
    /// When the look at a tray command began.
    command_look: Option<Instant>,
    /// The probe detail of a probe that held was traced this session.
    held_probe_said: bool,
}

impl AppState {
    /// Run a take's checks at `stage`. Returns the first that failed; the
    /// badges' check never fails the take, it routes badges off.
    pub(super) fn check_take_touches(&mut self, stage: TakeStage) -> Result<(), ShellTouch> {
        let forced = forced_failure();
        if stage == TakeStage::BeforeTray {
            let readings: Vec<CopyReading> = self.bars.iter().flat_map(|bar| bar.appbar_reservation.copy_readings()).collect();
            trace_start("appbar copy checked", String::new);
            return judge_appbar_copy(&readings, forced);
        }
        let tray_first = await_tray_first();
        trace_start("tray first checked", String::new);
        verdict(ShellTouch::FirstTray, tray_first, forced)?;
        let owner = self.host.handle();
        let held_said = &mut self.takeover.touches.held_probe_said;
        // Each probe that did not hold is traced, and the first that held.
        let probe = || {
            let probe = probe_tray_icon(owner);
            let word = probe_verdict_word(&probe, forced);
            if word != "held" || !std::mem::replace(held_said, true) {
                trace_probe_detail(&probe, word);
            }
            probe
        };
        if let ProbeVerdict::Inconclusive(touch, doubt) = judge_icon_probes(probe, forced)? {
            let build = self.takeover.build;
            trace_start("self-check inconclusive", || touch_detail(touch, build));
            eprintln!("{}", touch_inconclusive_line(touch, build, doubt));
        }
        if verdict(ShellTouch::Taskband, explorer_names_taskband(), forced).is_err() {
            if let Some(host) = self.tray.role.host() {
                host.order(TrayOrder::BadgesOff);
            }
            self.say_touch_failed(ShellTouch::Taskband, TouchOutcome::BadgesOff);
        }
        trace_start("taskband checked", String::new);
        Ok(())
    }

    /// Say that the check of `touch` failed and what followed: a trace
    /// line, and one line on stderr and in `shell-bands.log`.
    pub(super) fn say_touch_failed(&mut self, touch: ShellTouch, outcome: TouchOutcome) {
        let build = self.takeover.build;
        trace_start("self-check failed", || touch_detail(touch, build));
        let path = self.takeover.record.as_ref().map(|record| record.path().with_file_name(LOG_FILE_NAME));
        BandsLog::default().write(path.as_deref(), &[touch_failed_line(touch, build, outcome)]);
    }

    /// A take stood: the hold's unheard shows count from nothing.
    pub(super) fn start_touch_watch(&mut self) {
        forget_unheard_finds();
        self.takeover.touches.unheard = UnheardShows::default();
    }

    /// While held, on the tick: count the shows whose event never came;
    /// Explorer showing its taskbar where Hexway no longer hears it, too
    /// often, gives the taskbar back. Returns whether it did.
    pub(super) fn judge_show_events(&mut self) -> bool {
        let now = self.takeover.clock();
        self.takeover.touches.unheard.note(settle_unheard_shows(now), now);
        let too_many = self.takeover.touches.unheard.too_many(now);
        if verdict(ShellTouch::ShowEvents, !too_many, forced_failure()).is_ok() {
            return false;
        }
        self.say_touch_failed(ShellTouch::ShowEvents, TouchOutcome::GivenBack);
        self.bring_taskbar_back(WayBack::WindowsChanged(ShellTouch::ShowEvents));
        true
    }

    /// The desktop or the Run dialog was just asked for: look at what its
    /// tray command opens, if one goes out.
    pub(in crate::app::state) fn watch_tray_command(&mut self) {
        end_tray_command_look();
        let started = self.host.handle().start_interval_timer(TRAY_COMMAND_TIMER, TRAY_COMMAND_POLL).is_ok();
        self.takeover.touches.command_look = started.then(Instant::now);
    }

    /// The tray command's look on `window`, when `timer` is it. Returns
    /// whether it was.
    pub(in crate::app::state) fn on_touch_timer(&mut self, window: WindowHandle, timer: TimerId) -> bool {
        if window != self.host.handle() || timer != TRAY_COMMAND_TIMER {
            return false;
        }
        let began = self.takeover.touches.command_look;
        let step = match look_at_tray_command() {
            Some(look) => judge_tray_command(&look, forced_failure()),
            None if began.is_some_and(|began| began.elapsed() < POSTED_WAIT) => CommandStep::Waiting,
            // It went as its chord, or never went.
            None => CommandStep::Opened,
        };
        if step == CommandStep::Waiting {
            return true;
        }
        window.stop_timer(TRAY_COMMAND_TIMER);
        self.takeover.touches.command_look = None;
        end_tray_command_look();
        if step == CommandStep::Failed {
            stop_tray_commands();
            self.say_touch_failed(ShellTouch::TrayCommands, TouchOutcome::ChordInstead);
        }
        true
    }

    /// The keyboard was given back from Explorer's hidden taskbar: a trace
    /// line when it is still there. Best effort, and nothing follows.
    pub(in crate::app::state) fn check_keyboard_back(&self) {
        if verdict(ShellTouch::KeyboardBack, !hidden_taskbar_front(), forced_failure()).is_err() {
            let build = self.takeover.build;
            trace_start("self-check failed", || touch_detail(ShellTouch::KeyboardBack, build));
        }
    }
}
