//! A recording from Record to its end, as its chrome shows it: the
//! countdown, the wait for the first frame, recording, paused, and the
//! Discard confirm over either. The time shown runs from the first frame the
//! recorder reports, never from the click, since the recorder takes a moment
//! to deliver one, and paused time is left out. Hexsnap's hotkey cancels the
//! countdown and stops a recording; Esc has no event here, since none of a
//! recording's windows ever takes the keyboard. Discard asks
//! first, on the bar, and its yes arms only after a moment, so neither the
//! click that opened the confirm nor a held key accepts it. A muted track
//! stays in the file and records silence.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::countdown::{CountdownEvent, CountdownStep, RecordCountdown};

/// How long Discard's yes waits before it takes a click.
pub const DISCARD_ARM: Duration = Duration::from_millis(400);

/// Where a recording stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordStage {
    Countdown(RecordCountdown),
    /// The recorder runs and no frame has come yet.
    Starting,
    Recording,
    Paused,
    /// Asked to stop, discard or cancel: nothing more is heard.
    Ending,
}

/// A recording's sound: the tracks chosen before it started.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tracks {
    pub microphone: bool,
    pub system_sound: bool,
}

/// One of the two sound tracks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Track {
    Microphone,
    SystemSound,
}

impl Tracks {
    /// Whether `track` is in, to set.
    pub fn of(&mut self, track: Track) -> &mut bool {
        match track {
            Track::Microphone => &mut self.microphone,
            Track::SystemSound => &mut self.system_sound,
        }
    }

    /// Whether `track` is in the recording, or, for the mutes, muted.
    pub fn has(self, track: Track) -> bool {
        match track {
            Track::Microphone => self.microphone,
            Track::SystemSound => self.system_sound,
        }
    }
}

/// What touches a recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowEvent {
    /// Hexsnap's hotkey or its Snip item.
    Hotkey,
    /// The bar's Cancel, during the countdown.
    Cancel,
    /// The bar's Stop.
    Stop,
    ScreensChanged,
    /// Pause, or Resume.
    PauseOrResume(Instant),
    Mute(Track),
    /// The bar's Discard: its confirm opens.
    DiscardAsked(Instant),
    /// The confirm's Discard, from a key held down when `repeat`.
    DiscardConfirmed { at: Instant, repeat: bool },
    /// The confirm's Keep recording.
    KeepRecording,
    /// The chrome's timer woke.
    Tick(Instant),
    /// The recorder reported its first frame.
    FirstFrame(Instant),
}

/// What the host does after the flow heard something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FlowStep {
    Nothing,
    Redraw,
    /// The countdown shows `seconds`; its timer wakes after `wake`.
    Count { seconds: u32, wake: Duration },
    /// The countdown ran: the recorder starts.
    StartRecorder,
    /// It ended before the recorder started, recording nothing; `screens`
    /// says a change of screens ended it.
    Cancelled { screens: bool },
    /// The recorder stops and keeps its file.
    Stop,
    /// The recorder stops and its file goes.
    Discard,
    /// The recorder pauses, or resumes.
    Pause(bool),
    /// A track was muted, or heard again.
    Muted(Track, bool),
}

/// A recording's flow.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordFlow {
    stage: RecordStage,
    /// When Discard's confirm opened, while it shows.
    confirm: Option<Instant>,
    tracks: Tracks,
    muted: Tracks,
    /// When the first frame came.
    started: Option<Instant>,
    /// The time paused before the pause under way.
    paused_for: Duration,
    paused_at: Option<Instant>,
}

impl RecordFlow {
    /// A recording of `tracks` after a countdown of `seconds` from `now`.
    pub fn new(seconds: u8, tracks: Tracks, now: Instant) -> RecordFlow {
        RecordFlow {
            stage: RecordStage::Countdown(RecordCountdown::new(seconds, now)),
            confirm: None,
            tracks,
            muted: Tracks::default(),
            started: None,
            paused_for: Duration::ZERO,
            paused_at: None,
        }
    }

    pub fn stage(&self) -> RecordStage {
        self.stage
    }

    pub fn tracks(&self) -> Tracks {
        self.tracks
    }

    pub fn muted(&self) -> Tracks {
        self.muted
    }

    /// The file has no `track` after all: it was asked for and could not be
    /// recorded, so its mute goes.
    pub fn lose_track(&mut self, track: Track) {
        *self.tracks.of(track) = false;
        *self.muted.of(track) = false;
    }

