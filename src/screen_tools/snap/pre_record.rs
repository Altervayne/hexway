//! The pre-record bar's choices on a held area: the countdown, from its own
//! menu (the delay's steps and a value written by hand in Hexsnap's
//! settings), and the two sound tracks, each a toggle that is only offered
//! where sound can be recorded. A choice holds for the recording it starts.

// -- Crate Imports --
use super::countdown::{LONGEST_COUNTDOWN, countdown_choices};
use super::record_flow::{Track, Tracks};
use super::snap_tool::SnapTool;

/// What the pre-record bar sets for the next recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreRecord {
    /// The countdown, in whole seconds; 0 is none.
    pub countdown: u8,
    /// The countdown Hexsnap's settings hold, whose hand-written value the
    /// menu keeps as an entry of its own.
    pub stored: u8,
    pub tracks: Tracks,
    /// Whether sound can be recorded at all: the toggles take no click
    /// without it.
    pub sound: bool,
}

impl Default for PreRecord {
    fn default() -> PreRecord {
        PreRecord { countdown: 3, stored: 3, tracks: Tracks::default(), sound: false }
    }
}

impl PreRecord {
    /// The bar's choices as Hexsnap's settings set them: `countdown`, and
    /// the tracks, which stay off where sound cannot be recorded.
    pub fn from_settings(countdown: u32, tracks: Tracks, sound: bool) -> PreRecord {
        let countdown = countdown.min(u32::from(LONGEST_COUNTDOWN)) as u8;
        let tracks = if sound { tracks } else { Tracks::default() };
        PreRecord { countdown, stored: countdown, tracks, sound }
    }
}

impl SnapTool {
    /// What the pre-record bar sets.
    pub fn pre_record(&self) -> PreRecord {
        self.pre
    }

    /// Set the pre-record bar's choices, as a session opens.
    pub fn set_pre_record(&mut self, pre: PreRecord) {
        self.pre = pre;
    }

    /// The countdowns the menu offers, in its order.
    pub fn countdowns(&self) -> Vec<u8> {
        countdown_choices(self.pre.stored)
    }

    /// The countdown button: open its menu, or close it. Only a held area
    /// has one.
    pub fn toggle_countdown_menu(&mut self) {
        self.menu = !self.menu && self.held;
    }

    /// The countdown at `place` in the menu, chosen; the menu closes.
    /// Returns whether one was there.
    pub fn choose_countdown(&mut self, place: usize) -> bool {
        self.menu = false;
        let Some(seconds) = self.countdowns().get(place).copied() else {
            return false;
        };
        self.pre.countdown = seconds;
        true
    }

    /// A sound toggle: `track` on or off, where sound can be recorded.
    /// Returns whether it changed.
    pub fn toggle_track(&mut self, track: Track) -> bool {
        if !self.pre.sound || !self.held {
            return false;
        }
        let tracks = &mut self.pre.tracks;
        match track {
            Track::Microphone => tracks.microphone = !tracks.microphone,
            Track::SystemSound => tracks.system_sound = !tracks.system_sound,
        }
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::PreRecord;
    use crate::screen_tools::snap::capture_kinds::{SnapKind, SnapMode, SnapOffer};
    use crate::screen_tools::snap::record_flow::{Track, Tracks};
    use crate::screen_tools::snap::snap_tool::SnapTool;

    fn held(pre: PreRecord) -> SnapTool {
        let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0);
        tool.set_pre_record(pre);
        tool.held = true;
        tool
    }

    #[test]
    fn the_settings_set_the_countdown_and_the_tracks_stay_off_without_sound() {
        let both = Tracks { microphone: true, system_sound: true };
        assert_eq!(PreRecord::from_settings(45, both, true).countdown, 30, "never past 30 seconds");
        assert_eq!(PreRecord::from_settings(5, both, true).tracks, both);
        assert_eq!(PreRecord::from_settings(5, both, false).tracks, Tracks::default(), "no sound, no track");
    }

    #[test]
    fn the_menu_chooses_a_countdown_for_this_recording_and_keeps_the_hand_value() {
        let mut tool = held(PreRecord::from_settings(12, Tracks::default(), false));
        assert_eq!(tool.countdowns(), [0, 3, 5, 10, 12]);
        tool.toggle_countdown_menu();
        assert!(tool.menu_open());
        assert!(tool.choose_countdown(2));
        assert_eq!((tool.pre_record().countdown, tool.menu_open()), (5, false));
        assert_eq!(tool.countdowns(), [0, 3, 5, 10, 12], "the hand value stays an entry");
        assert!(!tool.choose_countdown(9));
        tool.held = false;
        tool.toggle_countdown_menu();
        assert!(!tool.menu_open(), "no menu without a held area");
    }

    #[test]
    fn a_sound_toggle_turns_only_where_sound_can_be_recorded() {
        let mut silent = held(PreRecord::from_settings(3, Tracks::default(), false));
        assert!(!silent.toggle_track(Track::Microphone));
        assert_eq!(silent.pre_record().tracks, Tracks::default());
        let mut sound = held(PreRecord::from_settings(3, Tracks::default(), true));
        assert!(sound.toggle_track(Track::SystemSound));
        assert_eq!(sound.pre_record().tracks, Tracks { microphone: false, system_sound: true });
    }
}
