//! What Hexway does when Windows ends the session, in order: Bluetooth it
//! turned off goes back on first, since a person whose mouse and keyboard
//! are Bluetooth needs them at the sign-in screen, then the settings the
//! debounce still holds are saved. Each is bounded, together inside the time
//! Windows gives. The order is the rank each registers at, never the order
//! startup happens to register them in.

/// One piece of work at session end, in the order it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum SessionEndWork {
    RestoreBluetooth,
    SaveSettings,
}

impl SessionEndWork {
    /// The rank it runs at: lower first.
    pub(in crate::app) fn rank(self) -> u32 {
        match self {
            SessionEndWork::RestoreBluetooth => 0,
            SessionEndWork::SaveSettings => 1,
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
    fn bluetooth_goes_back_on_before_the_settings_are_saved() {
        assert!(SessionEndWork::RestoreBluetooth.rank() < SessionEndWork::SaveSettings.rank());
    }
}
