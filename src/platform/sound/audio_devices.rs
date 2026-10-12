//! Windows' audio device enumerator with a notification client of ours on
//! it: a new default output, a device plugged in or out, a device's state or
//! name changing, each nudges the sound worker. mmdevapi calls the client
//! under its own lock, where calling the enumerator back or unregistering
//! could deadlock, so the client only nudges and every rebind runs on the
//! worker. Unregistered when it drops, on the worker that opened it.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Foundation::PROPERTYKEY;
use windows::Win32::Media::Audio::{
    DEVICE_STATE, EDataFlow, ERole, IMMDeviceEnumerator, IMMNotificationClient,
    IMMNotificationClient_Impl, MMDeviceEnumerator, eConsole, eRender,
};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance};
use windows::core::{HRESULT, PCWSTR, implement};

// -- Crate Imports --
use super::Nudge;
use super::audio_output::AudioOutput;
use super::device_names::FRIENDLY_NAME;

/// `HRESULT_FROM_WIN32(ERROR_NOT_FOUND)`: there is no default output.
const NOT_FOUND: HRESULT = HRESULT(0x8007_0490_u32 as i32);

/// Why there is no output to read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutputFault {
    /// No output device is plugged in or enabled.
    NoDevice,
    /// The audio service did not answer: worth another try later.
    Unavailable,
}

impl OutputFault {
    pub(super) fn of(error: &windows::core::Error) -> OutputFault {
        if error.code() == NOT_FOUND {
            OutputFault::NoDevice
        } else {
            OutputFault::Unavailable
        }
    }
}

/// The enumerator and the notification client registered on it.
pub struct AudioDevices {
    enumerator: IMMDeviceEnumerator,
    client: IMMNotificationClient,
    _not_send: PhantomData<*const ()>,
}

impl AudioDevices {
    /// Open the enumerator and register for device changes, which call
    /// `nudge`. `None` when the audio service is not there.
    pub fn open(nudge: Nudge) -> Option<AudioDevices> {
        // SAFETY: creates the enumerator in this thread's apartment and
        // registers a client of ours, unregistered in `drop` on this thread.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let client: IMMNotificationClient = DeviceChanges { nudge }.into();
            enumerator.RegisterEndpointNotificationCallback(&client).ok()?;
            Some(AudioDevices {
                enumerator,
                client,
                _not_send: PhantomData,
            })
        }
    }

    /// The default output, bound with its volume changes calling `nudge`.
    pub fn default_output(&self, nudge: Nudge) -> Result<AudioOutput, OutputFault> {
        // SAFETY: asks this thread's enumerator for its default render device.
        let device = unsafe { self.enumerator.GetDefaultAudioEndpoint(eRender, eConsole) }
            .map_err(|error| OutputFault::of(&error))?;
        AudioOutput::bind(device, nudge)
    }
}

impl Drop for AudioDevices {
    fn drop(&mut self) {
        // SAFETY: unregisters the client registered in `open`, on this thread.
        unsafe {
            let _ = self.enumerator.UnregisterEndpointNotificationCallback(&self.client);
        }
    }
}

/// The notification client: every change it hears is a nudge.
#[implement(IMMNotificationClient)]
struct DeviceChanges {
    nudge: Nudge,
}

impl IMMNotificationClient_Impl for DeviceChanges_Impl {
    fn OnDeviceStateChanged(&self, _device: &PCWSTR, _state: DEVICE_STATE) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }

    fn OnDeviceAdded(&self, _device: &PCWSTR) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }

    fn OnDeviceRemoved(&self, _device: &PCWSTR) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }

    fn OnDefaultDeviceChanged(&self, flow: EDataFlow, role: ERole, _device: &PCWSTR) -> windows::core::Result<()> {
        if flow == eRender && role == eConsole {
            (self.nudge)();
        }
        Ok(())
    }

    fn OnPropertyValueChanged(&self, _device: &PCWSTR, key: &PROPERTYKEY) -> windows::core::Result<()> {
        if *key == FRIENDLY_NAME {
            (self.nudge)();
        }
        Ok(())
    }
}
