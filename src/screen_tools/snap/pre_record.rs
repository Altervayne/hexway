//! The pre-record bar's choices on a held area: the countdown, from its own
//! menu (the delay's steps and a value written by hand in Hexsnap's
//! settings), and the two sound tracks, each a toggle that is only offered
//! where its track can be recorded, the microphone saying why it cannot; and
//! the pointer and the click rings, each a toggle. A choice holds for the
//! recording it starts.

// -- Crate Imports --
use super::capture_kinds::SnapKind;
use super::countdown::{LONGEST_COUNTDOWN, countdown_choices};
use super::record_flow::{Track, Tracks};
use super::snap_tool::SnapTool;

/// Whether a recording can take the microphone, and why not.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MicrophoneAccess {
    /// A microphone is there and Windows lets apps use it.
    Ready,
    /// Windows' privacy settings keep apps from the microphone.
    Blocked,
    /// No microphone is plugged in or enabled.
    Absent,
    /// Not looked at yet: not offered, and nothing said of why.
    #[default]
    Unknown,
}

impl MicrophoneAccess {
    /// The access a microphone `present` or not, `denied` to apps or not,
    /// gives: without one there is nothing to allow.
    pub fn of(present: bool, denied: bool) -> MicrophoneAccess {
        match (present, denied) {
            (false, _) => MicrophoneAccess::Absent,
            (true, true) => MicrophoneAccess::Blocked,
            (true, false) => MicrophoneAccess::Ready,
        }
    }
}

/// The sound tracks a recording can take now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SoundOffer {
    pub microphone: MicrophoneAccess,
    pub system_sound: bool,
}

impl SoundOffer {
    /// The offer before the devices are looked at: the system's sound, and
    /// no word yet on the microphone.
    pub const UNREAD: SoundOffer = SoundOffer { microphone: MicrophoneAccess::Unknown, system_sound: true };

    /// Whether `track` can be recorded.
    pub fn has(self, track: Track) -> bool {
        match track {
            Track::Microphone => self.microphone == MicrophoneAccess::Ready,
            Track::SystemSound => self.system_sound,
        }
    }
}

/// What the pre-record bar sets for the next recording.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PreRecord {
    /// The countdown, in whole seconds; 0 is none.
    pub countdown: u8,
    /// The countdown Hexsnap's settings hold, whose hand-written value the
    /// menu keeps as an entry of its own.
    pub stored: u8,
    pub tracks: Tracks,
    /// The tracks that can be recorded: a toggle takes no click without its
    /// track.
    pub available: SoundOffer,
    /// Whether the pointer is in the video.
    pub pointer: bool,
    /// Whether a ring marks each click in the video.
    pub clicks: bool,
}

impl Default for PreRecord {
    fn default() -> PreRecord {
        PreRecord {
            countdown: 3,
            stored: 3,
            tracks: Tracks::default(),
            available: SoundOffer::default(),
            pointer: true,
            clicks: false,
        }
    }
}

/// The digits typed in the countdown menu's field: two at most.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct TypedSeconds {
    digits: [u8; 2],
    count: u8,
}

impl TypedSeconds {
    /// What is typed, as text.
    fn text(self) -> String {
        self.digits[..usize::from(self.count)].iter().map(|digit| char::from(*digit)).collect()
    }
}

impl PreRecord {
    /// The bar's choices as Hexsnap's settings set them: `countdown`, and
    /// the tracks, each off where it cannot be recorded (`available`).
    pub fn from_settings(countdown: u32, tracks: Tracks, available: SoundOffer) -> PreRecord {
        let countdown = countdown.min(u32::from(LONGEST_COUNTDOWN)) as u8;
        let tracks = Tracks {
            microphone: tracks.microphone && available.has(Track::Microphone),
            system_sound: tracks.system_sound && available.has(Track::SystemSound),
        };
        PreRecord { countdown, stored: countdown, tracks, available, ..PreRecord::default() }
    }

