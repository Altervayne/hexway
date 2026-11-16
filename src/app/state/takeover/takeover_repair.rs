//! Freeing a bar pushed off its edge while Hexway holds the Windows taskbar,
//! on the UI side. The wait for the taskbar's strips runs here, and how it
//! ended is kept for the log. At each look at the bands the docked bars are
//! read edge by edge from their own windows and work areas; only an edge the
//! shell keeps them raised off is read further, so a hold where every bar
//! sits on its edge reads no taskbar window and writes nothing; nor does one
//! whose raised bar the shell would grant its flush band again. A push is
//! said once per hold, then the look runs the step it is due: auto-hide set
//! again exactly as the hold applied it, or one hidden taskbar window of
//! the held Explorer shown on purpose, looked at every 100 ms, and hidden
//! again by Hexway, with the bands renegotiated, once Explorer lets its
//! strip go, it slides away, is gone, or has shown for 2 s. No step leaves
//! auto-hide other than as applied, so a
//! Hexway that ends while a window shows leaves what the restore guard or
//! the next start puts back anyway: every taskbar window shown, and the
//! state recorded before the take.

// -- Std Imports --
use std::path::PathBuf;
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::BAND_REPAIR_TIMER;
use crate::app::takeover::{
    BAND_LOOKS, BandsLog, BarBand, EdgeBands, HELD, LOG_FILE_NAME, Occupant, PushReport, PushedEdge, RepairBudget, RepairStep,
    SHOW_LIMIT, SHOW_POLL, ShellHands, ShowEnd, edge_name, look_label, occupant_of, occupant_text, push_of,
    report_lines, show_end, steps_allowed, taskbar_text, unix_now,
};
use crate::config::DockEdge;
use crate::platform::{
    AppbarReservation, BandReading, ScreenRectangle, TaskbarRelease, TaskbarWindowFacts, auto_hide_holders,
    await_taskbar_release, end_taskbar_exemption, enumerate_monitors, hide_taskbar_window, show_taskbar_window,
    taskbar_state, taskbar_windows_on, trace_start,
};

/// The last look at the bands: a push it still finds after a step is said.
const LAST_LOOK: usize = BAND_LOOKS.len() - 1;

/// A taskbar window shown on purpose, on the screen `monitor`, since `since`
/// on the takeover's clock.
#[derive(Clone, Copy, Debug)]
struct Showing {
    window: isize,
    monitor: ScreenRectangle,
    since: Duration,
}

/// What the takeover keeps of the repair.
#[derive(Debug, Default)]
pub(super) struct BandRepair {
    budget: RepairBudget,
    /// How the last wait for the strips ended.
    release: Option<TaskbarRelease>,
    showing: Option<Showing>,
    log: BandsLog,
}

/// The docked bars, by index, of one edge of one screen pushed off it.
struct PushedGroup {
    monitor: ScreenRectangle,
    edge: DockEdge,
    work_area: ScreenRectangle,
    push: i32,
    bars: Vec<usize>,
    taskbars: Vec<TaskbarWindowFacts>,
    occupant: Occupant,
}

impl AppState {
    /// Wait, bounded, for Explorer to release its taskbar's strips; the
    /// docked bars, reserved since the app was built, tell it on their edges.
    pub(super) fn wait_for_strips(&mut self) {
        let docked: Vec<&AppbarReservation> =
            self.bars.iter().filter(|bar| bar.pop.is_none()).map(|bar| &bar.appbar_reservation).collect();
        let release = await_taskbar_release(&docked);
        trace_start("strip wait", || format!("({release:?})"));
        self.takeover.repair.release = Some(release);
    }

