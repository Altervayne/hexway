//! One tick of a run: passed while paused, else the sample before it written
//! and the newest frame held with the click rings alive at its time, and the
//! write of a held sample.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::record_clicks::{ClickFeed, stop_undrawn};
use super::{RecordingEngine, Running};
use crate::platform::RecordingFailure;
use crate::screen_tools::{RecordTimeline, clock_units};

/// The tick at `now`, `new_frame` saying whether a frame came: passed while
/// paused, else the sample before it written and the newest held with the
/// rings alive at its time, from what `clicks` heard. Returns whether a frame
/// is held.
pub(super) fn advance<Engine: RecordingEngine>(
    running: &mut Running<Engine>,
    timeline: &mut RecordTimeline,
    (now, new_frame): (Duration, bool),
    paused: bool,
    clicks: &mut Option<Box<dyn ClickFeed>>,
) -> Result<bool, RecordingFailure> {
    if paused {
        timeline.pass(now);
        running.sound.iter_mut().for_each(|sound| sound.paused(timeline));
        running.clicks.iter_mut().for_each(|rings| rings.pause(clock_units(now), clicks));
        return Ok(false);
    }
    let Some(sample) = timeline.on_tick(now, new_frame) else {
        return Ok(false);
    };
    if let Some(length) = sample.previous_length {
        write_held(running, length)?;
    }
    let tick = timeline.origin().map(|origin| origin + sample.time);
    let marks = running.clicks.as_mut().zip(tick).map(|(rings, tick)| rings.marks_at(tick, clicks)).unwrap_or_default();
    running.engine.hold_frame(sample.time, &marks)?;
    stop_undrawn(running.engine.draws_rings(), &mut running.clicks, clicks);
    running.holding = true;
    if let Some(sound) = running.sound.as_mut() {
        sound.recorded(timeline);
        if let (true, Some(tick), Some(age)) = (new_frame, tick, running.engine.frame_age()) {
            sound.frame_shown(tick, now, age);
        }
    }
    Ok(true)
}

/// Write the held sample lasting `length`.
pub(in super::super) fn write_held<Engine: RecordingEngine>(running: &mut Running<Engine>, length: i64) -> Result<(), RecordingFailure> {
    running.holding = false;
    running.engine.write_held(length)?;
    running.written += 1;
    Ok(())
}