    /// These choices with the pointer and the click rings as Hexsnap's
    /// settings set them.
    pub fn with_cursor(self, pointer: bool, clicks: bool) -> PreRecord {
        PreRecord { pointer, clicks, ..self }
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

    /// This tool with an area held, for the tests of the layers above.
    #[cfg(test)]
    pub fn with_held_area(mut self) -> SnapTool {
        self.held = true;
        self
    }

    /// The countdown button: open its menu, or close it. Only a held video's
    /// area has one.
    pub fn toggle_countdown_menu(&mut self) {
        (self.menu, self.more) = (!self.menu_open() && self.held && self.kind == SnapKind::Video, false);
        self.countdown_edit = None;
    }

    /// The "..." button of a pre-record bar too narrow for its toggles: open
    /// their menu, or close it. Opening it closes the countdown's.
    pub fn toggle_more_menu(&mut self) {
        (self.menu, self.more) = (!self.more_open() && self.held && self.kind == SnapKind::Video, true);
        self.countdown_edit = None;
    }

    /// Whether the "..." menu is open.
    pub fn more_open(&self) -> bool {
        self.menu && self.more
    }

    /// The pre-record bar was laid, `folded` when toggles left it for the
    /// "..." button. With none gone, the button is not there and its menu
    /// closes, so no unseen menu takes the next Esc or click.
    pub fn bar_folded(&mut self, folded: bool) {
        if !folded && std::mem::take(&mut self.more) {
            self.menu = false;
        }
    }

    /// The countdown at `place` in the menu, chosen; the menu closes. The
    /// entry after the countdowns opens the field for a value of the
    /// person's own instead, and the menu stays. Returns whether one was
    /// there.
    pub fn choose_countdown(&mut self, place: usize) -> bool {
        let choices = self.countdowns();
        if place == choices.len() && self.menu {
            self.countdown_edit = Some(TypedSeconds::default());
            return true;
        }
        self.menu = false;
        self.countdown_edit = None;
        let Some(seconds) = choices.get(place).copied() else {
            return false;
        };
        self.pre.countdown = seconds;
        true
    }

    /// The digits typed in the menu's field; `None` while it is closed.
    /// The field lives only as long as the menu it hangs in: whatever closes
    /// the menu (a click in the area, a drag, a restart) closes it too.
    pub fn countdown_edit(&self) -> Option<String> {
        self.countdown_edit.filter(|_| self.menu).map(|typed| typed.text())
    }

    /// A digit typed in the field, up to two. Returns whether one was taken.
    pub fn type_countdown_digit(&mut self, digit: char) -> bool {
        let open = self.menu;
        match self.countdown_edit.as_mut().filter(|_| open) {
            Some(typed) if digit.is_ascii_digit() && usize::from(typed.count) < typed.digits.len() => {
                typed.digits[usize::from(typed.count)] = digit as u8;
                typed.count += 1;
                true
            }
            _ => false,
        }
    }

    /// Backspace in the field. Returns whether it took a digit away.
    pub fn countdown_backspace(&mut self) -> bool {
        let open = self.menu;
        match self.countdown_edit.as_mut().filter(|_| open) {
            Some(typed) if typed.count > 0 => {
                typed.count -= 1;
                true
            }
            _ => false,
        }
    }

    /// Enter in the field: a whole number of seconds from 0 to 30 becomes the
    /// countdown, kept as an entry of the menu, and the menu closes. Anything
    /// else changes nothing and the field stays. Returns the countdown set.
    pub fn commit_countdown_edit(&mut self) -> Option<u8> {
        let seconds = self.countdown_edit.filter(|_| self.menu)?.text().parse::<u8>().ok().filter(|seconds| *seconds <= LONGEST_COUNTDOWN)?;
        self.countdown_edit = None;
        self.menu = false;
        self.pre.countdown = seconds;
        self.pre.stored = seconds;
        Some(seconds)
    }

    /// A sound toggle: `track` on or off, where it can be recorded. Returns
    /// whether it changed.
    pub fn toggle_track(&mut self, track: Track) -> bool {
        if !self.pre.available.has(track) || !self.held {
            return false;
        }
        let tracks = &mut self.pre.tracks;
        match track {
            Track::Microphone => tracks.microphone = !tracks.microphone,
            Track::SystemSound => tracks.system_sound = !tracks.system_sound,
        }
        true
    }

    /// The pointer toggle: the pointer in the video, or out of it. Returns
    /// the new value; none without a held area.
    pub fn toggle_pointer(&mut self) -> Option<bool> {
        self.held.then(|| {
            self.pre.pointer = !self.pre.pointer;
            self.pre.pointer
        })
    }

    /// The clicks toggle: a ring at each click in the video, or none.
    /// Returns the new value; none without a held area.
    pub fn toggle_clicks(&mut self) -> Option<bool> {
        self.held.then(|| {
            self.pre.clicks = !self.pre.clicks;
            self.pre.clicks
        })
    }

    /// What can be recorded was read again: a track newly offered takes the
    /// setting `stored`, one no longer offered goes off, the rest keep the
    /// person's choice. Returns whether the bar changed.
    pub fn offer_sound(&mut self, available: SoundOffer, stored: Tracks) -> bool {
        let before = self.pre;
        for track in [Track::Microphone, Track::SystemSound] {
            if self.pre.available.has(track) != available.has(track) {
                *self.pre.tracks.of(track) = available.has(track) && stored.has(track);
            }
        }
        self.pre.available = available;
        self.pre != before
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MicrophoneAccess, PreRecord, SoundOffer};
    use crate::screen_tools::FrameSet;
    use crate::screen_tools::session::frame_set::VirtualPoint;
    use crate::screen_tools::session::session_state::Intent;
    use crate::screen_tools::snap::capture_kinds::{Desk, Held, SnapAction, SnapKind, SnapMode, SnapOffer};
    use crate::screen_tools::snap::record_flow::{Track, Tracks};
    use crate::screen_tools::snap::snap_tool::SnapTool;

    const NONE: SoundOffer = SoundOffer { microphone: MicrophoneAccess::Absent, system_sound: false };
    const ALL: SoundOffer = SoundOffer { microphone: MicrophoneAccess::Ready, system_sound: true };

    fn held(pre: PreRecord) -> SnapTool {
        let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0);
        tool.set_pre_record(pre);
        tool.held = true;
        tool
    }