    /// A look at the bands, the `look`-th of its check, counting from 0: a
    /// pushed edge is said and the step due runs. The bands renegotiate
    /// after it, as the look decides.
    pub(super) fn look_for_pushed_bars(&mut self, look: Option<usize>) {
        let held = self.takeover.phase.holds() && HELD.holds();
        let hold = self.takeover.hold.filter(|_| held);
        self.takeover.repair.budget.follow(hold, self.takeover.explorer);
        let (Some(hold), Some(look)) = (hold, look) else {
            return;
        };
        let pushed = self.pushed_groups();
        if pushed.is_empty() {
            if self.takeover.repair.budget.take_stepped() {
                let look = look_label(look);
                self.say_bands(&[format!("hexway: shell bands: look at {look}: every bar sits on its edge")]);
            }
            return;
        }
        if self.takeover.repair.budget.first_said() {
            let edges = pushed.iter().map(|group| self.pushed_edge(group)).collect();
            let report = PushReport {
                at: unix_now(),
                look,
                build: self.takeover.build,
                live: taskbar_state(),
                before: hold.before,
                applied: hold.applied,
                release: self.takeover.repair.release,
                edges,
            };
            self.say_bands(&report_lines(&report));
        } else if look == LAST_LOOK && self.takeover.repair.budget.take_stepped() {
            let (look, said) = (look_label(look), pushed.iter().map(group_text).collect::<Vec<String>>().join("; "));
            self.say_bands(&[format!("hexway: shell bands: look at {look}: still pushed: {said}")]);
        }
        if self.takeover.repair.showing.is_some() || !steps_allowed(taskbar_state(), &hold) {
            return;
        }
        let occupants: Vec<Occupant> = pushed.iter().map(|group| group.occupant).collect();
        match self.takeover.repair.budget.step(look, &occupants, self.takeover.explorer) {
            RepairStep::Nothing => {}
            RepairStep::SetStateAgain => {
                self.set_taskbar_state(hold.applied);
                let applied = hold.applied;
                self.say_bands(&[format!("hexway: shell bands: auto-hide set again as applied ({applied}); the bands renegotiate")]);
            }
            RepairStep::ShowTaskbar { window, .. } => {
                let found = pushed.iter().find_map(|group| {
                    group.taskbars.iter().find(|taskbar| taskbar.window == window).map(|taskbar| (taskbar, group.monitor))
                });
                if let Some((taskbar, monitor)) = found {
                    self.show_pushed_taskbar(taskbar, monitor);
                }
            }
        }
    }

    /// The docked bars of every edge of every screen, grouped, that the
    /// shell keeps raised off their edge, with the taskbar windows of their
    /// screen and what lies under them.
    fn pushed_groups(&self) -> Vec<PushedGroup> {
        let mut groups: Vec<(ScreenRectangle, DockEdge, Vec<usize>)> = Vec::new();
        for (index, bar) in self.bars.iter().enumerate().filter(|(_, bar)| bar.pop.is_none()) {
            let key = (bar.monitor_bounds, bar.spec.edge);
            match groups.iter_mut().find(|(monitor, edge, _)| (*monitor, *edge) == key) {
                Some((_, _, members)) => members.push(index),
                None => groups.push((key.0, key.1, vec![index])),
            }
        }
        let mut pushed = Vec::new();
        for (monitor, edge, members) in groups {
            let work_area = self.bars[members[0]].handle.monitor_work_area().unwrap_or(monitor);
            let rects: Vec<ScreenRectangle> = members.iter().map(|index| self.bars[*index].handle.screen_bounds()).collect();
            let shell_pushes = |outermost: usize| {
                let reading = self.bars[members[outermost]].appbar_reservation.band_reading();
                reading.is_some_and(|reading| reading.queried != reading.desired)
            };
            let Some(push) = push_of(&EdgeBands { edge, monitor, work_area, bars: &rects }, true, shell_pushes) else {
                continue;
            };
            let taskbars = taskbar_windows_on(monitor, work_area);
            let occupant = occupant_of(edge, push, &taskbars);
            pushed.push(PushedGroup { monitor, edge, work_area, push, bars: members, taskbars, occupant });
        }
        pushed
    }

    /// Everything the block says of a pushed edge, read now.
    fn pushed_edge(&self, group: &PushedGroup) -> PushedEdge {
        let first = &self.bars[group.bars[0]];
        let bars = group
            .bars
            .iter()
            .map(|index| BarBand {
                reading: self.bars[*index].appbar_reservation.band_reading(),
                window: self.bars[*index].handle.screen_bounds(),
            })
            .collect();
        PushedEdge {
            device: first.monitor_device_name.clone(),
            monitor: group.monitor,
            work_area: group.work_area,
            dpi: first.handle.dpi(),
            edge: group.edge,
            push: group.push,
            occupant: group.occupant,
            bars,
            taskbars: group.taskbars.clone(),
            holders: auto_hide_holders(group.monitor),
        }
    }

