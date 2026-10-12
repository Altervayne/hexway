//! The default output's volume: read, written, and heard changing. A change
//! from anywhere (the keyboard's keys, Windows' own slider, Hexway) calls the
//! callback, which only nudges the worker; the worker reads the whole value
//! again. Writes are absolute levels, so a write that arrives twice changes
//! nothing more. Unregistered when it drops, on the worker that bound it.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Media::Audio::Endpoints::{
    IAudioEndpointVolume, IAudioEndpointVolumeCallback, IAudioEndpointVolumeCallback_Impl,
};
use windows::Win32::Media::Audio::{AUDIO_VOLUME_NOTIFICATION_DATA, IMMDevice};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::implement;

// -- Crate Imports --
use super::audio_devices::OutputFault;
use super::audio_mixer::AudioMixer;
use super::device_names::describe;
use super::{Nudge, OutputKind};

/// The output's level and mute as read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OutputReading {
    /// From 0 to 1.
    pub level: f32,
    pub muted: bool,
}

/// The default output, bound.
pub struct AudioOutput {
    device: IMMDevice,
    volume: IAudioEndpointVolume,
    callback: IAudioEndpointVolumeCallback,
    name: String,
    kind: OutputKind,
    _not_send: PhantomData<*const ()>,
}

impl AudioOutput {
    pub(super) fn bind(device: IMMDevice, nudge: Nudge) -> Result<AudioOutput, OutputFault> {
        let fault = |error: windows::core::Error| OutputFault::of(&error);
        // SAFETY: activates the device's volume in this thread's apartment and
        // registers a callback of ours, unregistered in `drop` on this thread.
        unsafe {
            let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None).map_err(fault)?;
            let callback: IAudioEndpointVolumeCallback = VolumeChanges { nudge }.into();
            volume.RegisterControlChangeNotify(&callback).map_err(fault)?;
            let (name, kind) = describe(&device);
            Ok(AudioOutput {
                device,
                volume,
                callback,
                name,
                kind,
                _not_send: PhantomData,
            })
        }
    }

    /// The level and mute now; `None` when the device stopped answering.
    pub fn read(&self) -> Option<OutputReading> {
        // SAFETY: reads this thread's endpoint volume.
        unsafe {
            Some(OutputReading {
                level: self.volume.GetMasterVolumeLevelScalar().ok()?,
                muted: self.volume.GetMute().ok()?.as_bool(),
            })
        }
    }

    /// Set the level, from 0 to 1. Returns whether the device took it.
    pub fn set_level(&self, level: f32) -> bool {
        // SAFETY: writes this thread's endpoint volume; no event context.
        unsafe { self.volume.SetMasterVolumeLevelScalar(level.clamp(0.0, 1.0), std::ptr::null()) }.is_ok()
    }

    /// Mute or unmute. Returns whether the device took it.
    pub fn set_muted(&self, muted: bool) -> bool {
        // SAFETY: as `set_level`.
        unsafe { self.volume.SetMute(muted, std::ptr::null()) }.is_ok()
    }

    /// The device's friendly name, empty when it has none.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn kind(&self) -> OutputKind {
        self.kind
    }

    /// Open the per-app sessions on this device, their changes calling
    /// `nudge`.
    pub fn open_mixer(&self, nudge: Nudge) -> Option<AudioMixer> {
        AudioMixer::open(&self.device, nudge)
    }
}

impl Drop for AudioOutput {
    fn drop(&mut self) {
        // SAFETY: unregisters the callback registered in `bind`, on this thread.
        unsafe {
            let _ = self.volume.UnregisterControlChangeNotify(&self.callback);
        }
    }
}

/// The volume callback: every change it hears is a nudge.
#[implement(IAudioEndpointVolumeCallback)]
struct VolumeChanges {
    nudge: Nudge,
}

impl IAudioEndpointVolumeCallback_Impl for VolumeChanges_Impl {
    fn OnNotify(&self, _notification: *mut AUDIO_VOLUME_NOTIFICATION_DATA) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }
}
