//! What the status side shows, as the bar and the panels are fed it: the
//! volume's level and mute, or why there is none; the output device; a media
//! session's words, art, buttons and timeline; the per-app mixer's rows; and
//! for quick settings, the network, the radio tiles and the power.
//! Every value is whole: a feed replaces the last one, nothing accumulates.
//! Text another app gave is `ShownText`, drawn as written.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::connection_view::{NetworkShown, PowerShown, RadioShown, RadioStrip};
use crate::ui::copy::ShownText;
use crate::ui::start::IconOf;

/// What the volume shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum VolumeShown {
    /// Not read yet, or the audio service is not there.
    #[default]
    Unknown,
    NoOutput,
    /// The level from 0 to 100; a muted level is kept, dimmed.
    Level { level: u8, muted: bool },
}

impl VolumeShown {
    /// How many of the glyph's three waves are lit: none when muted or at
    /// zero, then one to a third, two to two thirds, three above.
    pub fn waves(self) -> u8 {
        match self {
            VolumeShown::Level { level, muted: false } => match level {
                0 => 0,
                1..=33 => 1,
                34..=66 => 2,
                _ => 3,
            },
            _ => 0,
        }
    }
}

/// What kind of output the default device is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OutputKind {
    #[default]
    Speakers,
    Headset,
}

/// What a session is doing, as its player reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Playback {
    Playing,
    Paused,
    #[default]
    Stopped,
}

/// Which buttons the player accepts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Transport {
    pub play: bool,
    pub pause: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
}

impl Transport {
    /// Whether the play and pause button does anything now: pause while
    /// playing, play otherwise.
    pub fn toggles(self, playback: Playback) -> bool {
        match playback {
            Playback::Playing => self.pause,
            Playback::Paused | Playback::Stopped => self.play,
        }
    }
}

/// A session's timeline, anchored at the moment it was last read: where it
/// stood then and how fast it moves, so any later moment's position is
/// worked out without asking the player again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimelineAnchor {
    pub at: Instant,
    pub elapsed: Duration,
    /// `None` for a live stream, which has no end.
    pub duration: Option<Duration>,
    /// How many seconds pass per second: 0 while paused.
    pub rate: f32,
}

impl TimelineAnchor {
    /// Where the timeline stands at `now`, never past its end.
    pub fn elapsed_at(&self, now: Instant) -> Duration {
        let since = now.saturating_duration_since(self.at);
        let seconds = since.as_secs_f64() * f64::from(self.rate.max(0.0));
        let moved = Duration::try_from_secs_f64(seconds).unwrap_or(Duration::MAX);
        let elapsed = self.elapsed.saturating_add(moved);
        match self.duration {
            Some(duration) => elapsed.min(duration),
            None => elapsed,
        }
    }

    /// How far along the timeline stands at `now`, from 0 to 1; `None` for
    /// a live stream or one with no length.
    pub fn fraction_at(&self, now: Instant) -> Option<f32> {
        let duration = self.duration.filter(|duration| !duration.is_zero())?;
        Some((self.elapsed_at(now).as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0))
    }
}

/// One media session, as shown.
#[derive(Clone, Debug, PartialEq)]
pub struct MediaShown {
    /// The session, for its commands.
    pub token: u64,
    pub title: ShownText,
    pub artist: ShownText,
    /// The player's name, for "Go to".
    pub app_name: ShownText,
    /// The player's own icon, shown when there is no art.
    pub icon: Option<IconOf>,
    /// The art's content key, when the player gave art.
    pub art: Option<u64>,
    pub playback: Playback,
    pub transport: Transport,
    /// `None` when the player reports no timeline.
    pub timeline: Option<TimelineAnchor>,
}

/// One app's row in the mixer.
#[derive(Clone, Debug, PartialEq)]
pub struct MixerLine {
    pub key: u64,
    pub name: ShownText,
    pub icon: Option<IconOf>,
    /// Windows' system sounds, listed last.
    pub system: bool,
    pub level: u8,
    pub muted: bool,
    /// Played in the last minute but not now: greyed.
    pub ended: bool,
    /// Windows refused a change: an app running as administrator.
    pub settable: bool,
}

/// The mixer as the panel shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum MixerFeed {
    /// Turned off in the settings: no chevron.
    #[default]
    Off,
    Closed,
    Open(Vec<MixerLine>),
}

/// What the quick settings panel shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct QuickSettingsFeed {
    pub volume: VolumeShown,
    /// The default output's name and kind.
    pub device: ShownText,
    pub kind: OutputKind,
    /// The output takes a new level: false for one with no volume control.
    pub settable: bool,
    /// Windows' current session, for the media row.
    pub media: Option<MediaShown>,
    pub mixer: MixerFeed,
    pub network: NetworkShown,
    /// Today's rates, received then sent, when telemetry took them.
    pub rates: Option<(u64, u64)>,
    /// The radio tiles, Wi-Fi then Bluetooth, each only when Windows lists it.
    pub radios: Vec<RadioShown>,
    pub strip: RadioStrip,
    pub power: PowerShown,
    /// Quiet mode's tile and Focus's, each with its own state alone.
    pub quiet: super::QuietShown,
    pub focus: super::QuietShown,
}

/// What the media panel shows: every session, Windows' current one first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaFeed {
    pub current: Option<u64>,
    pub sessions: Vec<MediaShown>,
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TimelineAnchor, VolumeShown};
    use std::time::{Duration, Instant};

    #[test]
    fn the_waves_step_at_a_third_and_two_thirds_and_go_out_when_muted() {
        let level = |level, muted| VolumeShown::Level { level, muted }.waves();
        assert_eq!([level(0, false), level(1, false), level(33, false)], [0, 1, 1]);
        assert_eq!([level(34, false), level(66, false), level(67, false), level(100, false)], [2, 2, 3, 3]);
        assert_eq!(level(80, true), 0);
        assert_eq!(VolumeShown::NoOutput.waves(), 0);
    }

    #[test]
    fn an_anchor_moves_at_its_rate_and_stops_at_its_end() {
        let at = Instant::now();
        let anchor = TimelineAnchor {
            at,
            elapsed: Duration::from_secs(10),
            duration: Some(Duration::from_secs(60)),
            rate: 1.0,
        };
        assert_eq!(anchor.elapsed_at(at + Duration::from_secs(5)), Duration::from_secs(15));
        assert_eq!(anchor.elapsed_at(at + Duration::from_secs(500)), Duration::from_secs(60));
        assert_eq!(anchor.fraction_at(at + Duration::from_secs(20)), Some(0.5));
        let paused = TimelineAnchor { rate: 0.0, ..anchor };
        assert_eq!(paused.elapsed_at(at + Duration::from_secs(5)), Duration::from_secs(10));
        let double = TimelineAnchor { rate: 2.0, ..anchor };
        assert_eq!(double.elapsed_at(at + Duration::from_secs(5)), Duration::from_secs(20));
        let live = TimelineAnchor { duration: None, ..anchor };
        assert_eq!(live.fraction_at(at), None);
        assert_eq!(live.elapsed_at(at + Duration::from_secs(1000)), Duration::from_secs(1010));
        let earlier = at.checked_sub(Duration::from_secs(1)).unwrap_or(at);
        assert_eq!(anchor.elapsed_at(earlier), Duration::from_secs(10), "never before its anchor");
    }
}