    /// Show the hidden taskbar window `taskbar` of the screen `monitor` on
    /// purpose, looked at on its own timer; one whose timer cannot start, or
    /// that is no longer a taskbar window, is not shown.
    fn show_pushed_taskbar(&mut self, taskbar: &TaskbarWindowFacts, monitor: ScreenRectangle) {
        if self.host.handle().start_interval_timer(BAND_REPAIR_TIMER, SHOW_POLL).is_err() {
            self.say_bands(&["hexway: shell bands: a hidden taskbar window could not be shown: no timer to end it".to_owned()]);
            return;
        }
        if !show_taskbar_window(taskbar.window, SHOW_LIMIT) {
            self.host.handle().stop_timer(BAND_REPAIR_TIMER);
            self.say_bands(&["hexway: shell bands: the hidden taskbar window is gone, so it was not shown".to_owned()]);
            return;
        }
        self.takeover.repair.showing = Some(Showing { window: taskbar.window, monitor, since: self.takeover.clock() });
        let (shown, limit) = (taskbar_text(taskbar), SHOW_LIMIT.as_secs());
        self.say_bands(&[format!("hexway: shell bands: {shown} shown for at most {limit} s")]);
    }

    /// A look at the taskbar window shown on purpose is due.
    pub(in crate::app::state) fn on_band_repair_timer(&mut self) {
        let Some(showing) = self.takeover.repair.showing else {
            self.host.handle().stop_timer(BAND_REPAIR_TIMER);
            return;
        };
        let held = self.takeover.phase.holds() && HELD.holds();
        let window = if held { shown_window(showing) } else { None };
        let released = window.as_ref().is_some_and(|window| {
            let bands: Vec<BandReading> = self.bars.iter().filter_map(|bar| bar.appbar_reservation.band_reading()).collect();
            window.strip_released(showing.monitor, &bands)
        });
        let since = self.takeover.clock().saturating_sub(showing.since);
        if let Some(end) = show_end(held, window.as_ref(), released, since) {
            self.end_shown_taskbar(showing.window, end, since);
        }
    }

    /// The window `window` shown on purpose ends its show as `end`, `since`
    /// after it began: it is no longer exempt, and while the hold stands it
    /// hides again by its handle, whichever process owns it now, every shown
    /// window of the held Explorer's taskbar hides again, and the bands
    /// renegotiate.
    fn end_shown_taskbar(&mut self, window: isize, end: ShowEnd, since: Duration) {
        self.host.handle().stop_timer(BAND_REPAIR_TIMER);
        end_taskbar_exemption();
        self.takeover.repair.showing = None;
        if end != ShowEnd::HoldEnded {
            hide_taskbar_window(window);
            if let Some(explorer) = self.takeover.explorer {
                self.hide_shown_taskbars(explorer, "repair");
            }
            self.renegotiate_bands();
        }
        let (end, since) = (show_end_text(end), since.as_millis());
        self.say_bands(&[format!("hexway: shell bands: the shown taskbar window ended its show: {end} after {since} ms")]);
    }

    /// Say `lines` on stderr and in the log beside the restore record.
    fn say_bands(&mut self, lines: &[String]) {
        let path: Option<PathBuf> = self.takeover.record.as_ref().map(|record| record.path().with_file_name(LOG_FILE_NAME));
        self.takeover.repair.log.write(path.as_deref(), lines);
    }
}

/// The window shown on purpose as read now, `None` once it or its screen is
/// gone.
fn shown_window(showing: Showing) -> Option<TaskbarWindowFacts> {
    let monitor = enumerate_monitors().ok()?.into_iter().find(|monitor| monitor.bounds == showing.monitor)?;
    taskbar_windows_on(monitor.bounds, monitor.work_area).into_iter().find(|taskbar| taskbar.window == showing.window)
}

/// A pushed edge in a look's line: its edge, its screen's corner, the push
/// and what lies under it.
fn group_text(group: &PushedGroup) -> String {
    let ScreenRectangle { left, top, .. } = group.monitor;
    let (edge, push, occupant) = (edge_name(group.edge), group.push, occupant_text(group.occupant));
    format!("{edge} ({left}, {top}) {push} px {occupant}")
}

/// Why a show ended, as a token a reader can search for; at the hold's end
/// the window is left shown.
fn show_end_text(end: ShowEnd) -> &'static str {
    match end {
        ShowEnd::Released => "released",
        ShowEnd::Slid => "slid",
        ShowEnd::Gone => "gone",
        ShowEnd::Bound => "bound",
        ShowEnd::HoldEnded => "hold-ended",
    }
}
