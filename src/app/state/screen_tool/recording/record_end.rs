//! How a recording's run ends, once its loop has: the sample still held is
//! written one tick long, the sound's captures are asked to stop and its
//! rest written up to the video's end, and the file is finished and renamed
//! to its first free real name. The captures' threads are let go only after,
//! so they never hold the file. After a fault nothing more is written, since a
//! write would meet the same fault, but the file is still finished. A run
//! that wrote no frame removes its empty partial; any other keeps its
//! partial when it cannot become a real file, and says where.

// -- Crate Imports --
use super::record_file::{remove_empty_partial, rename_finished};
use super::record_run::{Ending, RecordingEngine, Running, write_held};
use super::{RecordedFile, RecordingCause, RecordingOutcome, StopReason};
use crate::screen_tools::{MAXIMUM_SUFFIX, RecordTimeline, Tracks};

/// Write the sample still held, one tick long, unless a fault ended the
/// loop: a write after a fault would meet the same fault.
pub(super) fn write_last<Engine: RecordingEngine>(
    running: &mut Running<Engine>,
    ending: Ending,
    timeline: &RecordTimeline,
) -> Ending {
    let length = timeline.closing_length().filter(|_| running.holding);
    match (ending, length) {
        (Ending::Stopped(StopReason::Fault(failure)), _) => Ending::Stopped(StopReason::Fault(failure)),
        (ending, Some(length)) => match write_held(running, length) {
            Ok(()) => ending,
            Err(failure) => Ending::Stopped(StopReason::Fault(failure)),
        },
        (ending, None) => ending,
    }
}

/// Raise the sound's stops and write its rest, unless a fault ended the
/// loop; its threads are kept to be let go once the file is finished.
pub(super) fn close_sound<Engine: RecordingEngine>(running: &mut Running<Engine>, ending: Ending) -> Ending {
    let Some(sound) = running.sound.take() else {
        return ending;
    };
    let end = match ending {
        Ending::Stopped(StopReason::Fault(_)) => sound.abandon(),
        _ => sound.close(&mut running.engine),
    };
    running.sound_threads = end.threads;
    running.sound_lost = end.lost;
    match (ending, end.written) {
        (Ending::Stopped(StopReason::Fault(failure)), _) | (_, Err(failure)) => Ending::Stopped(StopReason::Fault(failure)),
        (ending, Ok(())) => ending,
    }
}

/// Finish the file and give it its real name, or say why it has none.
pub(super) fn finish<Engine: RecordingEngine>(
    running: Running<Engine>,
    ending: Ending,
    timeline: &RecordTimeline,
    stem: &str,
) -> RecordingOutcome {
    let Running { engine, partial, folder, written, tracks, sound_lost, .. } = running;
    let sound = Tracks {
        microphone: tracks.microphone && !sound_lost.microphone,
        system_sound: tracks.system_sound && !sound_lost.system_sound,
    };
    let fault = match &ending {
        Ending::Stopped(StopReason::Fault(failure)) => {
            eprintln!("hexway: the recording stopped: {failure}");
            Some(*failure)
        }
        _ => None,
    };
    if written == 0 {
        // The partial holds no frame: closed, then removed.
        drop(engine);
        remove_empty_partial(&partial);
        let cause = fault.map_or(RecordingCause::NoFrames, RecordingCause::Engine);
        eprintln!("hexway: the recording saved nothing: {cause}");
        return RecordingOutcome::Failed { cause, kept: None };
    }
    if let Err(failure) = engine.finish() {
        eprintln!("hexway: the recording's file was not finished: {failure}; its partial file is kept");
        let cause = RecordingCause::Engine(fault.unwrap_or(failure));
        return RecordingOutcome::Failed { cause, kept: Some(partial) };
    }
    match rename_finished(&partial, &folder, stem, MAXIMUM_SUFFIX) {
        Ok(path) => {
            let bytes = std::fs::metadata(&path).ok().map(|metadata| metadata.len());
            let file = RecordedFile { path, length: timeline.covered(), bytes, sound_lost, sound };
            match ending {
                Ending::Asked => RecordingOutcome::Finished(file),
                Ending::Stopped(reason) => RecordingOutcome::Stopped { reason, file },
            }
        }
        Err(cause) => {
            eprintln!("hexway: the recording was not saved: {cause}; its partial file is kept");
            RecordingOutcome::Failed { cause, kept: Some(partial) }
        }
    }
}