    #[test]
    fn the_settings_set_the_countdown_and_each_track_stays_off_where_it_cannot_be_recorded() {
        let both = Tracks { microphone: true, system_sound: true };
        assert_eq!(PreRecord::from_settings(45, both, ALL).countdown, 30, "never past 30 seconds");
        assert_eq!(PreRecord::from_settings(5, both, ALL).tracks, both);
        assert_eq!(PreRecord::from_settings(5, both, NONE).tracks, Tracks::default(), "no sound, no track");
        let system = Tracks { microphone: false, system_sound: true };
        for microphone in [MicrophoneAccess::Blocked, MicrophoneAccess::Absent] {
            let offer = SoundOffer { microphone, system_sound: true };
            assert_eq!(PreRecord::from_settings(5, both, offer).tracks, system, "{microphone:?}: the microphone stays off");
        }
    }

    #[test]
    fn a_microphone_is_absent_before_it_is_blocked_and_ready_only_when_present_and_allowed() {
        assert_eq!(MicrophoneAccess::of(true, false), MicrophoneAccess::Ready);
        assert_eq!(MicrophoneAccess::of(true, true), MicrophoneAccess::Blocked);
        assert_eq!(MicrophoneAccess::of(false, true), MicrophoneAccess::Absent, "nothing to allow");
        assert_eq!(MicrophoneAccess::of(false, false), MicrophoneAccess::Absent);
        assert!(ALL.has(Track::Microphone) && !SoundOffer { microphone: MicrophoneAccess::Blocked, ..ALL }.has(Track::Microphone));
    }

