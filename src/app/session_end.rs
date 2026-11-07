//! What Hexway does when Windows ends the session, in order: a recording is
//! asked to stop first, so its file finishes while the rest runs; Bluetooth
//! it turned off goes back on next, since a person whose mouse and keyboard
//! are Bluetooth needs them at the sign-in screen, then the Windows taskbar
//! Hexway hides comes back with its auto-hide as it was, then the settings
//! the debounce still holds are saved: Hexway's own, then Hexpick's, then
//! Hexspan's, then Hexsnap's; last, the recording's file is waited for. Each is bounded,
//! together inside the time Windows gives. The order is the rank each
//! registers at, never the order startup happens to register them in.

/// One piece of work at session end, in the order it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum SessionEndWork {
    StopRecording,
    RestoreBluetooth,
    RestoreTaskbar,
    SaveSettings,
    SaveHexpick,
    SaveHexspan,
    SaveHexsnap,
    AwaitRecording,
}

impl SessionEndWork {
    /// The rank it runs at: lower first.
    pub(in crate::app) fn rank(self) -> u32 {
        match self {
            SessionEndWork::StopRecording => 0,
            SessionEndWork::RestoreBluetooth => 1,
            SessionEndWork::RestoreTaskbar => 2,
            SessionEndWork::SaveSettings => 3,
            SessionEndWork::SaveHexpick => 4,
            SessionEndWork::SaveHexspan => 5,
            SessionEndWork::SaveHexsnap => 6,
            SessionEndWork::AwaitRecording => 7,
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

    #[test]
    fn a_recording_is_asked_to_stop_before_anything_and_waited_for_after_everything() {
        let every = [
            SessionEndWork::StopRecording,
            SessionEndWork::RestoreBluetooth,
            SessionEndWork::RestoreTaskbar,
            SessionEndWork::SaveSettings,
            SessionEndWork::SaveHexpick,
            SessionEndWork::SaveHexspan,
            SessionEndWork::SaveHexsnap,
            SessionEndWork::AwaitRecording,
        ];
        let ranks: Vec<u32> = every.iter().map(|work| work.rank()).collect();
        assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]), "{ranks:?}");
    }
}
