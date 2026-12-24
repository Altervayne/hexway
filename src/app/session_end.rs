//! What Hexway does when Windows ends the session, in order: a recording is
//! asked to stop first, so its file finishes while the rest runs; the icon
//! cache is told to stop next, so it starts no save of a file it can
//! rebuild while the session ends, and nothing waits on it; the icon
//! recheck after it, so it asks the shell for nothing more; Bluetooth
//! it turned off goes back on next, since a person whose mouse and keyboard
//! are Bluetooth needs them at the sign-in screen, then the Windows taskbar
//! Hexway hides comes back with its auto-hide as it was, then the settings
//! the debounce still holds are saved: Hexway's own, then Hexpick's, then
//! Hexspan's, then Hexsnap's, then Hexboard's; the recording's file is waited
//! for next, and last the clipboard history's index is written. Each is bounded,
//! together inside the time Windows gives. The order is the rank each
//! registers at, never the order startup happens to register them in.

/// One piece of work at session end, in the order it runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum SessionEndWork {
    StopRecording,
    StopIconCache,
    StopIconRecheck,
    RestoreBluetooth,
    RestoreTaskbar,
    SaveSettings,
    SaveHexpick,
    SaveHexspan,
    SaveHexsnap,
    SaveHexboard,
    AwaitRecording,
    SaveClipboard,
}

impl SessionEndWork {
    /// The rank it runs at: lower first.
    pub(in crate::app) fn rank(self) -> u32 {
        match self {
            SessionEndWork::StopRecording => 0,
            SessionEndWork::StopIconCache => 1,
            SessionEndWork::StopIconRecheck => 2,
            SessionEndWork::RestoreBluetooth => 3,
            SessionEndWork::RestoreTaskbar => 4,
            SessionEndWork::SaveSettings => 5,
            SessionEndWork::SaveHexpick => 6,
            SessionEndWork::SaveHexspan => 7,
            SessionEndWork::SaveHexsnap => 8,
            SessionEndWork::SaveHexboard => 9,
            SessionEndWork::AwaitRecording => 10,
            SessionEndWork::SaveClipboard => 11,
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
    fn a_recording_is_asked_to_stop_before_anything_and_waited_for_after_the_settings_and_before_the_clipboard() {
        let every = [
            SessionEndWork::StopRecording,
            SessionEndWork::StopIconCache,
            SessionEndWork::StopIconRecheck,
            SessionEndWork::RestoreBluetooth,
            SessionEndWork::RestoreTaskbar,
            SessionEndWork::SaveSettings,
            SessionEndWork::SaveHexpick,
            SessionEndWork::SaveHexspan,
            SessionEndWork::SaveHexsnap,
            SessionEndWork::SaveHexboard,
            SessionEndWork::AwaitRecording,
            SessionEndWork::SaveClipboard,
        ];
        let ranks: Vec<u32> = every.iter().map(|work| work.rank()).collect();
        assert!(ranks.windows(2).all(|pair| pair[0] < pair[1]), "{ranks:?}");
    }
}
