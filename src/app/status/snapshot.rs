//! The status snapshot: the newest state of the sound, the media, the network
//! and the radios, and the devices in use, kept in one slot the workers write
//! and the UI thread reads.
//! Each value is whole, never a change, and "not read yet" is a value of its
//! own, so a merged or late wakeup costs nothing: the next read finds the
//! newest state.
//! A section is replaced only when it differs, and every replacement moves
//! the generation on, so the UI takes a snapshot only when something is new.
//! Each section is written only by the worker of its current epoch: a worker
//! let go keeps no say, however late it writes, and its section reads as
//! not read until the next worker does.
//! Nothing here is ever written anywhere; its text is `ShownText`, whose
//! `Debug` prints lengths.

// -- Std Imports --
use std::sync::{Arc, Mutex, PoisonError};

// -- Crate Imports --
use super::indicators::IndicatorsState;
use crate::ui::copy::ShownText;
use crate::ui::{NetworkShown, OutputKind, Playback, RadioName, RadioStateShown, TimelineAnchor, Transport, VolumeShown};

/// The sound as last read.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct SoundState {
    pub(in crate::app) volume: VolumeShown,
    pub(in crate::app) device: ShownText,
    pub(in crate::app) kind: OutputKind,
    /// The output took the last level it was given.
    pub(in crate::app) settable: bool,
    /// The per-app sessions, while the mixer is open.
    pub(in crate::app) mixer: Option<Vec<MixerSession>>,
}

/// One per-app session, as read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::app) struct MixerSession {
    pub(in crate::app) key: u64,
    pub(in crate::app) process_id: u32,
    /// The program the session's process runs, for its name and icon.
    pub(in crate::app) program: String,
    pub(in crate::app) system: bool,
    pub(in crate::app) level: u8,
    pub(in crate::app) muted: bool,
    /// Playing now; one that is not was playing in the last minute.
    pub(in crate::app) active: bool,
    /// Windows took the last change asked of it.
    pub(in crate::app) settable: bool,
}

/// A session's art: its bytes, under the key of their content.
#[derive(Clone, Debug)]
pub(in crate::app) struct Art {
    pub(in crate::app) key: u64,
    pub(in crate::app) bytes: Arc<[u8]>,
}

impl PartialEq for Art {
    fn eq(&self, other: &Art) -> bool {
        self.key == other.key
    }
}

/// One media session, as read.
#[derive(Clone, Debug, PartialEq)]
pub(in crate::app) struct MediaSession {
    pub(in crate::app) token: u64,
    /// The player's AppUserModelID.
    pub(in crate::app) app_id: ShownText,
    pub(in crate::app) title: ShownText,
    pub(in crate::app) artist: ShownText,
    pub(in crate::app) art: Option<Art>,
    pub(in crate::app) playback: Playback,
    pub(in crate::app) transport: Transport,
    pub(in crate::app) timeline: Option<TimelineAnchor>,
    /// Where the timeline starts, in 100 ns ticks: a seek is sent from it.
    pub(in crate::app) start_ticks: i64,
}

/// The media as last read.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) enum MediaState {
    /// Not read yet.
    #[default]
    Unknown,
    /// Windows' session manager did not answer.
    Unavailable,
    Sessions {
        current: Option<u64>,
        sessions: Vec<MediaSession>,
    },
}

impl MediaState {
    /// Every session, none while unread or unavailable.
    pub(in crate::app) fn sessions(&self) -> &[MediaSession] {
        match self {
            MediaState::Sessions { sessions, .. } => sessions,
            MediaState::Unknown | MediaState::Unavailable => &[],
        }
    }

    /// Windows' current session's token.
    pub(in crate::app) fn current(&self) -> Option<u64> {
        match self {
            MediaState::Sessions { current, .. } => *current,
            MediaState::Unknown | MediaState::Unavailable => None,
        }
    }

    pub(in crate::app) fn session(&self, token: u64) -> Option<&MediaSession> {
        self.sessions().iter().find(|session| session.token == token)
    }
}

/// The status as last read, and how many times it changed.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct StatusSnapshot {
    pub(in crate::app) generation: u64,
    pub(in crate::app) sound: SoundState,
    pub(in crate::app) media: MediaState,
    pub(in crate::app) network: NetworkState,
    pub(in crate::app) indicators: IndicatorsState,
    /// The epoch of the worker that may write each section.
    pub(super) sound_epoch: u64,
    pub(super) media_epoch: u64,
    pub(super) network_epoch: u64,
    pub(super) indicators_epoch: u64,
}

