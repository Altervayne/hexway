//! The sound worker's loop against a stand-in: only the newest level reaches
//! the output, a fault is retried after 1, 2 and 5 seconds and then waits for
//! a device change (which starts the tries over), no output reads as such,
//! an output that refuses a level shows as taking none and is tried again
//! after its backoff, and the mixer lists the sessions playing or played in
//! the last minute, drops a stopped row on its own timer, stays open across
//! a device change and stays closed when closed while the output was away.
//! Nothing here touches the real output.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::sound_worker::{self, SoundInput, SoundLoop, SoundSystem};
use crate::app::status::{SoundCommand, SoundState};
use crate::platform::{MixerReading, OutputFault, OutputKind, OutputReading};
use crate::ui::VolumeShown;

/// A stand-in output that records what it is asked.
#[derive(Default)]
struct FakeOutput {
    binds: usize,
    fault: Option<OutputFault>,
    level: f32,
    muted: bool,
    levels_set: Vec<f32>,
    refuses_level: bool,
    mixer_open: bool,
    mixer_opens: usize,
    sessions: Vec<MixerReading>,
    refuses: Vec<u64>,
}

impl SoundSystem for FakeOutput {
    fn bind(&mut self) -> Result<(), OutputFault> {
        self.binds += 1;
        self.mixer_open = false;
        self.fault.map_or(Ok(()), Err)
    }

    fn read(&self) -> Option<OutputReading> {
        Some(OutputReading {
            level: self.level,
            muted: self.muted,
        })
    }

    fn device(&self) -> (String, OutputKind) {
        ("Speakers".to_owned(), OutputKind::Headset)
    }

    fn set_level(&mut self, level: f32) -> bool {
        self.levels_set.push(level);
        if self.refuses_level {
            return false;
        }
        self.level = level;
        true
    }

    fn set_muted(&mut self, muted: bool) -> bool {
        self.muted = muted;
        true
    }

    fn open_mixer(&mut self) -> bool {
        self.mixer_open = true;
        self.mixer_opens += 1;
        true
    }

    fn close_mixer(&mut self) {
        self.mixer_open = false;
    }

    fn read_mixer(&mut self) -> Option<Vec<MixerReading>> {
        self.mixer_open.then(|| self.sessions.clone())
    }

    fn set_session_level(&mut self, key: u64, _level: f32) -> bool {
        !self.refuses.contains(&key)
    }

    fn set_session_muted(&mut self, key: u64, _muted: bool) -> bool {
        !self.refuses.contains(&key)
    }

    fn program_of(&self, process_id: u32) -> String {
        format!(r"C:\Apps\app{process_id}.exe")
    }
}

fn session(key: u64, active: bool, system: bool) -> MixerReading {
    MixerReading {
        key,
        process_id: key as u32,
        system,
        level: 0.5,
        muted: false,
        active,
    }
}

fn command(command: SoundCommand) -> SoundInput {
    SoundInput::Command(command)
}

fn keys(sound: &SoundState) -> Vec<u64> {
    sound.mixer.iter().flatten().map(|row| row.key).collect()
}

fn settable(sound: &SoundState, key: u64) -> Option<bool> {
    sound.mixer.iter().flatten().find(|row| row.key == key).map(|row| row.settable)
}

#[test]
fn only_the_newest_level_of_a_drag_reaches_the_output() {
    let mut output = FakeOutput::default();
    let mut state = SoundLoop::default();
    let now = Instant::now();
    sound_worker::serve(&mut output, &mut state, &[], false, now);
    let dragged: Vec<SoundInput> = (0..=100).map(|level| command(SoundCommand::SetLevel(level))).collect();
    let sound = sound_worker::serve(&mut output, &mut state, &dragged, false, now);
    assert_eq!(output.levels_set, [1.0]);
    assert_eq!(sound.volume, VolumeShown::Level { level: 100, muted: false });
    assert_eq!(output.binds, 1, "a command alone binds nothing again");
    assert_eq!(sound.kind, crate::ui::OutputKind::Headset);
}

#[test]
fn a_silent_service_is_tried_again_after_one_two_and_five_seconds_then_waits() {
    let mut output = FakeOutput {
        fault: Some(OutputFault::Unavailable),
        ..FakeOutput::default()
    };
    let mut state = SoundLoop::default();
    let now = Instant::now();
    let first = sound_worker::serve(&mut output, &mut state, &[], false, now);
    assert_eq!(first.volume, VolumeShown::Unknown);
    let mut waits = vec![state.wait(now)];
    for _ in 0..3 {
        sound_worker::serve(&mut output, &mut state, &[], true, now);
        waits.push(state.wait(now));
    }
    let seconds = Duration::from_secs;
    assert_eq!(waits, [Some(seconds(1)), Some(seconds(2)), Some(seconds(5)), None]);
    sound_worker::serve(&mut output, &mut state, &[SoundInput::DevicesChanged], false, now);
    assert_eq!(state.wait(now), Some(seconds(1)), "a device change starts the tries over");
    output.fault = None;
    let back = sound_worker::serve(&mut output, &mut state, &[SoundInput::DevicesChanged], false, now);
    assert!(matches!(back.volume, VolumeShown::Level { .. }));
    assert_eq!(state.wait(now), None);
    let binds = output.binds;
    sound_worker::serve(&mut output, &mut state, &[], true, now);
    assert_eq!(output.binds, binds, "a wait that ran out binds a working output no more");
    output.fault = Some(OutputFault::NoDevice);
    let gone = sound_worker::serve(&mut output, &mut state, &[SoundInput::DevicesChanged], false, now);
    assert_eq!(gone.volume, VolumeShown::NoOutput);
    assert_eq!(state.wait(now), None, "no device waits for one to arrive");
    let ignored = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::SetLevel(9))], false, now);
    assert_eq!(ignored.volume, VolumeShown::NoOutput);
    assert_eq!(output.levels_set.len(), 0, "nothing is sent to an output that is not there");
}

