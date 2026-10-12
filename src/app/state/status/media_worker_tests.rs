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
