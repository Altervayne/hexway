//! Quiet mode and Focus as the UI thread holds them: the state the person
//! set, whether Windows says the person presents, the lines held back, and
//! what the bars show of it. What calms the bar is worked out on the clock's
//! tick, on each act, and when presenting may have changed (a fullscreen
//! window, a display change, each new minute): Windows is asked then without
//! waiting, and what it last said stands until it answers. A change only
//! repaints what it touches. When the calm ends, the line saying what came
//! in shows, then each held line as the run chip frees up. The state reaches
//! `state.ini` only on the person's act, never when a time passes.

// -- Std Imports --
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

// -- Crate Imports --
use super::super::AppState;
use super::super::tray::name_calls_at_calm_end;
use crate::app::quiet::{Calm, HeldLines, LineKind, QuietState, minutes_left};
use crate::app::settings_writer::WriterCommand;
use crate::calendar::{WallTime, ZoneProvider, wall_of_instant};
use crate::config::{QuietRecord, QuietUntil};
use crate::platform::{ForeignWindow, WindowsZones, ask_presenting, presenting_last};
use crate::ui::copy::Phrase;
use crate::ui::{AttentionShown, LineOffer, LogoState, QuietShown};

/// How long a held line, or the line saying what came in, shows.
const LINE_SHOWN_FOR: Duration = Duration::from_secs(8);

/// Quiet mode and Focus on the UI thread.
pub(in crate::app::state) struct QuietSide {
    pub(super) state: QuietState,
    pub(super) held: HeldLines,
    /// Windows says the person presents, as last read.
    pub(in crate::app::state) presenting: bool,
    /// What calmed the bar when it was last shown, and how it showed.
    pub(in crate::app::state) calm: Calm,
    shown: QuietShown,
    /// Quiet mode's tile and Focus's in quick settings, as last shown.
    tiles: (QuietShown, QuietShown),
    pub(super) logo: LogoState,
    /// The minute presenting was last asked about in.
    minute: i64,
    /// Lines to show once the chip is free, in order.
    waiting: Vec<Phrase>,
}

/// Now, in seconds since 1970 UTC.
pub(in crate::app::state) fn now_utc() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |elapsed| elapsed.as_secs() as i64)
}

/// The local hour and minute `instant` falls on.
pub(super) fn local_clock(instant: i64) -> (u8, u8) {
    let wall = WallTime::from_wall_seconds(wall_of_instant(WindowsZones.local().as_ref(), instant));
    wall.map_or((0, 0), |wall| (wall.hour() as u8, wall.minute() as u8))
}

/// What the Notifications element shows of `calm` at `now`, with `clock`
/// the local hour and minute of an instant.
pub(super) fn quiet_shown(calm: Calm, now: i64, clock: &dyn Fn(i64) -> (u8, u8)) -> QuietShown {
    match calm {
        Calm::Off => QuietShown::Off,
        Calm::Quiet(QuietUntil::At(instant)) => QuietShown::Quiet { until: Some(clock(instant)) },
        Calm::Quiet(QuietUntil::ByHand) => QuietShown::Quiet { until: None },
        Calm::Presenting => QuietShown::Presenting,
        Calm::Focus { until, .. } => QuietShown::Focus { minutes_left: minutes_left(until, now) },
    }
}

/// How much of a call for attention plays under `calm`: Quiet mode keeps
/// the plate still, Focus keeps the pip alone.
pub(super) fn attention_shown(calm: Calm) -> AttentionShown {
    match calm {
        Calm::Off => AttentionShown::Full,
        Calm::Quiet(_) | Calm::Presenting => AttentionShown::Still,
        Calm::Focus { .. } => AttentionShown::PipOnly,
    }
}

/// What the logo carries of `calm` at `now`, when nothing outranks it.
pub(super) fn logo_calm(calm: Calm, now: i64) -> LogoState {
    match calm {
        Calm::Off => LogoState::Rest,
        Calm::Quiet(_) | Calm::Presenting => LogoState::Quiet,
        Calm::Focus { started, until } => LogoState::focus(until - now, until - started),
    }
}

impl QuietSide {
    /// What `record`, read from `state.ini`, keeps, at this moment.
    pub(in crate::app::state) fn new(record: &QuietRecord) -> QuietSide {
        QuietSide {
            state: QuietState::from_record(record, now_utc()),
            held: HeldLines::default(),
            presenting: false,
            calm: Calm::Off,
            shown: QuietShown::Off,
            tiles: (QuietShown::Off, QuietShown::Off),
            logo: LogoState::Rest,
            minute: -1,
            waiting: Vec::new(),
        }
    }