#[test]
fn a_refused_level_shows_the_output_as_taking_none_until_its_backoff_ends() {
    let mut output = FakeOutput {
        level: 0.4,
        refuses_level: true,
        ..FakeOutput::default()
    };
    let mut state = SoundLoop::default();
    let now = Instant::now();
    let refused = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::SetLevel(60))], false, now);
    assert!(!refused.settable);
    assert_eq!(refused.volume, VolumeShown::Level { level: 40, muted: false }, "the level not applied is never shown");
    assert_eq!(state.wait(now), Some(Duration::from_secs(5)));
    let later = now + Duration::from_secs(5);
    let again = sound_worker::serve(&mut output, &mut state, &[], true, later);
    assert!(again.settable, "the next gesture may try again");
    output.refuses_level = false;
    let taken = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::SetLevel(60))], false, later);
    assert!(taken.settable);
    assert_eq!(taken.volume, VolumeShown::Level { level: 60, muted: false });
}

#[test]
fn the_mixer_lists_what_played_in_the_last_minute_and_system_sounds() {
    let mut output = FakeOutput {
        sessions: vec![session(1, true, false), session(2, false, false), session(3, false, true)],
        refuses: vec![1],
        ..FakeOutput::default()
    };
    let mut state = SoundLoop::default();
    let now = Instant::now();
    let opened = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(true))], false, now);
    assert_eq!(keys(&opened), [1, 3], "never seen playing, session 2 is left out");
    assert_eq!(opened.mixer.as_ref().map(|rows| rows[0].program.clone()), Some(r"C:\Apps\app1.exe".to_owned()));
    output.sessions[0].active = false;
    let later = sound_worker::serve(&mut output, &mut state, &[SoundInput::MixerChanged], false, now + Duration::from_secs(30));
    assert_eq!(keys(&later), [1, 3], "it played half a minute ago");
    assert_eq!(state.wait(now + Duration::from_secs(30)), Some(Duration::from_secs(30)), "its row leaves on a timer");
    let refused = sound_worker::serve(
        &mut output,
        &mut state,
        &[command(SoundCommand::SetSessionLevel(1, 20))],
        false,
        now + Duration::from_secs(31),
    );
    assert_eq!(settable(&refused, 1), Some(false));
    let gone = sound_worker::serve(&mut output, &mut state, &[], true, now + Duration::from_secs(60));
    assert_eq!(keys(&gone), [3], "the minute ran out with no nudge");
    let closed = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(false))], false, now);
    assert_eq!(closed.mixer, None);
    assert!(!output.mixer_open);
}

#[test]
fn a_session_that_played_is_still_listed_when_the_mixer_opens_again_within_the_minute() {
    let mut output = FakeOutput {
        sessions: vec![session(4, true, false)],
        ..FakeOutput::default()
    };
    let mut state = SoundLoop::default();
    let now = Instant::now();
    sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(true))], false, now);
    sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(false))], false, now);
    output.sessions[0].active = false;
    let reopened = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(true))], false, now + Duration::from_secs(20));
    assert_eq!(keys(&reopened), [4]);
    sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(false))], false, now);
    let past = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(true))], false, now + Duration::from_secs(61));
    assert!(keys(&past).is_empty());
}

#[test]
fn a_refusal_does_not_follow_a_key_into_a_new_mixer_or_a_new_binding() {
    let mut output = FakeOutput {
        sessions: vec![session(5, true, false)],
        refuses: vec![5],
        ..FakeOutput::default()
    };
    let mut state = SoundLoop::default();
    let now = Instant::now();
    sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(true))], false, now);
    let refused = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::SetSessionMuted(5, true))], false, now);
    assert_eq!(settable(&refused, 5), Some(false));
    output.refuses.clear();
    sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(false))], false, now);
    let reopened = sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(true))], false, now);
    assert_eq!(settable(&reopened, 5), Some(true), "closing the mixer forgets its refusals");
    output.refuses.push(5);
    sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::SetSessionMuted(5, true))], false, now);
    output.refuses.clear();
    let rebound = sound_worker::serve(&mut output, &mut state, &[SoundInput::DevicesChanged], false, now);
    assert_eq!(settable(&rebound, 5), Some(true), "a new binding forgets them too");
}

#[test]
fn the_mixer_stays_open_across_a_device_change_and_closed_when_closed_while_away() {
    let mut output = FakeOutput {
        sessions: vec![session(6, true, false)],
        ..FakeOutput::default()
    };
    let mut state = SoundLoop::default();
    let now = Instant::now();
    sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(true))], false, now);
    let moved = sound_worker::serve(&mut output, &mut state, &[SoundInput::DevicesChanged], false, now);
    assert!(output.mixer_open && moved.mixer.is_some(), "the mixer opens again on the new output");
    output.fault = Some(OutputFault::Unavailable);
    let away = sound_worker::serve(&mut output, &mut state, &[SoundInput::DevicesChanged], false, now);
    assert_eq!(away.mixer, None);
    sound_worker::serve(&mut output, &mut state, &[command(SoundCommand::Mixer(false))], false, now);
    output.fault = None;
    let opens = output.mixer_opens;
    let back = sound_worker::serve(&mut output, &mut state, &[SoundInput::DevicesChanged], false, now);
    assert_eq!(back.mixer, None);
    assert_eq!(output.mixer_opens, opens, "a mixer closed while the output was away stays closed");
}
