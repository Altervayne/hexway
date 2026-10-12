//! The Wi-Fi and Bluetooth radios through WinRT: access asked for once with a
//! limit, the radios listed with a limit (the first of each kind kept), a
//! handler on each that only nudges the worker, and turning one on or off,
//! which is sent and never waited for: its answer comes back through the
//! caller's answer, from whatever thread completes it. The list is read
//! again when asked, so an adapter plugged in later is found. Every handler
//! is removed when a radio is let go or the whole drops.

// -- Std Imports --
use std::marker::PhantomData;

// -- Windows Imports --
use windows::Devices::Radios::{
    Radio, RadioAccessStatus, RadioKind as WindowsKind, RadioState as WindowsState,
};
use windows::Foundation::TypedEventHandler;

// -- Crate Imports --
use super::super::bounded_wait::{CALL_LIMIT, finished_within};
use super::super::sound::Nudge;
use super::{RadioKind, RadioReading, RadioState};

/// What turning a radio on or off calls when Windows answers: whether it
/// allowed it. It may run on any thread.
pub type RadioAnswer = Box<dyn FnOnce(bool) + Send>;

/// One radio as the worker hears it.
struct Watched {
    kind: RadioKind,
    radio: Radio,
    handler: i64,
}

/// The radios Hexway shows.
pub struct Radios {
    allowed: bool,
    watched: Vec<Watched>,
    nudge: Nudge,
    _not_send: PhantomData<*const ()>,
}

impl Radios {
    /// Ask Windows for access to the radios and list them, their changes
    /// calling `nudge`. Access refused or not answered in time leaves the
    /// radios readable and never set.
    pub fn open(nudge: Nudge) -> Radios {
        let allowed = Radio::RequestAccessAsync().is_ok_and(|request| {
            let answered = finished_within(CALL_LIMIT, |done| {
                request.when(move |_| {
                    let _ = done.send(());
                })
            });
            answered && request.GetResults().is_ok_and(|status| status == RadioAccessStatus::Allowed)
        });
        let mut radios = Radios {
            allowed,
            watched: Vec::new(),
            nudge,
            _not_send: PhantomData,
        };
        radios.refresh();
        radios
    }

    /// Whether Windows lets Hexway turn the radios on and off.
    pub fn allowed(&self) -> bool {
        self.allowed
    }

    /// List the radios again, keeping the first of each kind. A list that
    /// does not come in time keeps the radios already heard.
    pub fn refresh(&mut self) {
        let Ok(request) = Radio::GetRadiosAsync() else {
            return;
        };
        let answered = finished_within(CALL_LIMIT, |done| {
            request.when(move |_| {
                let _ = done.send(());
            })
        });
        let Some(list) = answered.then(|| request.GetResults().ok()).flatten() else {
            return;
        };
        for old in std::mem::take(&mut self.watched) {
            let _ = old.radio.RemoveStateChanged(old.handler);
        }
        for index in 0..list.Size().unwrap_or(0) {
            let Ok(radio) = list.GetAt(index) else {
                continue;
            };
            let kind = match radio.Kind() {
                Ok(WindowsKind::WiFi) => RadioKind::WiFi,
                Ok(WindowsKind::Bluetooth) => RadioKind::Bluetooth,
                _ => continue,
            };
            if self.watched.iter().any(|watched| watched.kind == kind) {
                continue;
            }
            let nudge = self.nudge.clone();
            let handler = radio.StateChanged(&TypedEventHandler::new(move |_, _| {
                nudge();
                Ok(())
            }));
            if let Ok(handler) = handler {
                self.watched.push(Watched { kind, radio, handler });
            }
        }
    }

    /// Every radio heard, as it is now.
    pub fn read(&self) -> Vec<RadioReading> {
        self.watched
            .iter()
            .map(|watched| RadioReading {
                kind: watched.kind,
                state: match watched.radio.State() {
                    Ok(WindowsState::On) => RadioState::On,
                    Ok(WindowsState::Off) => RadioState::Off,
                    _ => RadioState::Disabled,
                },
            })
            .collect()
    }

    /// Turn the radio of `kind` on or off. Returns whether it was sent;
    /// `answer` hears whether Windows allowed it, once it says.
    pub fn set(&self, kind: RadioKind, on: bool, answer: RadioAnswer) -> bool {
        let Some(watched) = self.watched.iter().find(|watched| watched.kind == kind) else {
            return false;
        };
        let state = if on { WindowsState::On } else { WindowsState::Off };
        watched
            .radio
            .SetStateAsync(state)
            .and_then(|operation| {
                operation.when(move |result| answer(result.is_ok_and(|status| status == RadioAccessStatus::Allowed)))
            })
            .is_ok()
    }
}

impl Drop for Radios {
    fn drop(&mut self) {
        for watched in &self.watched {
            let _ = watched.radio.RemoveStateChanged(watched.handler);
        }
    }
}
