//! Core Audio as the sound worker sees it: the default output, bound again
//! after a device change, and its mixer while the panel shows it. Every
//! handler only nudges the worker.

// -- Std Imports --
use std::sync::Arc;

// -- Crate Imports --
use super::sound_worker::SoundSystem;
use crate::platform::{
    AudioDevices, AudioMixer, AudioOutput, MixerReading, Nudge, OutputFault, OutputKind, OutputReading,
    process_facts,
};

/// Core Audio, bound on the worker. Field order is drop order: the mixer
/// and the output unregister before the enumerator does.
pub(super) struct CoreAudio {
    mixer: Option<AudioMixer>,
    output: Option<AudioOutput>,
    devices: Option<AudioDevices>,
    nudges: [Nudge; 3],
}

impl CoreAudio {
    /// Nothing bound yet; the nudges are for device, volume and mixer
    /// changes, in that order.
    pub(super) fn new(nudges: [Nudge; 3]) -> CoreAudio {
        CoreAudio {
            mixer: None,
            output: None,
            devices: None,
            nudges,
        }
    }
}

impl SoundSystem for CoreAudio {
    fn bind(&mut self) -> Result<(), OutputFault> {
        self.mixer = None;
        self.output = None;
        if self.devices.is_none() {
            self.devices = AudioDevices::open(Arc::clone(&self.nudges[0]));
        }
        let devices = self.devices.as_ref().ok_or(OutputFault::Unavailable)?;
        self.output = Some(devices.default_output(Arc::clone(&self.nudges[1]))?);
        Ok(())
    }

    fn read(&self) -> Option<OutputReading> {
        self.output.as_ref()?.read()
    }

    fn device(&self) -> (String, OutputKind) {
        self.output
            .as_ref()
            .map_or((String::new(), OutputKind::Speakers), |output| (output.name().to_owned(), output.kind()))
    }

    fn set_level(&mut self, level: f32) -> bool {
        self.output.as_ref().is_some_and(|output| output.set_level(level))
    }

    fn set_muted(&mut self, muted: bool) -> bool {
        self.output.as_ref().is_some_and(|output| output.set_muted(muted))
    }

    fn open_mixer(&mut self) -> bool {
        self.mixer = self.output.as_ref().and_then(|output| output.open_mixer(Arc::clone(&self.nudges[2])));
        self.mixer.is_some()
    }

    fn close_mixer(&mut self) {
        self.mixer = None;
    }

    fn read_mixer(&mut self) -> Option<Vec<MixerReading>> {
        let mixer = self.mixer.as_mut()?;
        mixer.refresh();
        Some(mixer.read())
    }

    fn set_session_level(&mut self, key: u64, level: f32) -> bool {
        self.mixer.as_ref().is_some_and(|mixer| mixer.set_level(key, level))
    }

    fn set_session_muted(&mut self, key: u64, muted: bool) -> bool {
        self.mixer.as_ref().is_some_and(|mixer| mixer.set_muted(key, muted))
    }

    fn program_of(&self, process_id: u32) -> String {
        process_facts(process_id).image_path
    }
}