    /// What calms the bar at `now`; a presentation only when `follows` says
    /// that the setting wants it.
    fn calm_at(&self, now: i64, follows: bool) -> Calm {
        self.state.calm(now, self.presenting && follows)
    }

    /// Whether Quiet mode, and whether a focus session, runs at `now`.
    pub(in crate::app::state) fn running(&self, now: i64) -> (bool, bool) {
        (self.state.quiet_on(now), self.state.focus_on(now))
    }
}

impl AppState {
    /// Work out what calms the bar now and show it where it changed. When
    /// the calm ends, what it held comes out.
    pub(in crate::app::state) fn follow_quiet(&mut self) {
        let now = now_utc();
        let side = &mut self.status.quiet;
        let calm = side.calm_at(now, self.settings.effective.quiet.presenting);
        let previous = std::mem::replace(&mut side.calm, calm);
        if calm != previous || matches!(calm, Calm::Focus { .. }) {
            side.shown = quiet_shown(calm, now, &local_clock);
        }
        let (shown, attention, logo) = (side.shown, attention_shown(calm), logo_calm(calm, now));
        let logo_moved = std::mem::replace(&mut side.logo, logo) != logo;
        let (presenting, badges_hidden) = (side.presenting, self.tray.badges.overlays_hidden);
        for bar in &mut self.bars {
            let badges = bar.bar.set_presenting(presenting) | bar.bar.set_overlays_hidden(badges_hidden);
            if bar.bar.set_quiet(shown) | bar.bar.set_attention(attention) | badges {
                bar.handle.invalidate_all();
            }
        }
        self.refresh_start_badges();
        self.follow_board_hiding();
        if logo_moved {
            self.refresh_bar_connection();
        }
        let focus_ended = matches!(previous, Calm::Focus { .. }) && !matches!(calm, Calm::Focus { .. });
        if focus_ended || previous.is_on() && !calm.is_on() {
            name_calls_at_calm_end(self, previous);
            let lines = self.status.quiet.held.ended(previous, now, calm);
            self.status.quiet.waiting.extend(lines);
            self.deliver_held_line();
        }
        if calm != previous {
            self.refresh_hover_card();
        }
        let tiles = self.calm_tiles();
        if std::mem::replace(&mut self.status.quiet.tiles, tiles) != tiles {
            self.refresh_status_feed();
        }
    }

    /// Quiet mode's tile and Focus's in quick settings, each as its own
    /// switch shows it.
    pub(super) fn calm_tiles(&self) -> (QuietShown, QuietShown) {
        let now = now_utc();
        let side = &self.status.quiet;
        let presenting = side.presenting && self.settings.effective.quiet.presenting;
        let (quiet, focus) = side.state.apart(now, presenting);
        (quiet_shown(quiet, now, &local_clock), quiet_shown(focus, now, &local_clock))
    }

    /// The clock's tick: presenting is asked about again each new minute.
    pub(in crate::app::state) fn tick_quiet(&mut self) {
        let minute = now_utc().div_euclid(60);
        if minute != self.status.quiet.minute {
            self.status.quiet.minute = minute;
            self.ask_presenting();
        }
        self.follow_quiet();
    }

    /// A fullscreen window or the displays changed: read presenting again.
    pub(in crate::app::state) fn read_presenting(&mut self) {
        self.ask_presenting();
        self.follow_quiet();
    }

    /// Ask Windows whether the person presents, its last answer standing
    /// until `on_presenting_read`; a duplicated screen is seen at once.
    fn ask_presenting(&mut self) {
        ask_presenting(self.host.handle().worker_poster());
        self.status.quiet.presenting = presenting_last();
    }

    /// Windows answered that the person began or stopped presenting.
    pub(in crate::app::state) fn on_presenting_read(&mut self) {
        self.status.quiet.presenting = presenting_last();
        self.follow_quiet();
    }

    /// The next line Quiet mode or Focus held, once the run chip is free.
    pub(in crate::app::state) fn deliver_held_line(&mut self) {
        if self.status.quiet.waiting.is_empty() || self.runs.runner.line_offer().is_some() {
            return;
        }
        let line = self.status.quiet.waiting.remove(0);
        self.runs.runner.note_line(line, None, LINE_SHOWN_FOR, Instant::now());
        self.after_runner_input(Vec::new());
    }

    /// Say `line`, of `kind`, on the run chip for `shown_for`, offering the
    /// button `offer` names, unless the calm holds it until it ends: then it
    /// comes out later without the offer. Returns whether it shows now.
    pub(in crate::app::state) fn say_line(
        &mut self,
        kind: LineKind,
        line: Phrase,
        offer: Option<LineOffer>,
        shown_for: Duration,
    ) -> bool {
        let calm = self.status.quiet.calm;
        let Some(line) = self.status.quiet.held.offer(kind, line, calm) else {
            return false;
        };
        self.runs.runner.note_line(line, offer, shown_for, Instant::now());
        self.after_runner_input(Vec::new());
        true
    }

