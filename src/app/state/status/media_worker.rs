//! The media worker: Windows' media sessions on their own thread in the
//! multithreaded apartment, apart from the sound worker so a frozen player
//! can never hold a volume change behind it. Its loop parks until a command
//! or a nudge arrives, sends the commands (never waiting for the player's
//! answer, which only nudges), reads every session again and puts the whole
//! media state in the status slot, waking the UI thread only when it changed.
//! Text is cleaned before it leaves the worker, the current session is
//! found by the app id Windows names it by, and a timeline the player has not moved keeps its anchor, so an unchanged
//! session reads as unchanged. When Windows' session manager does not
//! answer, it tries again after 5 and 30 seconds, then at the next command.

// -- Std Imports --
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use crate::app::loop_worker::{LoopInput, LoopWorker, serve_batches};
use crate::app::status::{
    Art, MediaCommand, MediaSession, MediaState, StatusSection, StatusSlot, anchor_of, coalesce_media, current_token,
    follow_playback, hold_good, next_epoch, publish_media, rebased, ticks_span,
};
use crate::error::Error;
use crate::platform::{
    MediaAction, MediaReading, MediaSessions, Nudge, PlaybackState, SessionReading, SystemEvent,
    TimelineReading, system_ticks,
};
use crate::ui::copy::ShownText;
use crate::ui::{Playback, TimelineAnchor, Transport};

/// How long after the session manager does not answer each try comes.
const RETRIES: [Duration; 2] = [Duration::from_secs(5), Duration::from_secs(30)];

/// What arrives on the media worker's channel.
pub(in crate::app) enum MediaInput {
    Command(MediaCommand),
    /// A session arrived, left, or changed.
    Changed,
}

/// The media worker.
pub(in crate::app) type MediaWorker = LoopWorker<MediaInput>;

/// What the loop needs of Windows' media sessions.
pub(super) trait MediaSystem {
    /// Ask for the session manager, unless it answered already. Returns
    /// whether it is there.
    fn open(&mut self) -> bool;
    fn read(&mut self) -> Option<MediaReading>;
    fn command(&mut self, token: u64, action: MediaAction) -> bool;
}

/// How long after a seek the sessions are read once more, for a player that
/// publishes its new timeline late.
const SEEK_REREAD: Duration = Duration::from_millis(400);

/// A session's last reading and the anchor made of it.
struct Kept {
    token: u64,
    timeline: TimelineReading,
    playback: PlaybackState,
    title: String,
    artist: String,
    anchor: Option<TimelineAnchor>,
}

/// What the loop keeps between batches.
#[derive(Default)]
pub(super) struct MediaLoop {
    opened: bool,
    tries: usize,
    anchors: Vec<Kept>,
    /// When the extra read after a seek is due.
    reread: Option<Instant>,
    /// When the last batch was served, which the reread is counted from.
    served: Option<Instant>,
}

impl MediaLoop {
    pub(super) fn wait(&self) -> Option<Duration> {
        let retry = (!self.opened).then(|| RETRIES.get(self.tries.saturating_sub(1)).copied()).flatten();
        let reread = self.reread.zip(self.served).map(|(due, served)| due.saturating_duration_since(served));
        match (retry, reread) {
            (Some(retry), Some(reread)) => Some(retry.min(reread)),
            (retry, reread) => retry.or(reread),
        }
    }
}

/// Serve one batch: open when needed, send the commands, read, and return
/// the state now; `now_ticks` is `now` on the clock timelines are stamped
/// with.
pub(super) fn serve(
    system: &mut dyn MediaSystem,
    state: &mut MediaLoop,
    inputs: &[MediaInput],
    now_ticks: i64,
    now: Instant,
) -> MediaState {
    let commands: Vec<MediaCommand> = inputs
        .iter()
        .filter_map(|input| match input {
            MediaInput::Command(command) => Some(*command),
            MediaInput::Changed => None,
        })
        .collect();
    state.served = Some(now);
    if state.reread.is_some_and(|due| now >= due) {
        state.reread = None;
    }
    if !state.opened {
        state.opened = system.open();
        state.tries = if state.opened || !commands.is_empty() { 0 } else { state.tries + 1 };
    }
    if !state.opened {
        return MediaState::Unavailable;
    }
    for command in coalesce_media(&commands) {
        system.command(command.token, command.action);
        if let MediaAction::Seek(target) = command.action {
            move_to_seek(state, command.token, target, now);
        }
    }
    let Some(reading) = system.read() else {
        return MediaState::Unavailable;
    };
    state.anchors.retain(|kept| reading.sessions.iter().any(|session| session.token == kept.token));
    let sessions = reading
        .sessions
        .iter()
        .map(|session| shown_session(state, session, now_ticks, now))
        .collect();
    let listed: Vec<(u64, &str, bool)> = reading
        .sessions
        .iter()
        .map(|session| (session.token, session.app_id.as_str(), session.state == PlaybackState::Playing))
        .collect();
    MediaState::Sessions {
        current: current_token(reading.current_app.as_deref(), &listed),
        sessions,
    }
}

