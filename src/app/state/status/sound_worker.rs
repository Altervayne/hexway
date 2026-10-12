//! The sound worker: Core Audio on its own thread in the multithreaded
//! apartment. Its loop parks until a command or a nudge arrives, takes
//! everything waiting, serves only the newest command of each kind, binds
//! the default output again after a device change, reads the whole state and
//! puts it in the status slot, waking the UI thread only when it changed.
//! When the audio service does not answer it tries again after 1, 2 and 5
//! seconds, then waits for the next device change. An output that refuses a
//! level shows as taking none for 5 seconds, then is tried again. The
//! mixer's sessions are read only while the panel shows them, and a stopped
//! row leaves on the loop's own timer. What it talks to is a trait, so
//! the loop is tested against a stand-in and never touches the real output.

// -- Std Imports --
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use crate::app::loop_worker::{Batch, LoopInput, LoopWorker, next_batch};
use super::core_audio::CoreAudio;
use super::mixer_rows::MixerRows;
use crate::app::status::{SoundCommand, SoundState, StatusSection, StatusSlot, coalesce_sound, next_epoch, publish_sound};
use crate::error::Error;
use crate::platform::{MixerReading, Nudge, OutputFault, OutputKind, OutputReading, SystemEvent};
use crate::ui::copy::ShownText;
use crate::ui::{OutputKind as ShownKind, VolumeShown};

/// How long after the audio service stops answering each try comes.
const RETRIES: [Duration; 3] = [Duration::from_secs(1), Duration::from_secs(2), Duration::from_secs(5)];
/// How long an output that refused a level or a mute shows as taking none
/// before the next gesture tries it again.
const REFUSAL_BACKOFF: Duration = Duration::from_secs(5);

/// What arrives on the sound worker's channel.
pub(in crate::app) enum SoundInput {
    Command(SoundCommand),
    /// The default device or a device's state changed.
    DevicesChanged,
    /// The output's level or mute changed.
    VolumeChanged,
    /// A mixer session arrived or changed.
    MixerChanged,
}

/// The sound worker.
pub(in crate::app) type SoundWorker = LoopWorker<SoundInput>;

/// What the loop needs of Core Audio.
pub(super) trait SoundSystem {
    /// Bind the default output again.
    fn bind(&mut self) -> Result<(), OutputFault>;
    fn read(&self) -> Option<OutputReading>;
    fn device(&self) -> (String, OutputKind);
    fn set_level(&mut self, level: f32) -> bool;
    fn set_muted(&mut self, muted: bool) -> bool;
    fn open_mixer(&mut self) -> bool;
    fn close_mixer(&mut self);
    /// The sessions read again, while the mixer is open.
    fn read_mixer(&mut self) -> Option<Vec<MixerReading>>;
    fn set_session_level(&mut self, key: u64, level: f32) -> bool;
    fn set_session_muted(&mut self, key: u64, muted: bool) -> bool;
    /// The program a process runs, empty when it cannot be read.
    fn program_of(&self, process_id: u32) -> String;
}

/// What the loop keeps between batches.
#[derive(Default)]
pub(super) struct SoundLoop {
    /// The output is bound; `Some` fault while it is not.
    fault: Option<OutputFault>,
    bound_once: bool,
    retries: usize,
    /// The panel shows the mixer: its sessions are read, and it opens again
    /// once the output is bound.
    mixer_wanted: bool,
    /// When the output last refused a level or a mute.
    refused_at: Option<Instant>,
    /// The mixer sessions that refused a change, until the mixer closes or
    /// the output is bound again.
    unsettable: Vec<u64>,
    rows: MixerRows,
}

impl SoundLoop {
    /// How long to wait for input at `now` before the loop has something to
    /// do on its own: a try of the service, the end of a refusal's backoff,
    /// or a stopped mixer row's minute running out.
    pub(super) fn wait(&self, now: Instant) -> Option<Duration> {
        let retry = (self.fault == Some(OutputFault::Unavailable)).then(|| RETRIES.get(self.retries.saturating_sub(1)).copied()).flatten();
        let refusal = self.refused_at.map(|at| (at + REFUSAL_BACKOFF).saturating_duration_since(now)).filter(|left| !left.is_zero());
        let leave = if self.mixer_wanted && self.fault.is_none() { self.rows.next_leave(now) } else { None };
        [retry, refusal, leave].into_iter().flatten().min()
    }
}

/// Serve one batch: bind when needed, run the newest commands, read, and
/// return the state now. A wait that ran out tries the service again only
/// while it does not answer.
pub(super) fn serve(
    system: &mut dyn SoundSystem,
    state: &mut SoundLoop,
    inputs: &[SoundInput],
    timed_out: bool,
    now: Instant,
) -> SoundState {
    let devices = inputs.iter().any(|input| matches!(input, SoundInput::DevicesChanged));
    let retry_due = timed_out && state.fault == Some(OutputFault::Unavailable);
    if !state.bound_once || devices || retry_due {
        state.bound_once = true;
        if devices {
            state.retries = 0;
        }
        bind(system, state);
    }
    if state.refused_at.is_some_and(|at| now.saturating_duration_since(at) >= REFUSAL_BACKOFF) {
        state.refused_at = None;
    }
    let commands: Vec<SoundCommand> = inputs
        .iter()
        .filter_map(|input| match input {
            SoundInput::Command(command) => Some(*command),
            _ => None,
        })
        .collect();
    for command in coalesce_sound(&commands) {
        run(system, state, command, now);
    }
    read_state(system, state, now)
}

