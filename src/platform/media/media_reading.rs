//! What the media worker reads from the sessions and the commands it sends,
//! as plain values with no WinRT in them. Windows hands every session as a
//! new object at each ask, so a session read again is known by its player's
//! app id, never by the object's identity.

// -- Std Imports --
use std::sync::Arc;

/// What a session is doing, as its player reports it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaybackState {
    Playing,
    Paused,
    /// Stopped, closed, opening or changing tracks.
    #[default]
    Other,
}

/// Which transport buttons the player accepts.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TransportControls {
    pub play: bool,
    pub pause: bool,
    pub next: bool,
    pub previous: bool,
    pub seek: bool,
}

/// A session's timeline as last reported, in 100 ns ticks; `updated` is
/// when, in the ticks of `system_ticks`.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TimelineReading {
    pub start: i64,
    pub end: i64,
    pub position: i64,
    pub updated: i64,
    /// The playback rate, 1 when the player gives none.
    pub rate: f64,
}

/// A session's art as read: its bytes and their key, hashed once when the
/// bytes are read.
#[derive(Clone, Debug, PartialEq)]
pub struct ArtReading {
    pub key: u64,
    pub bytes: Arc<[u8]>,
}

impl ArtReading {
    pub fn of(bytes: Arc<[u8]>) -> ArtReading {
        ArtReading {
            key: content_key(&bytes),
            bytes,
        }
    }
}

/// Art's key: FNV-1a 64 over its bytes.
pub fn content_key(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// One session as read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SessionReading {
    /// Ours, stable while the session lives.
    pub token: u64,
    /// The player's AppUserModelID.
    pub app_id: String,
    pub title: String,
    pub artist: String,
    pub art: Option<ArtReading>,
    pub state: PlaybackState,
    pub controls: TransportControls,
    pub timeline: TimelineReading,
}

/// Every session, and the app id of the one Windows calls current.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MediaReading {
    pub current_app: Option<String>,
    pub sessions: Vec<SessionReading>,
}

/// A transport command.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaAction {
    TogglePlayPause,
    Next,
    Previous,
    /// Seek to a position, in 100 ns ticks.
    Seek(i64),
}

/// Which of the sessions `kept` from the last read each of `listed` is, by
/// app id: each listed one takes the first kept one with its app id that
/// no earlier listed one took, so two sessions of one player keep their
/// order. `None` is a session not seen before.
pub(super) fn pair_by_app_id(kept: &[&str], listed: &[&str]) -> Vec<Option<usize>> {
    let mut taken = vec![false; kept.len()];
    listed
        .iter()
        .map(|app_id| {
            let found = (0..kept.len()).find(|&index| !taken[index] && kept[index] == *app_id)?;
            taken[found] = true;
            Some(found)
        })
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ArtReading, content_key, pair_by_app_id};
    use std::sync::Arc;

    #[test]
    fn a_session_read_again_is_known_by_its_app_id_in_order() {
        let kept = ["Spotify.exe", "chrome", "chrome"];
        let listed = ["chrome", "Spotify.exe", "chrome", "chrome"];
        assert_eq!(pair_by_app_id(&kept, &listed), [Some(1), Some(0), Some(2), None]);
        assert_eq!(pair_by_app_id(&kept, &["vlc"]), [None]);
        assert_eq!(pair_by_app_id(&[], &["chrome"]), [None]);
    }

    #[test]
    fn art_is_keyed_once_by_its_content() {
        let first = ArtReading::of(Arc::from(&b"one"[..]));
        let second = ArtReading::of(Arc::from(&b"two"[..]));
        assert_eq!(first.key, content_key(b"one"));
        assert_ne!(first.key, second.key);
        assert_eq!(first, ArtReading::of(Arc::from(&b"one"[..])));
    }
}