/// Moves a session's held anchor to a seek's target, so the thumb stays at the
/// click until the player reports, and schedules one more read.
fn move_to_seek(state: &mut MediaLoop, token: u64, target: i64, now: Instant) {
    state.reread = Some(now + SEEK_REREAD);
    if let Some(kept) = state.anchors.iter_mut().find(|kept| kept.token == token) {
        let elapsed = ticks_span(target.saturating_sub(kept.timeline.start));
        kept.anchor = kept.anchor.map(|anchor| rebased(anchor, elapsed, now));
    }
}

/// A session as the snapshot holds it. A reading that lost its length keeps
/// the anchor held for the same track.
fn shown_session(state: &mut MediaLoop, reading: &SessionReading, now_ticks: i64, now: Instant) -> MediaSession {
    let playing = reading.state == PlaybackState::Playing;
    let held = state.anchors.iter().find(|kept| kept.token == reading.token);
    let same_track = held.filter(|kept| kept.title == reading.title && kept.artist == reading.artist);
    let same_reading = same_track.filter(|kept| kept.timeline == reading.timeline && kept.playback == reading.state);
    let timeline = match same_reading {
        Some(kept) => kept.anchor,
        None => {
            let fresh = anchor_of(&reading.timeline, playing, now_ticks, now);
            let before = same_track.and_then(|kept| kept.anchor);
            let anchor = hold_good(before, fresh);
            let anchor = match anchor {
                Some(held) if before == Some(held) => Some(follow_playback(held, playing, reading.timeline.rate, now)),
                other => other,
            };
            state.anchors.retain(|kept| kept.token != reading.token);
            state.anchors.push(Kept {
                token: reading.token,
                timeline: reading.timeline,
                playback: reading.state,
                title: reading.title.clone(),
                artist: reading.artist.clone(),
                anchor,
            });
            anchor
        }
    };
    MediaSession {
        token: reading.token,
        app_id: ShownText::clean(&reading.app_id),
        title: ShownText::clean(&reading.title),
        artist: ShownText::clean(&reading.artist),
        art: reading.art.as_ref().map(|art| Art {
            key: art.key,
            bytes: Arc::clone(&art.bytes),
        }),
        playback: match reading.state {
            PlaybackState::Playing => Playback::Playing,
            PlaybackState::Paused => Playback::Paused,
            PlaybackState::Other => Playback::Stopped,
        },
        transport: Transport {
            play: reading.controls.play,
            pause: reading.controls.pause,
            next: reading.controls.next,
            previous: reading.controls.previous,
            seek: reading.controls.seek,
        },
        timeline,
        start_ticks: reading.timeline.start,
    }
}

/// Windows' media sessions, opened on the worker.
struct WindowsMedia {
    sessions: Option<MediaSessions>,
    nudge: Nudge,
}

impl MediaSystem for WindowsMedia {
    fn open(&mut self) -> bool {
        if self.sessions.is_none() {
            self.sessions = MediaSessions::open(Arc::clone(&self.nudge));
        }
        self.sessions.is_some()
    }

    fn read(&mut self) -> Option<MediaReading> {
        let sessions = self.sessions.as_mut()?;
        sessions.refresh();
        Some(sessions.read())
    }

    fn command(&mut self, token: u64, action: MediaAction) -> bool {
        self.sessions.as_ref().is_some_and(|sessions| sessions.command(token, action))
    }
}

impl AppState {
    /// Start the media worker, unless it runs already.
    pub(in crate::app::state) fn ensure_media_worker(&mut self) -> Result<(), Error> {
        if self.workers.media.is_some() {
            return Ok(());
        }
        let slot = Arc::clone(&self.status.slot);
        let epoch = next_epoch(&slot, StatusSection::Media);
        let poster = self.host.handle().worker_poster();
        let worker = LoopWorker::spawn("media", move |receiver, callbacks| {
            let mut system = WindowsMedia {
                sessions: None,
                nudge: Arc::new(move || {
                    let _ = callbacks.send(LoopInput::Work(MediaInput::Changed));
                }),
            };
            let notify = move || {
                let _ = poster.post_signal(SystemEvent::StatusChanged);
            };
            run_loop(&receiver, &mut system, (&slot, epoch), &notify);
        })
        .map_err(crate::app::Error::from)?;
        self.workers.media = Some(worker);
        Ok(())
    }
}

/// The worker's loop, until it is stopped: the first pass opens the session
/// manager with nothing waiting.
fn run_loop(receiver: &Receiver<LoopInput<MediaInput>>, system: &mut dyn MediaSystem, (slot, epoch): (&StatusSlot, u64), notify: &dyn Fn()) {
    let mut state = MediaLoop::default();
    serve_batches(receiver, |batch| {
        let media = serve(system, &mut state, &batch.inputs, system_ticks(), Instant::now());
        if publish_media(slot, epoch, media) {
            notify();
        }
        state.wait()
    });
}
