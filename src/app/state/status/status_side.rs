//! What the UI thread keeps of the status side: the slot the workers fill and
//! the snapshot last taken from it, which session has played and when it
//! paused, the wheel's gesture, the mixer the panel wants open, the pictures
//! asked for, the volume popup, the radio tiles' waits and the Bluetooth
//! guard, and the power. The sound and media workers run only while a bar
//! shows the quick settings or the media controls, both of them for either
//! (the wheel over the media controls moves the volume, and quick settings
//! shows the current session); the network worker while a bar shows quick
//! settings, or a Start button's logo shows status, or the guard may still
//! have to turn Bluetooth back on. A worker no longer needed is let go without waiting for it, its
//! section reads as not read, and nothing it still writes lands. Commands go
//! to the workers as targets, never steps.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::super::AppState;
use super::media_worker::MediaInput;
use super::network_worker::{NetworkCommand, NetworkInput};
use super::power::PowerSide;
use super::radio_side::SessionRestore;
use super::sound_worker::SoundInput;
use super::volume_chip::VolumeChip;
use crate::app::status::{
    BluetoothGuard, LanguageLooks, Linger, MediaCommand, RadioToggles, SoundCommand, StatusSection, StatusSlot, StatusSnapshot,
    WheelGesture, network_worker_wanted, next_epoch, status_slot,
};
use super::hover_card::CardSide;
use super::quiet_side::QuietSide;
use crate::config::{BarModule, QuietRecord};
use crate::platform::{InputLanguage, MediaAction, PowerReading};

/// The status side as the UI thread holds it.
pub(in crate::app::state) struct StatusSide {
    pub(in crate::app::state) slot: StatusSlot,
    /// The snapshot last taken.
    pub(super) shown: StatusSnapshot,
    pub(super) linger: Linger,
    /// Where the clock the linger, the wheel, the radio tiles and the guard
    /// run on starts.
    started: Instant,
    pub(super) wheel: Option<WheelGesture>,
    /// The quick settings panel shows the mixer.
    pub(super) mixer_wanted: bool,
    /// Pictures asked of the imagery worker and not back yet, and the ones
    /// it could not make, by key.
    pub(super) asked: Vec<u64>,
    pub(super) refused: Vec<u64>,
    pub(super) chip: Option<VolumeChip>,
    /// The radio tiles' waits for Windows, and the guard on Bluetooth off.
    pub(super) toggles: RadioToggles,
    pub(super) guard: BluetoothGuard,
    /// The refusals counted so far, per radio, by the worker now running.
    pub(super) refusals_seen: [u32; 2],
    /// What the session's end reads to turn Bluetooth back on.
    pub(super) session_restore: SessionRestore,
    pub(in crate::app::state) power: PowerSide,
    /// The input language of the window in front, as last read.
    pub(super) language: Option<InputLanguage>,
    /// Its layout's handle, and the reads due after a switch.
    pub(super) layout: Option<usize>,
    pub(super) looks: LanguageLooks,
    pub(in crate::app::state) quiet: QuietSide,
    pub(in crate::app::state) card: CardSide,
}

impl StatusSide {
    /// Whether the Bluetooth guard holds: quitting turns Bluetooth back on.
    pub(in crate::app::state) fn guards_bluetooth(&self) -> bool {
        self.guard.holds()
    }

    /// Nothing read yet but the power, `power` as read at startup, and Quiet
    /// mode and Focus as `quiet` kept them.
    pub(in crate::app::state) fn new(power: PowerReading, quiet: &QuietRecord) -> StatusSide {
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
            toggles: RadioToggles::default(),
            guard: BluetoothGuard::default(),
            refusals_seen: [0; 2],
            session_restore: SessionRestore::default(),
            power: PowerSide::new(power),
            language: None,
            layout: None,
            looks: LanguageLooks::default(),
            quiet: QuietSide::new(quiet),
            card: CardSide::default(),
        }
    }

    /// The time on the status side's clock.
    pub(super) fn clock(&self) -> Duration {
        self.started.elapsed()
    }
}

impl AppState {
    /// Start the workers the bars need, and let go of the ones they do not.
    pub(in crate::app::state) fn follow_status_modules(&mut self) {
        let shows = |module: BarModule| self.bars.iter().any(|bar| bar.spec.lineup.contains(module));
        let logo = (shows(BarModule::StartButton), self.settings.effective.personality.living_mark);
        let network = network_worker_wanted(shows(BarModule::QuickSettings), logo, &self.status.guard);
        let sound_and_media = shows(BarModule::QuickSettings) || shows(BarModule::Media);
        let indicators = shows(BarModule::QuickSettings);
        self.follow_network_worker(network);
        self.follow_indicators_worker(indicators);
        if sound_and_media {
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

    /// Start the network worker when `wanted` and tell it whether to read
    /// the network's name, or let it go. A new worker counts its refusals
    /// from nothing.
    fn follow_network_worker(&mut self, wanted: bool) {
        let with_name = self.settings.effective.quick_settings.network_name;
        if !wanted {
            if let Some(worker) = self.workers.network.take() {
                worker.release();
                next_epoch(&self.status.slot, StatusSection::Network);
                self.status.refusals_seen = [0; 2];
                self.status.toggles = RadioToggles::default();
            }
            return;
        }
        if self.workers.network.is_none() {
            self.status.refusals_seen = [0; 2];
            if let Err(error) = self.ensure_network_worker(with_name) {
                eprintln!("hexway: the network and radios are unavailable: {error}");
            }
            return;
        }
        self.send_network(NetworkCommand::Name(with_name));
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

    /// Hand the network worker a command. Returns whether one runs to take it.
    pub(super) fn send_network(&self, command: NetworkCommand) -> bool {
        self.workers
            .network
            .as_ref()
            .is_some_and(|worker| worker.send(NetworkInput::Command(command)))
    }
}