    #[test]
    fn the_menu_chooses_a_countdown_for_this_recording_and_keeps_the_hand_value() {
        let mut tool = held(PreRecord::from_settings(12, Tracks::default(), NONE));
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
    fn the_last_entry_opens_a_field_whose_whole_seconds_become_the_countdown_and_an_entry_of_the_menu() {
        let mut tool = held(PreRecord::from_settings(3, Tracks::default(), NONE));
        tool.toggle_countdown_menu();
        assert!(tool.choose_countdown(4), "the entry after the four");
        assert!(tool.menu_open() && tool.countdown_edit().as_deref() == Some(""), "the menu stays, the field opens empty");
        assert_eq!(tool.commit_countdown_edit(), None, "nothing typed");
        assert!(tool.type_countdown_digit('4') && tool.type_countdown_digit('5'));
        assert!(!tool.type_countdown_digit('1'), "two digits at most");
        assert_eq!(tool.commit_countdown_edit(), None, "45 is past 30");
        assert_eq!(tool.countdown_edit().as_deref(), Some("45"), "the field stays");
        assert!(tool.countdown_backspace() && tool.countdown_backspace() && !tool.countdown_backspace());
        assert!(!tool.type_countdown_digit('x'));
        assert!(tool.type_countdown_digit('1') && tool.type_countdown_digit('2'));
        assert_eq!(tool.commit_countdown_edit(), Some(12));
        assert_eq!((tool.pre_record().countdown, tool.pre_record().stored), (12, 12));
        assert_eq!((tool.menu_open(), tool.countdown_edit()), (false, None));
        assert_eq!(tool.countdowns(), [0, 3, 5, 10, 12], "kept as an entry");
        tool.toggle_countdown_menu();
        tool.choose_countdown(5);
        let frames = FrameSet::<Vec<u8>>::new(Vec::new());
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        assert!(tool.cancel(desk), "Esc lets go of the menu and its field");
        assert_eq!((tool.menu_open(), tool.countdown_edit()), (false, None));
        assert_eq!(tool.commit_countdown_edit(), None, "no field, nothing to commit");
    }

    #[test]
    fn the_field_ends_with_its_menu_whatever_closes_the_menu_and_the_limit_is_30() {
        let mut tool = held(PreRecord::from_settings(3, Tracks::default(), NONE));
        tool.toggle_countdown_menu();
        tool.choose_countdown(4);
        assert!(tool.type_countdown_digit('3') && tool.type_countdown_digit('0'));
        assert_eq!(tool.commit_countdown_edit(), Some(30), "30 is accepted");
        tool.toggle_countdown_menu();
        tool.choose_countdown(tool.countdowns().len());
        assert!(tool.type_countdown_digit('3') && tool.type_countdown_digit('1'));
        assert_eq!(tool.commit_countdown_edit(), None, "31 is refused");
        assert_eq!(tool.countdown_edit().as_deref(), Some("31"));
        // A click in the area, a drag or a restart closes the menu only.
        tool.menu = false;
        assert_eq!(tool.countdown_edit(), None, "the field went with the menu");
        assert!(!tool.type_countdown_digit('1') && !tool.countdown_backspace());
        assert_eq!(tool.commit_countdown_edit(), None);
        assert_eq!(tool.pre_record().countdown, 30, "nothing was set by the refused value");
        tool.toggle_countdown_menu();
        assert_eq!(tool.countdown_edit(), None, "reopened: no old digits");
    }

    #[test]
    fn an_open_more_menu_closes_once_the_bar_fits_whole_so_esc_and_a_click_act_on_the_area() {
        let mut tool = held(PreRecord::default());
        tool.toggle_more_menu();
        tool.bar_folded(true);
        assert!(tool.more_open(), "still folded: the menu stays");
        tool.bar_folded(false);
        assert!(!tool.more_open() && !tool.menu_open(), "re-fitted whole: no unseen menu");
        let frames = FrameSet::<Vec<u8>>::new(Vec::new());
        let desk = Desk { frames: &frames, windows: &[], boxes: &[] };
        let click = Intent::Click { at: VirtualPoint { x: 5, y: 5 }, shift: false };
        assert_eq!(tool.on_intent(click, Held::default(), desk), SnapAction::Nothing, "the held area's click");
        assert!(tool.held());
        assert!(tool.cancel(desk) && !tool.held(), "Esc lets go of the area");
        let mut countdown = held(PreRecord::default());
        countdown.toggle_countdown_menu();
        countdown.bar_folded(false);
        assert!(countdown.menu_open(), "the countdown's menu is not the \"...\" menu");
    }

    #[test]
    fn a_sound_toggle_turns_only_where_its_track_can_be_recorded() {
        let mut silent = held(PreRecord::from_settings(3, Tracks::default(), NONE));
        assert!(!silent.toggle_track(Track::Microphone));
        assert_eq!(silent.pre_record().tracks, Tracks::default());
        let system = Tracks { microphone: false, system_sound: true };
        let blocked = SoundOffer { microphone: MicrophoneAccess::Blocked, system_sound: true };
        let mut sound = held(PreRecord::from_settings(3, Tracks::default(), blocked));
        assert!(!sound.toggle_track(Track::Microphone), "Windows blocks the microphone");
        assert!(sound.toggle_track(Track::SystemSound));
        assert_eq!(sound.pre_record().tracks, system);
        let mut both = held(PreRecord::from_settings(3, Tracks::default(), ALL));
        assert!(both.toggle_track(Track::Microphone) && both.toggle_track(Track::SystemSound));
        assert_eq!(both.pre_record().tracks, Tracks { microphone: true, system_sound: true });
    }

    #[test]
    fn the_pointer_and_clicks_toggles_come_from_the_settings_and_flip_only_on_a_held_area() {
        let defaults = PreRecord::from_settings(3, Tracks::default(), NONE);
        assert_eq!((defaults.pointer, defaults.clicks), (true, false), "the pointer shown, no rings");
        let mut tool = held(PreRecord::from_settings(3, Tracks::default(), NONE).with_cursor(false, true));
        assert_eq!((tool.pre_record().pointer, tool.pre_record().clicks), (false, true));
        assert_eq!(tool.toggle_pointer(), Some(true));
        assert_eq!(tool.toggle_clicks(), Some(false));
        assert_eq!(tool.toggle_clicks(), Some(true));
        assert_eq!((tool.pre_record().pointer, tool.pre_record().clicks), (true, true));
        tool.held = false;
        assert_eq!((tool.toggle_pointer(), tool.toggle_clicks()), (None, None), "no held area, no bar");
        assert_eq!((tool.pre_record().pointer, tool.pre_record().clicks), (true, true));
    }

    #[test]
    fn a_late_look_at_the_devices_offers_the_microphone_with_its_setting_and_keeps_the_person_s_choices() {
        let stored = Tracks { microphone: true, system_sound: true };
        let mut tool = held(PreRecord::from_settings(3, stored, SoundOffer::UNREAD));
        assert!(!SoundOffer::UNREAD.has(Track::Microphone), "not offered before the look");
        assert_eq!(tool.pre_record().tracks, Tracks { microphone: false, system_sound: true });
        assert!(tool.toggle_track(Track::SystemSound), "the person turns the system's sound off");
        assert!(tool.offer_sound(ALL, stored), "the bar changes");
        assert_eq!(tool.pre_record().tracks, Tracks { microphone: true, system_sound: false }, "the choice made stays");
        assert!(!tool.offer_sound(ALL, stored), "the same answer changes nothing");
        let blocked = SoundOffer { microphone: MicrophoneAccess::Blocked, ..ALL };
        assert!(tool.offer_sound(blocked, stored));
        assert_eq!((tool.pre_record().tracks.microphone, tool.pre_record().available), (false, blocked));
    }
}
