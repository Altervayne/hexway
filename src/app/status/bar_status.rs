//! What one bar's status elements show, worked out from the snapshot, so a
//! bar repaints only when what it draws changed. A bar draws the volume as a
//! glyph, so a level moving inside one of the glyph's steps changes nothing
//! there; a Wide bar also writes the device and the level, so it takes every
//! level. A bar with no quick settings takes no sound at all, and one with no
//! media controls no media.

// -- Crate Imports --
use super::snapshot::{MediaSession, StatusSnapshot};
use crate::ui::copy::ShownText;
use crate::ui::{IconOf, MediaShown, OutputKind, VolumeShown};

/// What a bar has room for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::app) struct BarShows {
    pub(in crate::app) quick_settings: bool,
    pub(in crate::app) media: bool,
    /// The bar writes words beside its glyphs: a Wide bar.
    pub(in crate::app) words: bool,
}

/// What a bar's status elements show.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct BarStatus {
    pub(in crate::app) volume: VolumeShown,
    /// The output's name and kind, on a bar that writes words.
    pub(in crate::app) device: Option<(ShownText, OutputKind)>,
    pub(in crate::app) media: Option<MediaShown>,
}

/// A player's name and icon, by its app id.
pub(in crate::app) type PlayerNaming<'a> = &'a dyn Fn(&str) -> (ShownText, Option<IconOf>);

/// What a bar that `shows` these draws, its media controls showing the
/// session `chip`.
pub(in crate::app) fn bar_status(
    snapshot: &StatusSnapshot,
    shows: BarShows,
    chip: Option<u64>,
    naming: PlayerNaming<'_>,
) -> BarStatus {
    let sound = &snapshot.sound;
    let volume = match (shows.quick_settings, shows.words) {
        (false, _) => VolumeShown::Unknown,
        (true, true) => sound.volume,
        (true, false) => glyph_of(sound.volume),
    };
    BarStatus {
        volume,
        device: (shows.quick_settings && shows.words).then(|| (sound.device.clone(), sound.kind)),
        media: chip
            .filter(|_| shows.media)
            .and_then(|token| snapshot.media.session(token))
            .map(|session| media_shown(session, naming)),
    }
}

/// A session as the bar and the panels show it.
pub(in crate::app) fn media_shown(session: &MediaSession, naming: PlayerNaming<'_>) -> MediaShown {
    let (app_name, icon) = naming(session.app_id.as_str());
    MediaShown {
        token: session.token,
        title: session.title.clone(),
        artist: session.artist.clone(),
        app_name,
        icon,
        art: session.art.as_ref().map(|art| art.key),
        playback: session.playback,
        transport: session.transport,
        timeline: session.timeline,
    }
}

/// The volume as its glyph draws it: one level per step of the glyph.
fn glyph_of(volume: VolumeShown) -> VolumeShown {
    match volume {
        VolumeShown::Level { muted: true, .. } => VolumeShown::Level { level: 0, muted: true },
        VolumeShown::Level { muted: false, .. } => VolumeShown::Level {
            level: [0, 1, 34, 67][usize::from(volume.waves())],
            muted: false,
        },
        other => other,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BarShows, bar_status};
    use crate::app::status::snapshot::{MediaSession, MediaState, SoundState, StatusSnapshot};
    use crate::ui::copy::ShownText;
    use crate::ui::{IconOf, OutputKind, Playback, Transport, VolumeShown};

    fn naming(app_id: &str) -> (ShownText, Option<IconOf>) {
        (ShownText::clean(app_id), None)
    }

    fn snapshot(level: u8, muted: bool, title: &str) -> StatusSnapshot {
        StatusSnapshot {
            generation: 1,
            sound: SoundState {
                volume: VolumeShown::Level { level, muted },
                device: ShownText::clean("Speakers"),
                kind: OutputKind::Speakers,
                settable: true,
                mixer: None,
            },
            media: MediaState::Sessions {
                current: Some(7),
                sessions: vec![MediaSession {
                    token: 7,
                    app_id: ShownText::clean("Player"),
                    title: ShownText::clean(title),
                    artist: ShownText::default(),
                    art: None,
                    playback: Playback::Playing,
                    transport: Transport::default(),
                    timeline: None,
                    start_ticks: 0,
                }],
            },
            ..StatusSnapshot::default()
        }
    }

    const GLYPH: BarShows = BarShows { quick_settings: true, media: true, words: false };
    const WIDE: BarShows = BarShows { quick_settings: true, media: true, words: true };
    const CLOCK_ONLY: BarShows = BarShows { quick_settings: false, media: false, words: false };

    #[test]
    fn a_level_inside_one_glyph_step_repaints_only_a_bar_that_writes_it() {
        let (before, after) = (snapshot(40, false, "Song"), snapshot(50, false, "Song"));
        let same = |shows| bar_status(&before, shows, Some(7), &naming) == bar_status(&after, shows, Some(7), &naming);
        assert!(same(GLYPH));
        assert!(!same(WIDE));
        assert!(same(CLOCK_ONLY));
        let next_step = snapshot(70, false, "Song");
        assert_ne!(bar_status(&before, GLYPH, Some(7), &naming), bar_status(&next_step, GLYPH, Some(7), &naming));
        let muted = snapshot(40, true, "Song");
        assert_ne!(bar_status(&before, GLYPH, Some(7), &naming), bar_status(&muted, GLYPH, Some(7), &naming));
        let silent = snapshot(0, false, "Song");
        let quiet = snapshot(1, false, "Song");
        assert_ne!(bar_status(&silent, GLYPH, Some(7), &naming), bar_status(&quiet, GLYPH, Some(7), &naming));
    }

    #[test]
    fn a_new_title_repaints_only_a_bar_with_media_and_only_its_chip_session() {
        let (before, after) = (snapshot(40, false, "One"), snapshot(40, false, "Two"));
        assert_ne!(bar_status(&before, GLYPH, Some(7), &naming), bar_status(&after, GLYPH, Some(7), &naming));
        let no_media = BarShows { media: false, ..GLYPH };
        assert_eq!(bar_status(&before, no_media, Some(7), &naming), bar_status(&after, no_media, Some(7), &naming));
        assert_eq!(bar_status(&before, GLYPH, None, &naming), bar_status(&after, GLYPH, None, &naming), "off the bar");
        assert_eq!(bar_status(&before, GLYPH, None, &naming).media, None);
    }

    #[test]
    fn the_device_shows_only_where_words_are_written() {
        assert!(bar_status(&snapshot(40, false, ""), GLYPH, None, &naming).device.is_none());
        let wide = bar_status(&snapshot(40, false, ""), WIDE, None, &naming);
        assert_eq!(wide.device.map(|(name, _)| name), Some(ShownText::clean("Speakers")));
    }
}