    /// Whether Discard's confirm shows.
    pub fn confirming(&self) -> bool {
        self.confirm.is_some()
    }

    /// Whether Discard's yes takes a click at `now`.
    pub fn armed(&self, now: Instant) -> bool {
        self.confirm.is_some_and(|opened| now >= opened + DISCARD_ARM)
    }

    /// The time the bar shows at `now`: none before the first frame.
    pub fn shown_time(&self, now: Instant) -> Option<Duration> {
        let started = self.started?;
        let pausing = self.paused_at.map_or(Duration::ZERO, |paused| now.saturating_duration_since(paused));
        Some(now.saturating_duration_since(started).saturating_sub(self.paused_for + pausing))
    }

    /// How long from `now` until the chrome next changes on its own: a
    /// countdown's second, the time's next second, the confirm's arming.
    pub fn next_wake(&self, now: Instant) -> Option<Duration> {
        let shown = match self.stage {
            RecordStage::Countdown(countdown) => match countdown.step(CountdownEvent::Tick(now)) {
                CountdownStep::Show { wake, .. } => Some(wake),
                _ => Some(Duration::ZERO),
            },
            RecordStage::Recording => self.shown_time(now).map(|time| Duration::from_nanos(1_000_000_000 - u64::from(time.subsec_nanos()))),
            RecordStage::Starting | RecordStage::Paused | RecordStage::Ending => None,
        };
        let arming = self.confirm.map(|opened| (opened + DISCARD_ARM).saturating_duration_since(now)).filter(|wait| !wait.is_zero());
        match (shown, arming) {
            (Some(shown), Some(arming)) => Some(shown.min(arming)),
            (shown, arming) => shown.or(arming),
        }
    }

    /// Fold `event` in.
    pub fn on(&mut self, event: FlowEvent) -> FlowStep {
        match self.stage {
            RecordStage::Countdown(countdown) => self.counting(countdown, event),
            RecordStage::Starting => match event {
                FlowEvent::Hotkey | FlowEvent::Stop => self.end(FlowStep::Stop),
                FlowEvent::FirstFrame(now) => {
                    (self.stage, self.started) = (RecordStage::Recording, Some(now));
                    FlowStep::Redraw
                }
                _ => FlowStep::Nothing,
            },
            RecordStage::Recording | RecordStage::Paused => self.recording(event),
            RecordStage::Ending => FlowStep::Nothing,
        }
    }

    fn counting(&mut self, countdown: RecordCountdown, event: FlowEvent) -> FlowStep {
        let heard = match event {
            FlowEvent::Hotkey => CountdownEvent::Hotkey,
            FlowEvent::Cancel | FlowEvent::Stop => CountdownEvent::Cancel,
            FlowEvent::ScreensChanged => CountdownEvent::ScreensChanged,
            FlowEvent::Tick(now) => CountdownEvent::Tick(now),
            _ => return FlowStep::Nothing,
        };
        match countdown.step(heard) {
            CountdownStep::Cancel { screens } => self.end(FlowStep::Cancelled { screens }),
            CountdownStep::Show { seconds, wake } => FlowStep::Count { seconds, wake },
            CountdownStep::Start => {
                self.stage = RecordStage::Starting;
                FlowStep::StartRecorder
            }
        }
    }

    fn recording(&mut self, event: FlowEvent) -> FlowStep {
        match event {
            FlowEvent::Hotkey | FlowEvent::Stop => self.end(FlowStep::Stop),
            FlowEvent::PauseOrResume(now) => match self.paused_at.take() {
                Some(paused) => {
                    self.paused_for += now.saturating_duration_since(paused);
                    self.stage = RecordStage::Recording;
                    FlowStep::Pause(false)
                }
                None => {
                    (self.paused_at, self.stage) = (Some(now), RecordStage::Paused);
                    FlowStep::Pause(true)
                }
            },
            FlowEvent::Mute(track) if self.tracks.has(track) => {
                let muted = self.muted.of(track);
                *muted = !*muted;
                FlowStep::Muted(track, *muted)
            }
            FlowEvent::DiscardAsked(now) if self.confirm.is_none() => {
                self.confirm = Some(now);
                FlowStep::Redraw
            }
            FlowEvent::DiscardConfirmed { at, repeat: false } if self.armed(at) => self.end(FlowStep::Discard),
            FlowEvent::KeepRecording if self.confirm.take().is_some() => FlowStep::Redraw,
            FlowEvent::Tick(_) => FlowStep::Redraw,
            _ => FlowStep::Nothing,
        }
    }

