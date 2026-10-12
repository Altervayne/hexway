//! One media session as the worker hears it: the object Windows handed for
//! it, its handlers, and its title, artist and art as last read. Its
//! properties are read again only after they changed, waited for with a
//! limit; its playback and timeline are read at every read.

// -- Std Imports --
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

// -- Windows Imports --
use windows::Media::Control::{
    GlobalSystemMediaTransportControlsSession as Session,
    GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
};
use windows::core::IUnknown;

// -- Crate Imports --
use super::super::bounded_wait::{CALL_LIMIT, finished_within};
use super::media_art::read_art;
use super::media_reading::{ArtReading, PlaybackState, SessionReading, TimelineReading, TransportControls};

/// A session as the worker hears it.
pub(super) struct Watched {
    pub(super) token: u64,
    pub(super) identity: IUnknown,
    pub(super) app_id: String,
    pub(super) session: Session,
    pub(super) handlers: [i64; 3],
    /// Set by the properties handler: the title, artist and art are read
    /// again at the next read.
    pub(super) stale: Arc<AtomicBool>,
    pub(super) title: String,
    pub(super) artist: String,
    pub(super) art: Option<ArtReading>,
}

pub(super) fn unwatch(watched: &Watched) {
    let [properties, playback, timeline] = watched.handlers;
    let _ = watched.session.RemoveMediaPropertiesChanged(properties);
    let _ = watched.session.RemovePlaybackInfoChanged(playback);
    let _ = watched.session.RemoveTimelinePropertiesChanged(timeline);
}

/// Read a session's title, artist and art again, keeping the last ones when
/// the player does not answer in time.
pub(super) fn read_properties(watched: &mut Watched) {
    let Ok(request) = watched.session.TryGetMediaPropertiesAsync() else {
        return;
    };
    let answered = finished_within(CALL_LIMIT, |done| {
        request.when(move |_| {
            let _ = done.send(());
        })
    });
    let Some(properties) = answered.then(|| request.GetResults().ok()).flatten() else {
        return;
    };
    watched.title = properties.Title().map(|text| text.to_string()).unwrap_or_default();
    watched.artist = properties.Artist().map(|text| text.to_string()).unwrap_or_default();
    watched.art = properties.Thumbnail().ok().and_then(|reference| read_art(&reference)).map(ArtReading::of);
}

pub(super) fn reading_of(watched: &Watched) -> SessionReading {
    let session = &watched.session;
    let info = session.GetPlaybackInfo().ok();
    let state = match info.as_ref().and_then(|info| info.PlaybackStatus().ok()) {
        Some(Status::Playing) => PlaybackState::Playing,
        Some(Status::Paused) => PlaybackState::Paused,
        _ => PlaybackState::Other,
    };
    let controls = info
        .as_ref()
        .and_then(|info| info.Controls().ok())
        .map(|controls| TransportControls {
            play: controls.IsPlayEnabled().unwrap_or(false),
            pause: controls.IsPauseEnabled().unwrap_or(false),
            next: controls.IsNextEnabled().unwrap_or(false),
            previous: controls.IsPreviousEnabled().unwrap_or(false),
            seek: controls.IsPlaybackPositionEnabled().unwrap_or(false),
        })
        .unwrap_or_default();
    let rate = info
        .as_ref()
        .and_then(|info| info.PlaybackRate().ok())
        .and_then(|rate| rate.Value().ok())
        .unwrap_or(1.0);
    let timeline = session
        .GetTimelineProperties()
        .ok()
        .map(|timeline| TimelineReading {
            start: timeline.StartTime().map_or(0, |time| time.Duration),
            end: timeline.EndTime().map_or(0, |time| time.Duration),
            position: timeline.Position().map_or(0, |time| time.Duration),
            updated: timeline.LastUpdatedTime().map_or(0, |time| time.UniversalTime),
            rate,
        })
        .unwrap_or_default();
    SessionReading {
        token: watched.token,
        app_id: watched.app_id.clone(),
        title: watched.title.clone(),
        artist: watched.artist.clone(),
        art: watched.art.clone(),
        state,
        controls,
        timeline,
    }
}
