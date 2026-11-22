//! A run's start: everything up to the first tick. The folder, the room left
//! and the area are checked, the encoders probed, the recorder opened on its
//! first free partial name, the sound captures started and the click rings
//! readied, giving the running recording and its Started outcome.

// -- Std Imports --
use std::path::PathBuf;

// -- Crate Imports --
use super::super::record_clicks::ClickRun;
use super::super::record_file::open_partial;
use super::super::record_sound::{SoundRun, device_of};
use super::super::{RecordingCause, RecordingOutcome, RecordingRequest};
use super::{RecordingEngine, RecordingHost, Running};
use crate::platform::{RecordingSetup, ScreenRectangle};
use crate::screen_tools::{
    FRAMES_PER_SECOND, HARDWARE_LIMIT, SOFTWARE_LIMIT, StartSpace, Track, Tracks, VirtualRect, encoded_size, recorded_area, start_space,
};

/// Everything up to the first tick: the running recording and its Started.
pub(super) fn start<Host: RecordingHost>(
    request: &RecordingRequest,
    host: &mut Host,
) -> Result<(Running<Host::Engine>, RecordingOutcome), RecordingCause> {
    let folder = host.folder(&request.save_to).filter(|folder| folder.is_dir()).ok_or(RecordingCause::NoFolder)?;
    if start_space(host.free_space(&folder)) == StartSpace::Refused {
        return Err(RecordingCause::NoSpace);
    }
    let screen = request.screen;
    let bounds = VirtualRect { left: screen.left, top: screen.top, right: screen.right, bottom: screen.bottom };
    let area = recorded_area(request.area, bounds, request.border).ok_or(RecordingCause::AreaTooSmall)?;
    let probe = host.probe().map_err(RecordingCause::Engine)?;
    if !probe.hardware && !probe.software {
        return Err(RecordingCause::NoEncoder);
    }
    let software = !probe.hardware;
    if software {
        host.lower_priority();
    }
    let limit = if software { SOFTWARE_LIMIT } else { HARDWARE_LIMIT };
    let (left, top) = (area.left as i32, area.top as i32);
    let mut setup = RecordingSetup {
        screen,
        area: ScreenRectangle { left, top, right: left + area.width as i32, bottom: top + area.height as i32 },
        encoded: encoded_size(area.width, area.height, limit),
        frame_rate: FRAMES_PER_SECOND,
        pointer: request.pointer,
        clicks: request.clicks.as_ref().map(|marks| marks.ink),
        hardware: !software,
        sound: request.tracks != Tracks::default(),
        partial: PathBuf::new(),
    };
    let engine = open_partial(host, &folder, &request.stem, &mut setup)?;
    let asked: Vec<Track> = [Track::SystemSound, Track::Microphone].into_iter().filter(|track| request.tracks.has(*track)).collect();
    // Before the first frame, so the sound is there when it lands.
    let sound = (!asked.is_empty() && engine.has_sound())
        .then(|| SoundRun::new(asked.iter().map(|track| (*track, host.start_sound(device_of(*track)))).collect()));
    let with_sound = sound.is_some();
    let sound_lost = if with_sound { Tracks::default() } else { request.tracks };
    let (partial, sound_threads) = (setup.partial, Vec::new());
    let (tracks, (left, top)) = (request.tracks, (screen.left + left, screen.top + top));
    let recorded = VirtualRect { left, top, right: left + area.width as i32, bottom: top + area.height as i32 };
    let clicks = request.clicks.as_ref().map(|marks| ClickRun::new(recorded, marks));
    let running = Running { engine, partial, folder, screen, written: 0, holding: false, sound, tracks, sound_lost, sound_threads, clicks };
    Ok((running, RecordingOutcome::Started { software, sound: with_sound }))
}
