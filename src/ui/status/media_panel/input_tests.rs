//! The media panel's input: Left and Right on the timeline seek 5 seconds
//! and never past the track's ends, a player that does not allow seeking is
//! never asked to, and many sessions on a short screen keep the panel inside
//! it with the large session's transport whole, the rest of the rows a
//! scroll away.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{LARGE, MediaPanel, Target};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::LogicalPoint;
use crate::ui::copy::ShownText;
use crate::ui::status::panel_input::{MediaPanelCommand, PanelAction, PanelKey, PanelPointer};
use crate::ui::status::status_view::{MediaFeed, MediaShown, Playback, TimelineAnchor, Transport};

fn session(token: u64, seek: bool, at: Instant, elapsed: u64) -> MediaShown {
    MediaShown {
        token,
        title: ShownText::clean("Song"),
        artist: ShownText::default(),
        app_name: ShownText::clean("Player"),
        icon: None,
        art: None,
        playback: Playback::Paused,
        transport: Transport {
            play: true,
            pause: true,
            next: true,
            previous: true,
            seek,
        },
        timeline: Some(TimelineAnchor {
            at,
            elapsed: Duration::from_secs(elapsed),
            duration: Some(Duration::from_secs(180)),
            rate: 0.0,
        }),
    }
}

fn panel(sessions: Vec<MediaShown>, now: Instant) -> MediaPanel {
    let current = sessions.first().map(|session| session.token);
    MediaPanel::new(MediaFeed { current, sessions }, Catalog::english(), BarStyle::Premium, now)
}

fn seek_of(panel: &mut MediaPanel, key: PanelKey) -> Option<u64> {
    match panel.on_key(key).action {
        Some(PanelAction::Media { command: MediaPanelCommand::Seek(position), .. }) => Some(position),
        _ => None,
    }
}

#[test]
fn left_and_right_seek_five_seconds_inside_the_track() {
    let now = Instant::now();
    let mut middle = panel(vec![session(1, true, now, 20)], now);
    middle.focus = Target::Timeline;
    assert_eq!(seek_of(&mut middle, PanelKey::Left), Some(15_000));
    assert_eq!(seek_of(&mut middle, PanelKey::Right), Some(25_000));
    let mut start = panel(vec![session(1, true, now, 2)], now);
    start.focus = Target::Timeline;
    assert_eq!(seek_of(&mut start, PanelKey::Left), Some(0));
    let mut end = panel(vec![session(1, true, now, 178)], now);
    end.focus = Target::Timeline;
    assert_eq!(seek_of(&mut end, PanelKey::Right), Some(180_000), "never past the end");
}

#[test]
fn a_player_that_does_not_allow_seeking_is_never_asked_to() {
    let now = Instant::now();
    let mut fixed = panel(vec![session(1, false, now, 20)], now);
    fixed.focus = Target::Timeline;
    assert_eq!(fixed.on_key(PanelKey::Right).action, None);
    assert!(!fixed.targets().contains(&Target::Timeline));
    let band = MediaPanel::timeline_band();
    let inside = fixed.frame.panel_rect(fixed.panel_size());
    let point = LogicalPoint {
        x: inside.left + (band.left + band.right) / 2.0,
        y: inside.top + (band.top + band.bottom) / 2.0,
    };
    fixed.on_pointer(PanelPointer::Pressed(point));
    assert_eq!(fixed.on_pointer(PanelPointer::Released(point)).action, None);
}

#[test]
fn many_sessions_keep_the_panel_on_a_short_screen() {
    let now = Instant::now();
    let sessions: Vec<MediaShown> = (1..=20).map(|token| session(token, true, now, 0)).collect();
    let mut many = panel(sessions, now);
    many.fit_height(600.0);
    let size = many.size();
    assert!(size.height <= 600.0, "{size:?}");
    let play = many.transport(Target::Play);
    assert!(play.bottom <= LARGE, "the large session's transport shows whole");
    let in_view = many.others_in_view().len();
    assert!((1..19).contains(&in_view), "{in_view} rows");
    for _ in 0..(in_view * 2 + 6) {
        many.on_key(PanelKey::Tab { back: false });
    }
    let (Target::Row(token) | Target::RowPlay(token)) = many.focus else {
        panic!("Tab reached a row: {:?}", many.focus);
    };
    assert!(many.others_in_view().iter().any(|(_, session)| session.token == token), "the focused row scrolled into view");
    let first = many.first_row;
    many.on_pointer(PanelPointer::Wheel { position: LogicalPoint { x: 0.0, y: 0.0 }, delta: 120 });
    assert_eq!(many.first_row, first.saturating_sub(1));
    many.fit_height(100.0);
    assert!(many.others_in_view().is_empty() && many.size().height >= LARGE, "a tiny screen keeps the large session");
}