    fn end(&mut self, step: FlowStep) -> FlowStep {
        (self.stage, self.confirm) = (RecordStage::Ending, None);
        step
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{DISCARD_ARM, FlowEvent, FlowStep, RecordFlow, RecordStage, Track, Tracks};
    use std::time::{Duration, Instant};

    const SILENT: Tracks = Tracks { microphone: false, system_sound: false };

    /// A flow past its countdown, at its first frame at `at`.
    fn recording(at: Instant) -> RecordFlow {
        let mut flow = RecordFlow::new(0, Tracks { microphone: true, system_sound: false }, at);
        assert_eq!(flow.on(FlowEvent::Tick(at)), FlowStep::StartRecorder);
        assert_eq!(flow.on(FlowEvent::FirstFrame(at)), FlowStep::Redraw);
        flow
    }

    #[test]
    fn the_countdown_ends_by_the_hotkey_the_bar_or_the_screens_and_its_end_starts_the_recorder() {
        let now = Instant::now();
        for (event, step) in [
            (FlowEvent::Hotkey, FlowStep::Cancelled { screens: false }),
            (FlowEvent::Cancel, FlowStep::Cancelled { screens: false }),
            (FlowEvent::ScreensChanged, FlowStep::Cancelled { screens: true }),
        ] {
            let mut flow = RecordFlow::new(3, SILENT, now);
            assert_eq!(flow.on(event), step, "{event:?}");
            assert_eq!(flow.stage(), RecordStage::Ending);
            assert_eq!(flow.on(FlowEvent::Tick(now + Duration::from_secs(9))), FlowStep::Nothing, "nothing after its end");
        }
        let mut flow = RecordFlow::new(3, SILENT, now);
        assert_eq!(flow.on(FlowEvent::Tick(now)), FlowStep::Count { seconds: 3, wake: Duration::from_secs(1) });
        assert_eq!(flow.on(FlowEvent::PauseOrResume(now)), FlowStep::Nothing, "nothing to pause yet");
        assert_eq!(flow.on(FlowEvent::Tick(now + Duration::from_secs(3))), FlowStep::StartRecorder);
        assert_eq!(flow.stage(), RecordStage::Starting);
    }

    #[test]
    fn the_time_runs_from_the_first_frame_however_late_it_comes_never_from_the_click() {
        let click = Instant::now();
        let mut flow = RecordFlow::new(0, SILENT, click);
        flow.on(FlowEvent::Tick(click));
        let late = click + Duration::from_millis(1800);
        assert_eq!(flow.shown_time(late), None, "no time before the first frame");
        assert_eq!(flow.next_wake(late), None, "nothing ticks while starting");
        assert_eq!(flow.on(FlowEvent::Tick(late)), FlowStep::Nothing, "the time does not run before the first frame");
        assert_eq!(flow.on(FlowEvent::FirstFrame(late)), FlowStep::Redraw);
        assert_eq!(flow.stage(), RecordStage::Recording);
        assert_eq!(flow.shown_time(late + Duration::from_secs(5)), Some(Duration::from_secs(5)));
        assert_eq!(flow.next_wake(late + Duration::from_millis(5250)), Some(Duration::from_millis(750)));
    }

    #[test]
    fn a_stop_while_starting_stops_the_recorder() {
        for event in [FlowEvent::Hotkey, FlowEvent::Stop] {
            let now = Instant::now();
            let mut flow = RecordFlow::new(0, SILENT, now);
            flow.on(FlowEvent::Tick(now));
            assert_eq!(flow.on(event), FlowStep::Stop, "{event:?}");
            assert_eq!(flow.on(FlowEvent::FirstFrame(now)), FlowStep::Nothing, "a late frame changes nothing");
        }
    }

    #[test]
    fn recording_and_paused_stop_by_the_hotkey_or_the_bar_and_a_change_of_screens_is_the_recorder_s() {
        for paused in [false, true] {
            for event in [FlowEvent::Hotkey, FlowEvent::Stop] {
                let now = Instant::now();
                let mut flow = recording(now);
                if paused {
                    assert_eq!(flow.on(FlowEvent::PauseOrResume(now)), FlowStep::Pause(true));
                }
                assert_eq!(flow.on(FlowEvent::ScreensChanged), FlowStep::Nothing, "the recorder stops for its own screen");
                assert_eq!(flow.on(event), FlowStep::Stop, "{event:?}, paused {paused}");
                assert_eq!(flow.stage(), RecordStage::Ending);
            }
        }
    }

    #[test]
    fn a_pause_holds_the_time_and_leaves_its_length_out() {
        let start = Instant::now();
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let mut flow = recording(start);
        assert_eq!(flow.on(FlowEvent::PauseOrResume(at(10))), FlowStep::Pause(true));
        assert_eq!(flow.stage(), RecordStage::Paused);
        assert_eq!(flow.shown_time(at(25)), Some(Duration::from_secs(10)), "held while paused");
        assert_eq!(flow.next_wake(at(25)), None, "nothing ticks while paused");
        assert_eq!(flow.on(FlowEvent::PauseOrResume(at(30))), FlowStep::Pause(false));
        assert_eq!(flow.shown_time(at(32)), Some(Duration::from_secs(12)));
    }

    #[test]
    fn a_mute_keeps_its_track_and_a_track_not_recorded_has_no_mute() {
        let now = Instant::now();
        let mut flow = recording(now);
        assert_eq!(flow.on(FlowEvent::Mute(Track::Microphone)), FlowStep::Muted(Track::Microphone, true));
        assert!(flow.tracks().has(Track::Microphone), "the track stays in the file");
        assert!(flow.muted().has(Track::Microphone));
        assert_eq!(flow.on(FlowEvent::Mute(Track::Microphone)), FlowStep::Muted(Track::Microphone, false));
        assert_eq!(flow.on(FlowEvent::Mute(Track::SystemSound)), FlowStep::Nothing, "no track is added mid-way");
        assert!(!flow.tracks().has(Track::SystemSound));
    }

    #[test]
    fn a_track_lost_at_the_start_takes_its_mute_with_it() {
        let mut flow = recording(Instant::now());
        flow.on(FlowEvent::Mute(Track::Microphone));
        flow.lose_track(Track::Microphone);
        assert!(!flow.tracks().has(Track::Microphone) && !flow.muted().has(Track::Microphone));
        assert_eq!(flow.on(FlowEvent::Mute(Track::Microphone)), FlowStep::Nothing, "no mute without its track");
    }

    #[test]
    fn discard_asks_first_arms_late_and_never_takes_the_opening_click_or_a_repeat() {
        let opened = Instant::now();
        let mut flow = recording(opened);
        assert_eq!(flow.on(FlowEvent::DiscardAsked(opened)), FlowStep::Redraw);
        assert!(flow.confirming() && !flow.armed(opened));
        assert_eq!(flow.next_wake(opened + Duration::from_millis(100)), Some(Duration::from_millis(300)), "wakes to arm");
        let early = opened + DISCARD_ARM - Duration::from_millis(1);
        assert_eq!(flow.on(FlowEvent::DiscardConfirmed { at: early, repeat: false }), FlowStep::Nothing);
        let armed = opened + DISCARD_ARM;
        assert_eq!(flow.on(FlowEvent::DiscardConfirmed { at: armed, repeat: true }), FlowStep::Nothing, "a held key");
        assert_eq!(flow.stage(), RecordStage::Recording, "it records behind the confirm");
        assert_eq!(flow.on(FlowEvent::KeepRecording), FlowStep::Redraw);
        assert!(!flow.confirming());
        assert_eq!(flow.on(FlowEvent::DiscardConfirmed { at: armed, repeat: false }), FlowStep::Nothing, "closed");
        flow.on(FlowEvent::DiscardAsked(armed));
        assert_eq!(flow.on(FlowEvent::DiscardConfirmed { at: armed + DISCARD_ARM, repeat: false }), FlowStep::Discard);
        assert_eq!(flow.stage(), RecordStage::Ending);
    }

    #[test]
    fn a_paused_recording_can_be_discarded_and_the_hotkey_still_stops_behind_the_confirm() {
        let now = Instant::now();
        let mut flow = recording(now);
        flow.on(FlowEvent::PauseOrResume(now));
        flow.on(FlowEvent::DiscardAsked(now));
        assert_eq!(flow.on(FlowEvent::DiscardConfirmed { at: now + DISCARD_ARM, repeat: false }), FlowStep::Discard);
        let mut flow = recording(now);
        flow.on(FlowEvent::DiscardAsked(now));
        assert_eq!(flow.on(FlowEvent::Hotkey), FlowStep::Stop, "the hotkey keeps the file");
        assert!(!flow.confirming());
    }
}
