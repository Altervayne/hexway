//! The consent store's keys as the watch waits on them: each capability's
//! key with its subtree, and the consent store's own key while a capability
//! has none yet, each armed on an event of its own, waited on together with
//! the stop.

// -- Windows Imports --
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, REG_NOTIFY_CHANGE_LAST_SET, REG_NOTIFY_CHANGE_NAME, REG_NOTIFY_THREAD_AGNOSTIC,
    RegNotifyChangeKeyValue,
};
use windows::Win32::System::Threading::{CreateEventW, WaitForMultipleObjects};

// -- Crate Imports --
use super::consent_store::OpenKey;
use super::consent_watch::{KeyWatch, Woken};
use super::{CONSENT_STORE, ConsentCapability, capability_path};

/// The owner number of the consent store's own key among the events.
const STORE: usize = 3;

/// Arm `key`'s change notification on `event`, its subtree with it when
/// `subtree`. Returns whether it is armed.
fn arm(key: HKEY, event: HANDLE, subtree: bool) -> bool {
    let filter = REG_NOTIFY_CHANGE_NAME | REG_NOTIFY_CHANGE_LAST_SET | REG_NOTIFY_THREAD_AGNOSTIC;
    // SAFETY: an open key and an event its owner keeps open; the notification
    // is asynchronous and only signals the event.
    unsafe { RegNotifyChangeKeyValue(key, subtree, filter, Some(event), true) == ERROR_SUCCESS }
}

/// An unnamed auto-reset event with default security.
fn new_event() -> Option<HANDLE> {
    // SAFETY: creates an event this watch owns and closes.
    unsafe { CreateEventW(None, false, false, None) }.ok()
}

/// The keys, the consent store's own, their events and the stop, on the
/// watch thread.
pub(super) struct RegistryWatch {
    keys: Vec<Option<OpenKey>>,
    store: Option<OpenKey>,
    events: Vec<HANDLE>,
    /// Each event's capability index, or `STORE`.
    owners: Vec<usize>,
    stop: HANDLE,
}

impl RegistryWatch {
    pub(super) fn open(stop: HANDLE) -> RegistryWatch {
        let path: Vec<u16> = CONSENT_STORE.trim_end_matches('\\').encode_utf16().chain(std::iter::once(0)).collect();
        let mut watch = RegistryWatch { keys: Vec::new(), store: None, events: Vec::new(), owners: Vec::new(), stop };
        watch.keys = (0..3).map(|_| None).collect();
        watch.store = OpenKey::open(HKEY_CURRENT_USER, &path);
        if let (Some(store), Some(event)) = (watch.store.as_ref(), new_event()) {
            arm(store.0, event, false);
            watch.events.push(event);
            watch.owners.push(STORE);
        }
        watch.adopt();
        watch
    }

    fn event_of(&self, owner: usize) -> Option<HANDLE> {
        let slot = self.owners.iter().position(|listed| *listed == owner)?;
        self.events.get(slot).copied()
    }
}

impl KeyWatch for RegistryWatch {
    fn wait(&mut self, milliseconds: u32) -> Woken {
        let mut handles = self.events.clone();
        handles.push(self.stop);
        // SAFETY: every handle stays open for the wait: the events until this
        // value drops, the stop until its sentinel is joined after this thread.
        let woken = unsafe { WaitForMultipleObjects(&handles, false, milliseconds) };
        if woken == WAIT_TIMEOUT {
            return Woken::Quiet;
        }
        let index = woken.0.wrapping_sub(WAIT_OBJECT_0.0) as usize;
        match self.owners.get(index) {
            Some(&STORE) => Woken::Store,
            Some(owner) => Woken::Key(*owner),
            None => Woken::Stopped,
        }
    }

    fn rearm(&mut self, index: usize) -> bool {
        match (self.keys.get(index), self.event_of(index)) {
            (Some(Some(key)), Some(event)) => arm(key.0, event, true),
            _ => false,
        }
    }

    fn adopt(&mut self) -> [bool; 3] {
        if let (Some(store), Some(event)) = (self.store.as_ref(), self.event_of(STORE)) {
            arm(store.0, event, false);
        }
        let mut adopted = [false; 3];
        for capability in ConsentCapability::ALL {
            let index = capability.index();
            if self.keys[index].is_some() {
                continue;
            }
            let Some(key) = OpenKey::open(HKEY_CURRENT_USER, &capability_path(capability)) else {
                continue;
            };
            let Some(event) = new_event() else {
                continue;
            };
            adopted[index] = arm(key.0, event, true);
            self.keys[index] = Some(key);
            self.events.push(event);
            self.owners.push(index);
        }
        adopted
    }
}

impl Drop for RegistryWatch {
    fn drop(&mut self) {
        // The keys close first, which ends their notifications.
        self.keys.clear();
        self.store = None;
        for event in self.events.drain(..) {
            // SAFETY: closes an event this value created, once.
            unsafe {
                let _ = CloseHandle(event);
            }
        }
    }
}
