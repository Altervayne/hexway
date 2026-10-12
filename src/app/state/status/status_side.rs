//! What the UI thread keeps of the sound and the media: the slot the two
//! workers fill and the snapshot last taken from it, which session has
//! played and when it paused, the wheel's gesture, the mixer the panel wants
//! open, the pictures asked for, and the volume popup. The workers run only
//! while a bar shows the quick settings or the media controls, both of them
//! for either (the wheel over the media controls moves the volume, and quick
//! settings shows the current session). A worker no bar needs is let go
//! without waiting for it, its section reads as not read, and nothing it
//! still writes lands. Commands go to the workers as targets, never steps.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::media_worker::MediaInput;
use super::sound_worker::SoundInput;
use super::volume_chip::VolumeChip;
use crate::app::status::{
    Linger, MediaCommand, SoundCommand, StatusSection, StatusSlot, StatusSnapshot, WheelGesture, next_epoch, status_slot,
};
use crate::config::BarModule;
use crate::platform::MediaAction;

/// The sound and the media as the UI thread holds them.
pub(in crate::app::state) struct StatusSide {
    pub(in crate::app::state) slot: StatusSlot,
    /// The snapshot last taken.
    pub(super) shown: StatusSnapshot,
    pub(super) linger: Linger,
    /// Where the clock the linger and the wheel run on starts.
    started: Instant,
    pub(super) wheel: Option<WheelGesture>,
    /// The quick settings panel shows the mixer.
    pub(super) mixer_wanted: bool,
    /// Pictures asked of the imagery worker and not back yet, and the ones
    /// it could not make, by key.
    pub(super) asked: Vec<u64>,
    pub(super) refused: Vec<u64>,
    pub(super) chip: Option<VolumeChip>,
}

impl StatusSide {
    pub(in crate::app::state) fn new() -> StatusSide {
        StatusSide {
            slot: status_slot(),
            shown: StatusSnapshot::default(),
            linger: Linger::default(),
            started: Instant::now(),
            wheel: None,
            mixer_wanted: false,
            asked: Vec::new(),
            refused: Vec::new(),
            chip: None,
        }
    }

    /// The time on the linger's and the wheel's clock.
    pub(super) fn clock(&self) -> Duration {
        self.started.elapsed()
    }
}

impl AppState {
    /// Start the workers while a bar shows the quick settings or the media
    /// controls, and let them go when none does.
    pub(in crate::app::state) fn follow_status_modules(&mut self) {
        let shows = |module: BarModule| self.bars.iter().any(|bar| bar.spec.lineup.contains(module));
        if shows(BarModule::QuickSettings) || shows(BarModule::Media) {
            if let Err(error) = self.ensure_sound_worker() {
                eprintln!("hexway: the volume is unavailable: {error}");
            }
            if let Err(error) = self.ensure_media_worker() {
                eprintln!("hexway: the media controls are unavailable: {error}");
            }
            return;
        }
        let sound = self.workers.sound.take();
        let media = self.workers.media.take();
        if let Some(worker) = sound {
            worker.release();
            next_epoch(&self.status.slot, StatusSection::Sound);
            self.status.wheel = None;
        }
        if let Some(worker) = media {
            worker.release();
            next_epoch(&self.status.slot, StatusSection::Media);
            // A new worker numbers its sessions from the start again.
            self.status.linger = Linger::default();
        }
        self.on_status_changed();
    }

    /// Hand the sound worker a command.
    pub(super) fn send_sound(&self, command: SoundCommand) {
        if let Some(worker) = &self.workers.sound {
            worker.send(SoundInput::Command(command));
        }
    }

    /// Hand the media worker a command for the session `token`.
    pub(super) fn send_media(&self, token: u64, action: MediaAction) {
        if let Some(worker) = &self.workers.media {
            worker.send(MediaInput::Command(MediaCommand { token, action }));
        }
    }
}