/// The network and the radios as last read.
#[derive(Clone, Debug, Default, PartialEq)]
pub(in crate::app) struct NetworkState {
    pub(in crate::app) network: NetworkShown,
    /// The radios Windows lists; `None` before they were read.
    pub(in crate::app) radios: Option<Vec<(RadioName, RadioStateShown)>>,
    /// Windows lets Hexway turn them on and off.
    pub(in crate::app) radios_settable: bool,
    /// How many changes Windows refused, per radio, since the worker began:
    /// a count, so a refusal is a whole value a merged wakeup cannot lose.
    pub(in crate::app) refusals: [u32; 2],
}

impl NetworkState {
    /// The state of the radio `name`, when Windows lists one.
    pub(in crate::app) fn radio(&self, name: RadioName) -> Option<RadioStateShown> {
        self.radios.iter().flatten().find(|(listed, _)| *listed == name).map(|(_, state)| *state)
    }
}

/// One section of the snapshot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum StatusSection {
    Sound,
    Media,
    Network,
    Indicators,
}

/// The slot the workers write and the UI thread reads.
pub(in crate::app) type StatusSlot = Arc<Mutex<StatusSnapshot>>;

/// A new slot, nothing read yet.
pub(in crate::app) fn status_slot() -> StatusSlot {
    Arc::new(Mutex::new(StatusSnapshot::default()))
}

/// Start a new epoch for `section`, for a worker about to run or after one
/// was let go: the section reads as not read, and only a worker of the epoch
/// returned writes it from now on.
pub(in crate::app) fn next_epoch(slot: &StatusSlot, section: StatusSection) -> u64 {
    let mut snapshot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    let changed = match section {
        StatusSection::Sound => {
            snapshot.sound_epoch += 1;
            std::mem::take(&mut snapshot.sound) != SoundState::default()
        }
        StatusSection::Media => {
            snapshot.media_epoch += 1;
            std::mem::take(&mut snapshot.media) != MediaState::Unknown
        }
        StatusSection::Network => {
            snapshot.network_epoch += 1;
            std::mem::take(&mut snapshot.network) != NetworkState::default()
        }
        StatusSection::Indicators => {
            snapshot.indicators_epoch += 1;
            std::mem::take(&mut snapshot.indicators) != IndicatorsState::default()
        }
    };
    if changed {
        snapshot.generation += 1;
    }
    match section {
        StatusSection::Sound => snapshot.sound_epoch,
        StatusSection::Media => snapshot.media_epoch,
        StatusSection::Network => snapshot.network_epoch,
        StatusSection::Indicators => snapshot.indicators_epoch,
    }
}

/// Put `indicators` in the slot, from the worker of `epoch`. Returns whether
/// it changed anything.
pub(in crate::app) fn publish_indicators(slot: &StatusSlot, epoch: u64, indicators: IndicatorsState) -> bool {
    let mut snapshot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if snapshot.indicators_epoch != epoch || snapshot.indicators == indicators {
        return false;
    }
    snapshot.indicators = indicators;
    snapshot.generation += 1;
    true
}

/// Put `network` in the slot, from the worker of `epoch`. Returns whether it
/// changed anything.
pub(in crate::app) fn publish_network(slot: &StatusSlot, epoch: u64, network: NetworkState) -> bool {
    let mut snapshot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if snapshot.network_epoch != epoch || snapshot.network == network {
        return false;
    }
    snapshot.network = network;
    snapshot.generation += 1;
    true
}

/// Put `sound` in the slot, from the worker of `epoch`. Returns whether it
/// changed anything.
pub(in crate::app) fn publish_sound(slot: &StatusSlot, epoch: u64, sound: SoundState) -> bool {
    let mut snapshot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if snapshot.sound_epoch != epoch || snapshot.sound == sound {
        return false;
    }
    snapshot.sound = sound;
    snapshot.generation += 1;
    true
}

/// Put `media` in the slot, from the worker of `epoch`. Returns whether it
/// changed anything.
pub(in crate::app) fn publish_media(slot: &StatusSlot, epoch: u64, media: MediaState) -> bool {
    let mut snapshot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    if snapshot.media_epoch != epoch || snapshot.media == media {
        return false;
    }
    snapshot.media = media;
    snapshot.generation += 1;
    true
}