/// Bind the default output, opening the mixer again when the panel shows it.
fn bind(system: &mut dyn SoundSystem, state: &mut SoundLoop) {
    match system.bind() {
        Ok(()) => {
            state.fault = None;
            state.retries = 0;
            state.refused_at = None;
            state.unsettable.clear();
            if state.mixer_wanted {
                state.mixer_wanted = system.open_mixer();
            }
        }
        Err(fault) => {
            state.fault = Some(fault);
            if fault == OutputFault::Unavailable {
                state.retries += 1;
                if state.retries > RETRIES.len() {
                    eprintln!("hexway: the audio service does not answer; the volume waits for a device change");
                }
            }
        }
    }
}

/// Run one command. Opening and closing the mixer is kept while the output
/// is away, for when it is bound again; every other command needs it.
fn run(system: &mut dyn SoundSystem, state: &mut SoundLoop, command: SoundCommand, now: Instant) {
    match command {
        SoundCommand::Mixer(true) if !state.mixer_wanted => {
            state.mixer_wanted = state.fault.is_some() || system.open_mixer();
        }
        SoundCommand::Mixer(false) if state.mixer_wanted => {
            system.close_mixer();
            state.mixer_wanted = false;
            state.unsettable.clear();
        }
        SoundCommand::Mixer(_) => {}
        _ if state.fault.is_some() => {}
        SoundCommand::SetLevel(level) => note_output(state, system.set_level(f32::from(level.min(100)) / 100.0), now),
        SoundCommand::SetMuted(muted) => note_output(state, system.set_muted(muted), now),
        SoundCommand::SetSessionLevel(key, level) => {
            let taken = system.set_session_level(key, f32::from(level.min(100)) / 100.0);
            note_settable(state, key, taken);
        }
        SoundCommand::SetSessionMuted(key, muted) => {
            let taken = system.set_session_muted(key, muted);
            note_settable(state, key, taken);
        }
    }
}

fn note_output(state: &mut SoundLoop, taken: bool, now: Instant) {
    state.refused_at = if taken { None } else { Some(now) };
}

fn note_settable(state: &mut SoundLoop, key: u64, taken: bool) {
    state.unsettable.retain(|unsettable| *unsettable != key);
    if !taken {
        state.unsettable.push(key);
    }
}

/// The whole state now.
fn read_state(system: &mut dyn SoundSystem, state: &mut SoundLoop, now: Instant) -> SoundState {
    let volume = match (state.fault, system.read()) {
        (Some(OutputFault::NoDevice), _) => VolumeShown::NoOutput,
        (None, Some(reading)) => VolumeShown::Level {
            level: (reading.level.clamp(0.0, 1.0) * 100.0).round() as u8,
            muted: reading.muted,
        },
        _ => VolumeShown::Unknown,
    };
    let (device, kind) = if state.fault.is_none() { system.device() } else { (String::new(), OutputKind::Speakers) };
    let readings = if state.mixer_wanted && state.fault.is_none() { system.read_mixer() } else { None };
    let mixer = readings.map(|readings| {
        let program_of = |process_id: u32| system.program_of(process_id);
        state.rows.shown(&readings, &state.unsettable, &program_of, now)
    });
    SoundState {
        volume,
        device: ShownText::clean(&device),
        kind: match kind {
            OutputKind::Speakers => ShownKind::Speakers,
            OutputKind::Headset => ShownKind::Headset,
        },
        settable: state.refused_at.is_none(),
        mixer,
    }
}

impl AppState {
    /// Start the sound worker, unless it runs already.
    pub(in crate::app::state) fn ensure_sound_worker(&mut self) -> Result<(), Error> {
        if self.workers.sound.is_some() {
            return Ok(());
        }
        let slot = Arc::clone(&self.status.slot);
        let epoch = next_epoch(&slot, StatusSection::Sound);
        let poster = self.host.handle().worker_poster();
        let worker = LoopWorker::spawn("sound", move |receiver, callbacks| {
            let nudge = |input: fn() -> SoundInput| -> Nudge {
                let sender = callbacks.clone();
                Arc::new(move || {
                    let _ = sender.send(LoopInput::Work(input()));
                })
            };
            let mut system = CoreAudio::new([
                nudge(|| SoundInput::DevicesChanged),
                nudge(|| SoundInput::VolumeChanged),
                nudge(|| SoundInput::MixerChanged),
            ]);
            let notify = move || {
                let _ = poster.post_signal(SystemEvent::StatusChanged);
            };
            run_loop(&receiver, &mut system, (&slot, epoch), &notify);
        })
        .map_err(crate::app::Error::from)?;
        self.workers.sound = Some(worker);
        Ok(())
    }
}

/// The worker's loop, until it is stopped: the first pass binds the output
/// with nothing waiting.
fn run_loop(
    receiver: &Receiver<LoopInput<SoundInput>>,
    system: &mut dyn SoundSystem,
    (slot, epoch): (&StatusSlot, u64),
    notify: &dyn Fn(),
) {
    let mut state = SoundLoop::default();
    let mut batch = Batch {
        inputs: Vec::new(),
        stop: false,
        timed_out: false,
    };
    while !batch.stop {
        let sound = serve(system, &mut state, &batch.inputs, batch.timed_out, Instant::now());
        if publish_sound(slot, epoch, sound) {
            notify();
        }
        batch = next_batch(receiver, state.wait(Instant::now()));
    }
}
