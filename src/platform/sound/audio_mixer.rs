//! The per-app sessions on the default output, while the mixer is open: each
//! session's level and mute, read, written and heard changing, and new
//! sessions heard arriving. Windows starts session notifications only once
//! the session list has been read, so opening reads it first. Expired
//! sessions are left out. Each session is known by its instance identifier
//! across reads and handed up under a number of ours; no COM object leaves
//! the worker. Everything is unregistered when it drops.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Win32::Media::Audio::{
    AudioSessionDisconnectReason, AudioSessionState, AudioSessionStateActive,
    AudioSessionStateExpired, IAudioSessionControl, IAudioSessionControl2, IAudioSessionEvents,
    IAudioSessionEvents_Impl, IAudioSessionManager2, IAudioSessionNotification,
    IAudioSessionNotification_Impl, IMMDevice, ISimpleAudioVolume,
};
use windows::Win32::System::Com::CLSCTX_ALL;
use windows::core::{BOOL, GUID, Interface, PCWSTR, Ref, implement};

// -- Crate Imports --
use super::{Nudge, take_text};

/// One session as read.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MixerReading {
    /// Ours, a hash of Windows' instance id: the same for one session
    /// across the mixer's opens and the output's binds.
    pub key: u64,
    pub process_id: u32,
    /// Windows' own system sounds.
    pub system: bool,
    /// From 0 to 1.
    pub level: f32,
    pub muted: bool,
    /// Playing now.
    pub active: bool,
}

struct Session {
    key: u64,
    instance: String,
    control: IAudioSessionControl2,
    volume: ISimpleAudioVolume,
    events: IAudioSessionEvents,
}

/// The sessions of one device, while the mixer is open.
pub struct AudioMixer {
    manager: IAudioSessionManager2,
    arrivals: IAudioSessionNotification,
    sessions: Vec<Session>,
    nudge: Nudge,
    _not_send: PhantomData<*const ()>,
}

impl AudioMixer {
    pub(super) fn open(device: &IMMDevice, nudge: Nudge) -> Option<AudioMixer> {
        // SAFETY: activates the device's session manager in this thread's
        // apartment and registers a client of ours, unregistered in `drop`.
        let mut mixer = unsafe {
            let manager: IAudioSessionManager2 = device.Activate(CLSCTX_ALL, None).ok()?;
            let _ = manager.GetSessionEnumerator();
            let arrivals: IAudioSessionNotification = SessionArrivals { nudge: nudge.clone() }.into();
            manager.RegisterSessionNotification(&arrivals).ok()?;
            AudioMixer {
                manager,
                arrivals,
                sessions: Vec::new(),
                nudge,
                _not_send: PhantomData,
            }
        };
        mixer.refresh();
        Some(mixer)
    }

    /// Read the session list again: new sessions are heard from now on,
    /// expired and vanished ones forgotten.
    pub fn refresh(&mut self) {
        let mut seen: Vec<Session> = Vec::new();
        // SAFETY: reads this thread's session manager and its sessions;
        // events are registered on new sessions and unregistered on the ones
        // left behind, all on this thread.
        unsafe {
            let Ok(list) = self.manager.GetSessionEnumerator() else {
                return;
            };
            let count = list.GetCount().unwrap_or(0);
            for index in 0..count {
                let Ok(control) = list.GetSession(index) else {
                    continue;
                };
                let Ok(control) = control.cast::<IAudioSessionControl2>() else {
                    continue;
                };
                if control.GetState().is_ok_and(|state| state == AudioSessionStateExpired) {
                    continue;
                }
                let Some(instance) = control.GetSessionInstanceIdentifier().ok().and_then(|text| take_text(text)) else {
                    continue;
                };
                if let Some(at) = self.sessions.iter().position(|session| session.instance == instance) {
                    seen.push(self.sessions.swap_remove(at));
                    continue;
                }
                let Ok(volume) = control.cast::<ISimpleAudioVolume>() else {
                    continue;
                };
                let events: IAudioSessionEvents = SessionChanges { nudge: self.nudge.clone() }.into();
                if control.RegisterAudioSessionNotification(&events).is_err() {
                    continue;
                }
                seen.push(Session {
                    key: instance_key(&instance),
                    instance,
                    control,
                    volume,
                    events,
                });
            }
        }
        for gone in std::mem::replace(&mut self.sessions, seen) {
            unregister(&gone);
        }
    }

