//! The media worker's loop against a stand-in: an unchanged timeline keeps
//! its anchor, a silent session manager is tried again after 5 and 30
//! seconds, every command but superseded seeks is sent, the current session
//! is found by the app id Windows names it by (a playing one first), and new
//! art makes a new snapshot. Nothing here touches a real player.

// -- Std Imports --
use std::sync::Arc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::media_worker::{self, MediaInput, MediaLoop, MediaSystem};
use crate::app::status::{MediaCommand, MediaState};
use crate::platform::{ArtReading, MediaAction, MediaReading, PlaybackState, SessionReading, TimelineReading};
use crate::ui::TimelineAnchor;

/// A stand-in session manager.
#[derive(Default)]
struct FakeMedia {
    answers: bool,
    opens: usize,
    reading: MediaReading,
    sent: Vec<(u64, MediaAction)>,
}

impl MediaSystem for FakeMedia {
    fn open(&mut self) -> bool {
        self.opens += 1;
        self.answers
    }

    fn read(&mut self) -> Option<MediaReading> {
        Some(self.reading.clone())
    }

    fn command(&mut self, token: u64, action: MediaAction) -> bool {
        self.sent.push((token, action));
        true
    }
}

fn playing(token: u64, app_id: &str, position: i64, art: Option<ArtReading>) -> SessionReading {
    SessionReading {
        token,
        app_id: app_id.to_owned(),
        title: "Song\u{202E}".to_owned(),
        artist: String::new(),
        art,
        state: PlaybackState::Playing,
        controls: Default::default(),
        timeline: TimelineReading {
            start: 0,
            end: 1_800_000_000,
            position,
            updated: 100,
            rate: 1.0,
        },
    }
}

#[test]
fn the_media_loop_keeps_an_unchanged_anchor_and_retries_a_silent_manager() {
    let mut media = FakeMedia::default();
    let mut state = MediaLoop::default();
    let now = Instant::now();
    assert_eq!(media_worker::serve(&mut media, &mut state, &[], 200, now), MediaState::Unavailable);
    assert_eq!(state.wait(), Some(Duration::from_secs(5)));
    media_worker::serve(&mut media, &mut state, &[], 200, now);
    assert_eq!(state.wait(), Some(Duration::from_secs(30)));
    media_worker::serve(&mut media, &mut state, &[], 200, now);
    assert_eq!(state.wait(), None, "then it waits for a command");
    media.answers = true;
    let art: Arc<[u8]> = Arc::from(&b"picture"[..]);
    media.reading = MediaReading {
        current_app: Some("Player.exe".to_owned()),
        sessions: vec![playing(4, "Player.exe", 10_000_000, Some(ArtReading::of(Arc::clone(&art))))],
    };
    let commands = [
        MediaInput::Command(MediaCommand { token: 4, action: MediaAction::Seek(1) }),
        MediaInput::Command(MediaCommand { token: 4, action: MediaAction::Seek(2) }),
        MediaInput::Command(MediaCommand { token: 4, action: MediaAction::TogglePlayPause }),
    ];
    let first = media_worker::serve(&mut media, &mut state, &commands, 200, now);
    assert_eq!(media.sent, [(4, MediaAction::Seek(2)), (4, MediaAction::TogglePlayPause)]);
    let again = media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 300, now + Duration::from_secs(1));
    assert_eq!(first, again, "an unchanged report reads as unchanged");
    let MediaState::Sessions { sessions, .. } = &first else {
        panic!("sessions");
    };
    assert_eq!(sessions[0].title.as_str(), "Song", "text is cleaned before it leaves the worker");
    assert_eq!(sessions[0].art.as_ref().map(|held| held.key), Some(ArtReading::of(art).key));
    media.reading.sessions[0].timeline.position = 20_000_000;
    let moved = media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 300, now);
    assert_ne!(first, moved, "a new report anchors again");
}

fn anchor_of_first(media: &MediaState) -> Option<TimelineAnchor> {
    match media {
        MediaState::Sessions { sessions, .. } => sessions[0].timeline,
        _ => None,
    }
}

fn one_session(token: u64) -> MediaReading {
    MediaReading {
        current_app: Some("Player.exe".to_owned()),
        sessions: vec![playing(token, "Player.exe", 10_000_000, None)],
    }
}

#[test]
fn a_read_that_loses_the_length_keeps_the_anchor_but_a_new_track_does_not() {
    let mut media = FakeMedia {
        answers: true,
        reading: one_session(4),
        ..FakeMedia::default()
    };
    let mut state = MediaLoop::default();
    let now = Instant::now();
    let first = anchor_of_first(&media_worker::serve(&mut media, &mut state, &[], 200, now));
    assert!(first.is_some_and(|anchor| anchor.duration.is_some()));
    media.reading.sessions[0].timeline = TimelineReading::default();
    let blank = media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 300, now);
    assert_eq!(anchor_of_first(&blank), first, "an end of 0 and a position of 0 keep the anchor");
    media.reading.sessions[0].timeline.position = 5_000_000;
    let lost = media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 300, now);
    assert_eq!(anchor_of_first(&lost), first, "a position without an end keeps the anchor");
    media.reading.sessions[0].title = "Next".to_owned();
    media.reading.sessions[0].timeline = TimelineReading::default();
    let next = media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 300, now);
    assert_eq!(anchor_of_first(&next), None, "a new track drops the old length");
}