    /// The window `bits` newly asked for attention: its app is named when
    /// the calm ends.
    pub(in crate::app::state) fn note_wanted(&mut self, bits: isize) {
        let calm = self.status.quiet.calm;
        if !calm.is_on() {
            return;
        }
        let Some(window) = self.windows.model.entry(bits).map(|entry| entry.reading.window) else {
            return;
        };
        let name = self.arranged_name(window).render(self.catalog());
        self.status.quiet.held.wanted(name, calm);
    }

    /// The calm `ended` held the call of `window`, still unseen: its app is
    /// named with those that asked for attention.
    pub(in crate::app::state) fn name_at_calm_end(&mut self, window: ForeignWindow, ended: Calm) {
        let name = self.arranged_name(window).render(self.catalog());
        self.status.quiet.held.wanted(name, ended);
    }

    /// Keep the state in `state.ini`: the person just acted.
    pub(super) fn save_quiet_state(&self) {
        let record = self.status.quiet.state.record();
        match (&self.workers.settings_writer, &self.screens.state_path) {
            (Some(writer), Some(path)) => {
                let _ = writer.command_sender().send(WriterCommand::Quiet(path.clone(), record));
            }
            _ => eprintln!("hexway: state.ini is not saved; Quiet mode and Focus end with this run"),
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{QuietSide, attention_shown, logo_calm, quiet_shown};
    use crate::app::quiet::Calm;
    use crate::config::{QuietRecord, QuietUntil};
    use crate::platform::hear_presenting;
    use crate::ui::{AttentionShown, LogoState, QuietShown};

    const NOW: i64 = 1_791_812_400;

    /// Windows' answers reach a real host window through its message loop;
    /// the application around the state is read from its source.
    #[test]
    fn quiet_mode_follows_a_presentation_as_the_host_hears_it_begin_and_end() {
        let mut side = QuietSide::new(&QuietRecord::default());
        assert_eq!(side.calm_at(NOW, true), Calm::Off);
        let mut calms = Vec::new();
        hear_presenting(&[true, false, true], |presenting| {
            side.presenting = presenting;
            calms.push((side.calm_at(NOW, true), side.calm_at(NOW, false)));
        });
        let presenting = (Calm::Presenting, Calm::Off);
        assert_eq!(calms, [presenting, (Calm::Off, Calm::Off), presenting], "only as the setting wants it");
        let routes = include_str!("../tick_work.rs");
        assert!(routes.contains("SystemEvent::PresentingRead => self.on_presenting_read(),"));
        let source = include_str!("quiet_side.rs");
        let heard = source.split_once("fn on_presenting_read(&mut self) {").expect("it is heard").1;
        let heard = heard.split_once("\n    }\n").expect("closed").0;
        assert_eq!(
            heard.lines().map(str::trim).filter(|line| !line.is_empty()).collect::<Vec<_>>(),
            ["self.status.quiet.presenting = presenting_last();", "self.follow_quiet();"]
        );
    }

    #[test]
    fn each_calm_shows_on_the_bell_the_window_list_and_the_logo() {
        let clock = |instant: i64| (((instant / 3600) % 24) as u8, ((instant / 60) % 60) as u8);
        assert_eq!(quiet_shown(Calm::Off, NOW, &clock), QuietShown::Off);
        assert_eq!(quiet_shown(Calm::Quiet(QuietUntil::At(NOW + 1800)), NOW, &clock), QuietShown::Quiet { until: Some((14, 10)) });
        assert_eq!(quiet_shown(Calm::Quiet(QuietUntil::ByHand), NOW, &clock), QuietShown::Quiet { until: None });
        assert_eq!(quiet_shown(Calm::Presenting, NOW, &clock), QuietShown::Presenting);
        let focus = Calm::Focus { started: NOW - 420, until: NOW + 1080 };
        assert_eq!(quiet_shown(focus, NOW, &clock), QuietShown::Focus { minutes_left: 18 });
        assert_eq!(attention_shown(Calm::Off), AttentionShown::Full);
        assert_eq!(attention_shown(Calm::Presenting), AttentionShown::Still);
        assert_eq!(attention_shown(Calm::Quiet(QuietUntil::ByHand)), AttentionShown::Still);
        assert_eq!(attention_shown(focus), AttentionShown::PipOnly);
        assert_eq!(logo_calm(Calm::Off, NOW), LogoState::Rest);
        assert_eq!(logo_calm(Calm::Presenting, NOW), LogoState::Quiet);
        assert_eq!(logo_calm(focus, NOW), LogoState::focus(1080, 1500));
    }
}