    /// Every session's level and mute now.
    pub fn read(&self) -> Vec<MixerReading> {
        self.sessions
            .iter()
            .filter_map(|session| {
                // SAFETY: reads this thread's session.
                unsafe {
                    Some(MixerReading {
                        key: session.key,
                        process_id: session.control.GetProcessId().unwrap_or(0),
                        system: session.control.IsSystemSoundsSession().0 == 0,
                        level: session.volume.GetMasterVolume().ok()?,
                        muted: session.volume.GetMute().ok()?.as_bool(),
                        active: session
                            .control
                            .GetState()
                            .is_ok_and(|state| state == AudioSessionStateActive),
                    })
                }
            })
            .collect()
    }

    /// Set a session's level, from 0 to 1. Returns whether it took it.
    pub fn set_level(&self, key: u64, level: f32) -> bool {
        self.session(key).is_some_and(|session| {
            // SAFETY: writes this thread's session; no event context.
            unsafe { session.volume.SetMasterVolume(level.clamp(0.0, 1.0), std::ptr::null()) }.is_ok()
        })
    }

    /// Mute or unmute a session. Returns whether it took it.
    pub fn set_muted(&self, key: u64, muted: bool) -> bool {
        self.session(key).is_some_and(|session| {
            // SAFETY: as `set_level`.
            unsafe { session.volume.SetMute(muted, std::ptr::null()) }.is_ok()
        })
    }

    fn session(&self, key: u64) -> Option<&Session> {
        self.sessions.iter().find(|session| session.key == key)
    }
}

impl Drop for AudioMixer {
    fn drop(&mut self) {
        for session in &self.sessions {
            unregister(session);
        }
        // SAFETY: unregisters the client registered in `open`, on this thread.
        unsafe {
            let _ = self.manager.UnregisterSessionNotification(&self.arrivals);
        }
    }
}

/// A session's key: FNV-1a 64 over its instance id.
fn instance_key(instance: &str) -> u64 {
    instance.bytes().fold(0xcbf2_9ce4_8422_2325, |hash: u64, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

fn unregister(session: &Session) {
    // SAFETY: unregisters the events registered in `refresh`, on this thread.
    unsafe {
        let _ = session.control.UnregisterAudioSessionNotification(&session.events);
    }
}

/// A new session arrived: a nudge.
#[implement(IAudioSessionNotification)]
struct SessionArrivals {
    nudge: Nudge,
}

impl IAudioSessionNotification_Impl for SessionArrivals_Impl {
    fn OnSessionCreated(&self, _session: Ref<IAudioSessionControl>) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }
}

/// A session's level, mute or state changed: a nudge. Names and icons are
/// not shown from here, so their changes are not.
#[implement(IAudioSessionEvents)]
struct SessionChanges {
    nudge: Nudge,
}

impl IAudioSessionEvents_Impl for SessionChanges_Impl {
    fn OnDisplayNameChanged(&self, _name: &PCWSTR, _context: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnIconPathChanged(&self, _path: &PCWSTR, _context: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnSimpleVolumeChanged(&self, _level: f32, _muted: BOOL, _context: *const GUID) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }

    fn OnChannelVolumeChanged(
        &self,
        _count: u32,
        _levels: *const f32,
        _changed: u32,
        _context: *const GUID,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnGroupingParamChanged(&self, _grouping: *const GUID, _context: *const GUID) -> windows::core::Result<()> {
        Ok(())
    }

    fn OnStateChanged(&self, _state: AudioSessionState) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }

    fn OnSessionDisconnected(&self, _reason: AudioSessionDisconnectReason) -> windows::core::Result<()> {
        (self.nudge)();
        Ok(())
    }
}
