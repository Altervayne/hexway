//! When a settings watch that stopped on its own is armed again. A watch ends
//! when its folder goes or the system refuses it. A watch whose folder appeared
//! or vanished arms again in the new mode at once. In the same mode it gets one
//! retry, so a folder that arms and fails at once cannot respawn forever; after
//! that, the next save arms it again.

// -- Crate Imports --
use crate::platform::WatchedChanges;

/// How many times a watch that ended is armed again in the same mode.
const RETRIES_IN_ONE_MODE: u32 = 1;

// #################
// # Watch restart #
// #################

/// The restarts spent since the last change of mode.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct WatchRestarts {
    mode: Option<WatchedChanges>,
    retries: u32,
}

impl WatchRestarts {
    /// A watch for `ended` stopped on its own, and the folder now calls for a
    /// watch for `wanted`: whether to arm it.
    pub(super) fn after_end(&mut self, ended: WatchedChanges, wanted: WatchedChanges) -> bool {
        if wanted != ended {
            *self = WatchRestarts::default();
            return true;
        }
        if self.mode != Some(ended) {
            *self = WatchRestarts {
                mode: Some(ended),
                retries: 0,
            };
        }
        if self.retries >= RETRIES_IN_ONE_MODE {
            return false;
        }
        self.retries += 1;
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::WatchRestarts;
    use crate::platform::WatchedChanges::{Files, Folders};

    #[test]
    fn a_folder_that_appears_or_vanishes_always_arms_the_other_mode() {
        let mut restarts = WatchRestarts::default();
        for _ in 0..5 {
            assert!(restarts.after_end(Files, Folders));
            assert!(restarts.after_end(Folders, Files));
        }
    }

    #[test]
    fn the_same_mode_gets_one_retry_and_then_waits() {
        let mut restarts = WatchRestarts::default();
        assert!(restarts.after_end(Files, Files));
        assert!(!restarts.after_end(Files, Files));
        assert!(!restarts.after_end(Files, Files));
    }

    #[test]
    fn a_change_of_mode_gives_the_retry_back() {
        let mut restarts = WatchRestarts::default();
        assert!(restarts.after_end(Files, Files));
        assert!(!restarts.after_end(Files, Files));
        assert!(restarts.after_end(Files, Folders));
        assert!(restarts.after_end(Folders, Folders));
        assert!(!restarts.after_end(Folders, Folders));
    }
}
