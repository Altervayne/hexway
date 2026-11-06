//! What Hexway does when Windows ends the session, in order: Bluetooth it
//! turned off goes back on first, since a person whose mouse and keyboard
//! are Bluetooth needs them at the sign-in screen, then the Windows taskbar
//! Hexway hides comes back with its auto-hide as it was, then the settings
//! the debounce still holds are saved: Hexway's own, then Hexpick's, then
//! Hexspan's. Each is bounded, together inside the time Windows gives. The
//! order is the rank each registers at, never the order startup happens to
//! register them in.

/// One piece of work at session end, in the order it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum SessionEndWork {
    RestoreBluetooth,
    RestoreTaskbar,
    SaveSettings,
    SaveHexpick,
    SaveHexspan,
}

impl SessionEndWork {
    /// The rank it runs at: lower first.
    pub(in crate::app) fn rank(self) -> u32 {
        match self {
            SessionEndWork::RestoreBluetooth => 0,
            SessionEndWork::RestoreTaskbar => 1,
            SessionEndWork::SaveSettings => 2,
            SessionEndWork::SaveHexpick => 3,
            SessionEndWork::SaveHexspan => 4,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::SessionEndWork;

    #[test]
    fn bluetooth_then_the_taskbar_come_back_before_the_settings_are_saved() {
        assert!(SessionEndWork::RestoreBluetooth.rank() < SessionEndWork::RestoreTaskbar.rank());
        assert!(SessionEndWork::RestoreTaskbar.rank() < SessionEndWork::SaveSettings.rank());
    }
}
