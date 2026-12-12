//! The probe icon on the tray thread: its payloads, known by Hexway's probe
//! GUID, never reach the model. An add or a delete goes on to Explorer as a
//! request, so Explorer's own answer is the one the probe hears and the one
//! noted; a rect request is answered with nothing and goes no further. What
//! the tray decoded of each is noted for the probe to read once its calls
//! returned, which is after every note, since each call waits on the tray
//! thread's reply.

// -- Std Imports --
use std::os::windows::ffi::OsStrExt;
use std::sync::{Arc, Mutex, OnceLock};

// -- Crate Imports --
use super::forwarder::{AnswerSlot, CopyOutgoing, Outgoing};
use super::tray_thread::with_thread;
use crate::tray::{ProbeLook, ProbeSighting, REQUEST_WAIT, payload_kind, probe_guid, probe_sighting};

static LOOK: Mutex<ProbeLook> = Mutex::new(ProbeLook::new());

/// Hexway's probe GUID for this program, in wire order.
pub(in crate::platform) fn own_probe_guid() -> u128 {
    static GUID: OnceLock<u128> = OnceLock::new();
    *GUID.get_or_init(|| {
        let path = std::env::current_exe().unwrap_or_default();
        probe_guid(&path.as_os_str().encode_wide().collect::<Vec<u16>>())
    })
}

/// Forget what an earlier probe left noted.
pub(in crate::platform) fn clear_probe_look() {
    if let Ok(mut look) = LOOK.lock() {
        *look = ProbeLook::new();
    }
}

/// What the tray noted since the last clear, leaving nothing.
pub(in crate::platform) fn take_probe_look() -> ProbeLook {
    LOOK.lock().map(|mut look| std::mem::take(&mut *look)).unwrap_or_default()
}

fn note(sighting: ProbeSighting, answer: usize) {
    if let Ok(mut look) = LOOK.lock() {
        look.note(sighting, answer);
    }
}

/// The tray's reply to a payload of `kind` with `wparam`, when it is the
/// probe's; `None` for any other, which goes the usual way.
pub(super) fn receive_probe(kind: usize, wparam: usize, bytes: &[u8]) -> Option<isize> {
    let sighting = probe_sighting(payload_kind(kind), bytes, own_probe_guid())?;
    if matches!(sighting, ProbeSighting::Rect(_)) {
        note(sighting, 0);
        return Some(0);
    }
    let lane = with_thread(|state| Arc::clone(&state.lane));
    let slot = Arc::new(AnswerSlot::default());
    let outgoing = Outgoing::Copy(CopyOutgoing { kind, wparam, bytes: bytes.to_vec(), answer: Some(Arc::clone(&slot)), balloon: None });
    let queued = lane.and_then(|lane| lane.with_queue(|queue| queue.push_request(outgoing))).unwrap_or(false);
    let answer = if queued { slot.wait(REQUEST_WAIT) } else { 0 };
    note(sighting, answer);
    Some(answer as isize)
}