/// A copy of the slot when its generation moved past `seen`.
pub(in crate::app) fn newer_than(slot: &StatusSlot, seen: u64) -> Option<StatusSnapshot> {
    let snapshot = slot.lock().unwrap_or_else(PoisonError::into_inner);
    (snapshot.generation > seen).then(|| snapshot.clone())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        MediaState, NetworkState, SoundState, StatusSection, newer_than, next_epoch, publish_media, publish_network,
        publish_sound, status_slot,
    };
    use crate::ui::{NetworkShown, RadioName, RadioStateShown};
    use crate::ui::VolumeShown;

    #[test]
    fn a_section_that_did_not_change_moves_no_generation() {
        let slot = status_slot();
        assert!(newer_than(&slot, 0).is_none(), "nothing read yet is nothing new");
        let sound = SoundState {
            volume: VolumeShown::Level { level: 40, muted: false },
            ..SoundState::default()
        };
        assert!(publish_sound(&slot, 0, sound.clone()));
        assert!(!publish_sound(&slot, 0, sound.clone()));
        let seen = newer_than(&slot, 0).expect("one change");
        assert_eq!(seen.generation, 1);
        assert!(newer_than(&slot, seen.generation).is_none());
        assert!(publish_media(&slot, 0, MediaState::Unavailable));
        assert!(!publish_media(&slot, 0, MediaState::Unavailable));
        let both = newer_than(&slot, seen.generation).expect("the media changed");
        assert_eq!((both.generation, both.sound), (2, sound));
    }

    #[test]
    fn a_worker_let_go_keeps_no_say_and_its_section_reads_as_not_read() {
        let slot = status_slot();
        let first = next_epoch(&slot, StatusSection::Media);
        assert!(publish_media(&slot, first, MediaState::Unavailable));
        let after = next_epoch(&slot, StatusSection::Media);
        let seen = newer_than(&slot, 1).expect("letting a worker go is a change");
        assert_eq!(seen.media, MediaState::Unknown);
        assert!(!publish_media(&slot, first, MediaState::Unavailable), "a late write of the old worker");
        assert_eq!(newer_than(&slot, 0).map(|snapshot| snapshot.media), Some(MediaState::Unknown));
        assert!(publish_media(&slot, after, MediaState::Unavailable));
        let old_sound = next_epoch(&slot, StatusSection::Sound);
        let level = SoundState {
            volume: VolumeShown::Level { level: 40, muted: false },
            ..SoundState::default()
        };
        assert!(publish_sound(&slot, old_sound, level.clone()));
        assert_eq!(next_epoch(&slot, StatusSection::Sound), old_sound + 1);
        assert!(!publish_sound(&slot, old_sound, level), "a late write of the old sound worker");
    }

    #[test]
    fn a_network_worker_let_go_keeps_no_say_and_its_radios_read_as_not_read() {
        let slot = status_slot();
        let first = next_epoch(&slot, StatusSection::Network);
        let read = NetworkState {
            network: NetworkShown::NotConnected,
            radios: Some(vec![(RadioName::Bluetooth, RadioStateShown::Off)]),
            radios_settable: true,
            refusals: [0, 1],
        };
        assert!(publish_network(&slot, first, read.clone()));
        assert!(!publish_network(&slot, first, read.clone()), "the same state moves nothing");
        let seen = newer_than(&slot, 0).expect("a change");
        assert_eq!(seen.network.radio(RadioName::Bluetooth), Some(RadioStateShown::Off));
        assert_eq!(seen.network.radio(RadioName::WiFi), None);
        let after = next_epoch(&slot, StatusSection::Network);
        let cleared = newer_than(&slot, seen.generation).expect("letting the worker go is a change");
        assert_eq!(cleared.network, NetworkState::default());
        assert!(!publish_network(&slot, first, read.clone()), "a late write of the old worker");
        assert!(publish_network(&slot, after, read));
        assert_eq!(next_epoch(&slot, StatusSection::Sound), 1, "each section counts its own epochs");
    }

    #[test]
    fn an_indicators_worker_let_go_keeps_no_say_and_unknown_comes_back() {
        use super::{IndicatorsState, publish_indicators};
        use crate::app::status::indicators::DeviceUse;
        let slot = status_slot();
        let first = next_epoch(&slot, StatusSection::Indicators);
        let mut read = IndicatorsState::default();
        read.devices[0] = DeviceUse::InUse { apps: 1, names: Vec::new() };
        assert!(publish_indicators(&slot, first, read.clone()));
        assert!(!publish_indicators(&slot, first, read.clone()), "the same state moves nothing");
        let seen = newer_than(&slot, 0).expect("a change");
        assert_eq!(seen.indicators, read);
        let after = next_epoch(&slot, StatusSection::Indicators);
        let cleared = newer_than(&slot, seen.generation).expect("letting the worker go is a change");
        assert_eq!(cleared.indicators.devices[0], DeviceUse::Unknown);
        assert!(!publish_indicators(&slot, first, read.clone()), "a late write of the old worker");
        assert!(publish_indicators(&slot, after, read));
        assert_eq!(next_epoch(&slot, StatusSection::Network), 1, "each section counts its own epochs");
    }
}
