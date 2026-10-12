//! The mixer's rows: each session playing now, or that played in the last
//! minute while the mixer was read, and Windows' system sounds always. When
//! each session last played is kept across the mixer's opens, so a reopen
//! within the minute still lists it; a row that stopped leaves when its
//! minute is up, on the worker's own timer. Each session's program is read
//! once.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::app::status::MixerSession;
use crate::platform::MixerReading;

/// How long a session that stopped playing keeps its row.
pub(super) const RECENT: Duration = Duration::from_secs(60);

/// What the rows remember between reads.
#[derive(Default)]
pub(super) struct MixerRows {
    /// When each session last played.
    recent: Vec<(u64, Instant)>,
    /// Each listed session's program.
    programs: Vec<(u64, String)>,
}

impl MixerRows {
    /// The rows of `readings` at `now`; `unsettable` are the sessions that
    /// refused a change, and `program_of` reads a process's program.
    pub(super) fn shown(
        &mut self,
        readings: &[MixerReading],
        unsettable: &[u64],
        program_of: &dyn Fn(u32) -> String,
        now: Instant,
    ) -> Vec<MixerSession> {
        for reading in readings.iter().filter(|reading| reading.active) {
            self.recent.retain(|(key, _)| *key != reading.key);
            self.recent.push((reading.key, now));
        }
        self.recent.retain(|(_, at)| now.saturating_duration_since(*at) < RECENT);
        self.programs.retain(|(key, _)| readings.iter().any(|reading| reading.key == *key));
        for reading in readings.iter().filter(|reading| !reading.system) {
            if !self.programs.iter().any(|(key, _)| *key == reading.key) {
                self.programs.push((reading.key, program_of(reading.process_id)));
            }
        }
        let recent = |key: u64| self.recent.iter().any(|(listed, _)| *listed == key);
        readings
            .iter()
            .filter(|reading| reading.system || reading.active || recent(reading.key))
            .map(|reading| MixerSession {
                key: reading.key,
                process_id: reading.process_id,
                program: self.programs.iter().find(|(key, _)| *key == reading.key).map(|(_, program)| program.clone()).unwrap_or_default(),
                system: reading.system,
                level: (reading.level.clamp(0.0, 1.0) * 100.0).round() as u8,
                muted: reading.muted,
                active: reading.active,
                settable: !unsettable.contains(&reading.key),
            })
            .collect()
    }

    /// How long until the next stopped row's minute is up, after `now`.
    pub(super) fn next_leave(&self, now: Instant) -> Option<Duration> {
        self.recent
            .iter()
            .map(|(_, at)| (*at + RECENT).saturating_duration_since(now))
            .filter(|left| !left.is_zero())
            .min()
    }
}
