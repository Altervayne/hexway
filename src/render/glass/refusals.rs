//! The windows the compositor refused glass: how often, and whether each has
//! to wait before it may ask again.

// -- Crate Imports --
use crate::platform::WindowHandle;

struct Refusal {
    window: WindowHandle,
    waits: bool,
}

/// One entry for each window refused since they were last forgotten.
#[derive(Default)]
pub(super) struct Refusals {
    windows: Vec<Refusal>,
}

impl Refusals {
    /// Note that `window` was refused, and have it wait. Returns whether it
    /// had been before.
    pub(super) fn refuse(&mut self, window: WindowHandle) -> bool {
        if let Some(refusal) = self.windows.iter_mut().find(|refusal| refusal.window == window) {
            refusal.waits = true;
            return true;
        }
        self.windows.push(Refusal { window, waits: true });
        false
    }

    pub(super) fn waits(&self, window: WindowHandle) -> bool {
        self.windows.iter().any(|refusal| refusal.window == window && refusal.waits)
    }

    pub(super) fn any_waits(&self) -> bool {
        self.windows.iter().any(|refusal| refusal.waits)
    }

    /// Let every window ask again. Returns whether any waited.
    pub(super) fn let_ask(&mut self) -> bool {
        let any = self.any_waits();
        self.windows.iter_mut().for_each(|refusal| refusal.waits = false);
        any
    }
}