#[test]
fn a_held_anchor_stays_still_while_paused_with_a_blank_end_and_moves_on_resume() {
    let mut media = FakeMedia {
        answers: true,
        reading: one_session(4),
        ..FakeMedia::default()
    };
    let mut state = MediaLoop::default();
    let now = Instant::now();
    let at = |seconds: u64| now + Duration::from_secs(seconds);
    media_worker::serve(&mut media, &mut state, &[], 200, now);
    media.reading.sessions[0].state = PlaybackState::Paused;
    media.reading.sessions[0].timeline.end = 0;
    let first = anchor_of_first(&media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 200, at(10)));
    let first = first.expect("an anchor");
    assert_eq!((first.rate, first.duration.is_some()), (0.0, true));
    media.reading.sessions[0].timeline.position = 1;
    let second = anchor_of_first(&media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 200, at(20)));
    assert_eq!(second.map(|anchor| anchor.elapsed_at(at(30))), Some(first.elapsed_at(at(10))), "still across two reads");
    media.reading.sessions[0].state = PlaybackState::Playing;
    let resumed = anchor_of_first(&media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 200, at(40)));
    let resumed = resumed.expect("an anchor");
    assert_eq!(resumed.rate, 1.0);
    assert!(resumed.elapsed_at(at(45)) > resumed.elapsed_at(at(40)));
}

#[test]
fn a_session_that_never_had_a_length_stays_live() {
    let mut media = FakeMedia {
        answers: true,
        reading: one_session(4),
        ..FakeMedia::default()
    };
    media.reading.sessions[0].timeline.end = 0;
    let mut state = MediaLoop::default();
    let live = media_worker::serve(&mut media, &mut state, &[], 200, Instant::now());
    assert_eq!(anchor_of_first(&live).map(|anchor| anchor.duration), Some(None));
    media.reading.sessions[0].timeline.rate = 0.0;
    let still = media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 300, Instant::now());
    assert_eq!(anchor_of_first(&still).map(|anchor| anchor.rate), Some(0.0), "a live stream at rate 0 stays still");
}

#[test]
fn a_seek_moves_the_held_anchor_and_schedules_one_more_read() {
    let mut media = FakeMedia {
        answers: true,
        reading: one_session(4),
        ..FakeMedia::default()
    };
    let mut state = MediaLoop::default();
    let now = Instant::now();
    media_worker::serve(&mut media, &mut state, &[], 200, now);
    assert_eq!(state.wait(), None);
    let seek = [MediaInput::Command(MediaCommand { token: 4, action: MediaAction::Seek(600_000_000) })];
    let later = now + Duration::from_secs(1);
    let seeked = anchor_of_first(&media_worker::serve(&mut media, &mut state, &seek, 300, later)).expect("an anchor");
    assert_eq!(seeked.elapsed, Duration::from_secs(60));
    assert_eq!(seeked.at, later);
    assert_eq!(seeked.duration, Some(Duration::from_secs(180)));
    assert_eq!(state.wait(), Some(Duration::from_millis(400)));
    let nudged = later + Duration::from_millis(100);
    media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 300, nudged);
    assert_eq!(state.wait(), Some(Duration::from_millis(300)), "a nudge does not postpone it");
    let again = [MediaInput::Command(MediaCommand { token: 4, action: MediaAction::Seek(900_000_000) })];
    media_worker::serve(&mut media, &mut state, &again, 300, nudged);
    assert_eq!(state.wait(), Some(Duration::from_millis(400)), "a second seek resets it");
    media_worker::serve(&mut media, &mut state, &[], 300, nudged + Duration::from_millis(400));
    assert_eq!(state.wait(), None, "it is cleared once it fires");
}

#[test]
fn the_current_session_named_apart_from_the_list_is_found_by_its_app_id() {
    let mut media = FakeMedia {
        answers: true,
        ..FakeMedia::default()
    };
    let mut paused = playing(1, "chrome", 0, None);
    paused.state = PlaybackState::Paused;
    media.reading = MediaReading {
        current_app: Some("chrome".to_owned()),
        sessions: vec![playing(7, "Spotify.exe", 0, None), paused, playing(9, "chrome", 0, None)],
    };
    let mut state = MediaLoop::default();
    let now = Instant::now();
    let found = media_worker::serve(&mut media, &mut state, &[], 200, now);
    assert!(matches!(found, MediaState::Sessions { current: Some(9), .. }), "{found:?}");
    media.reading.current_app = Some("vlc".to_owned());
    let none = media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 200, now);
    assert!(matches!(none, MediaState::Sessions { current: None, .. }), "{none:?}");
}

#[test]
fn new_art_makes_a_new_key_and_a_new_snapshot() {
    let mut media = FakeMedia {
        answers: true,
        ..FakeMedia::default()
    };
    let art = |bytes: &[u8]| Some(ArtReading::of(Arc::from(bytes)));
    media.reading = MediaReading {
        current_app: Some("Player.exe".to_owned()),
        sessions: vec![playing(3, "Player.exe", 0, art(b"cover one"))],
    };
    let mut state = MediaLoop::default();
    let now = Instant::now();
    let key = |media: &MediaState| match media {
        MediaState::Sessions { sessions, .. } => sessions[0].art.as_ref().map(|held| held.key),
        _ => None,
    };
    let first = media_worker::serve(&mut media, &mut state, &[], 200, now);
    media.reading.sessions[0].art = art(b"cover two");
    let second = media_worker::serve(&mut media, &mut state, &[MediaInput::Changed], 200, now);
    assert_ne!(key(&first), key(&second));
    assert_ne!(first, second);
}
