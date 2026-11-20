//! The pre-record bar that takes the place of Hexsnap's bar on a held area:
//! Record, the countdown button with its menu (the bar's painted menu, as
//! the Delay menu is), a divider, the Microphone and System sound toggles,
//! a divider, the area's size, the magnet and Close. Record is dim while the area is
//! too small, and each toggle while its track cannot be recorded, the
//! microphone's saying Windows blocks it or there is none. Its hint is
//! the held area's keys, or what the area is noted for. What a click on a
//! part asks for is read here, by the part's place.

// -- Crate Imports --
use super::mode_bar::SnapControl;
use crate::locale::Catalog;
use crate::screen_tools::{MicrophoneAccess, SnapTool, Track};
use crate::ui::copy::{
    RECORD_AREA, RECORD_COUNTDOWN, RECORD_COUNTDOWN_EDIT, RECORD_COUNTDOWN_OFF, RECORD_COUNTDOWN_OTHER, RECORD_MICROPHONE, RECORD_RECORD, RECORD_SYSTEM_SOUND,
    RECORD_TRACK_ABSENT, RECORD_TRACK_BLOCKED, RECORD_TRACK_OFF, RECORD_TRACK_ON, SNAP_DELAY_SECONDS, SNAP_DELAY_SHORT, TIP_CLOSE,
};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::glyph_instruments::CLOCK;
use crate::ui::glyphs::shell_glyphs::MICROPHONE;
use crate::ui::glyphs::status_glyphs::SPEAKER;
use crate::ui::instruments::bar_menu::{MENU_PART, MenuItem};
use crate::ui::instruments::bar_state::BarControl;
use crate::ui::instruments::hint_list::ALL_KEYS_PART;
use crate::ui::instruments::instrument_bar::BarPart;
use crate::ui::instruments::magnet_part::MagnetWords;

/// Each part's place on the bar.
const RECORD_PART: usize = 0;
pub(super) const COUNTDOWN_PART: usize = 1;
const MICROPHONE_PART: usize = 3;
const SYSTEM_SOUND_PART: usize = 4;
const MAGNET_PART: usize = 7;
const CLOSE_PART: usize = 8;

/// What the app worked out about the held area for the bar: its size as
/// recorded, in real pixels, what to note about it, and whether Record is
/// off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeldFacts<'a> {
    pub size: (u32, u32),
    pub note: Option<&'a str>,
    pub record_off: bool,
}

/// The words the pre-record bar shows, worded once a frame.
pub(super) struct PreRecordWords<'a> {
    record: &'a str,
    countdown: String,
    microphone: &'a str,
    system_sound: &'a str,
    on: &'a str,
    off: &'a str,
    blocked: &'a str,
    absent: &'a str,
    size: String,
    magnet: MagnetWords,
    close_tip: &'a str,
    countdowns: Vec<String>,
    /// The menu's last entry: the way into a value of the person's own, or
    /// that value as it is typed.
    other: String,
}

/// A countdown in the menu's words: none, or its seconds.
fn countdown_item(seconds: u8, catalog: &Catalog) -> String {
    match seconds {
        0 => catalog.text(RECORD_COUNTDOWN_OFF).to_owned(),
        seconds => catalog.fill(SNAP_DELAY_SECONDS, [&seconds.to_string()]),
    }
}

impl<'a> PreRecordWords<'a> {
    /// The words for the area of `tool`, `control` being whether Ctrl is held.
    pub(super) fn new(tool: &SnapTool, (width, height): (u32, u32), control: bool, catalog: &'a Catalog) -> PreRecordWords<'a> {
        let chosen = match tool.pre_record().countdown {
            0 => catalog.text(RECORD_COUNTDOWN_OFF).to_owned(),
            seconds => catalog.fill(SNAP_DELAY_SHORT, [&seconds.to_string()]),
        };
        PreRecordWords {
            record: catalog.text(RECORD_RECORD),
            countdown: catalog.fill(RECORD_COUNTDOWN, [&chosen]),
            microphone: catalog.text(RECORD_MICROPHONE),
            system_sound: catalog.text(RECORD_SYSTEM_SOUND),
            on: catalog.text(RECORD_TRACK_ON),
            off: catalog.text(RECORD_TRACK_OFF),
            blocked: catalog.text(RECORD_TRACK_BLOCKED),
            absent: catalog.text(RECORD_TRACK_ABSENT),
            size: catalog.fill(RECORD_AREA, [&format!("{width} x {height}")]),
            magnet: MagnetWords::new(tool.snapping(), control, catalog),
            close_tip: catalog.text(TIP_CLOSE),
            countdowns: tool.countdowns().into_iter().map(|seconds| countdown_item(seconds, catalog)).collect(),
            other: match tool.countdown_edit() {
                Some(typed) => catalog.fill(RECORD_COUNTDOWN_EDIT, [&format!("{typed}|")]),
                None => catalog.text(RECORD_COUNTDOWN_OTHER).to_owned(),
            },
        }
    }

    /// How many items the countdown menu has: the countdowns, then the way
    /// into a value of the person's own.
    pub(super) fn menu_length(&self) -> usize {
        self.countdowns.len() + 1
    }

    /// The countdown menu's items, the chosen one ticked.
    pub(super) fn menu_items(&self, tool: &SnapTool) -> Vec<MenuItem<'_>> {
        let chosen = tool.pre_record().countdown;
        let choices = tool.countdowns();
        let named = choices.iter().zip(&self.countdowns).map(|(seconds, label)| MenuItem { label, chosen: *seconds == chosen });
        named.chain([MenuItem { label: &self.other, chosen: false }]).collect()
    }
}

/// The pre-record bar's parts for `tool`, Record off when `record_off`.
pub(super) fn pre_record_parts<'w>(tool: &SnapTool, words: &'w PreRecordWords<'w>, record_off: bool) -> Vec<BarPart<'w>> {
    let pre = tool.pre_record();
    let state = |on: bool| if on { words.on } else { words.off };
    let (microphone, system_sound) = (pre.tracks.microphone, pre.tracks.system_sound);
    // Before the devices are read nothing is claimed: the toggle is off.
    let microphone_state = match pre.available.microphone {
        MicrophoneAccess::Ready | MicrophoneAccess::Unknown => state(microphone),
        MicrophoneAccess::Blocked => words.blocked,
        MicrophoneAccess::Absent => words.absent,
    };
    vec![
        BarPart::Record { label: words.record, glyph: None, disabled: record_off },
        BarPart::Menu { glyph: &CLOCK, label: &words.countdown, open: tool.menu_open() },
        BarPart::Divider,
        BarPart::Switch {
            glyph: &MICROPHONE,
            label: words.microphone,
            state: microphone_state,
            on: microphone,
            disabled: !pre.available.has(Track::Microphone),
        },
        BarPart::Switch {
            glyph: &SPEAKER,
            label: words.system_sound,
            state: state(system_sound),
            on: system_sound,
            disabled: !pre.available.system_sound,
        },
        BarPart::Divider,
        BarPart::Words { text: &words.size },
        words.magnet.part(),
        BarPart::Button { glyph: &CLOSE, side: 12.0, tip: words.close_tip },
    ]
}

/// What a click on `control` of the pre-record bar asks for.
pub(super) fn pre_record_control(control: BarControl, tool: &SnapTool) -> Option<SnapControl> {
    match control.part {
        ALL_KEYS_PART => Some(SnapControl::AllKeys),
        MENU_PART => (control.option <= tool.countdowns().len()).then_some(SnapControl::CountdownChoice(control.option)),
        RECORD_PART => Some(SnapControl::Take),
        COUNTDOWN_PART => Some(SnapControl::Countdown),
        MICROPHONE_PART => Some(SnapControl::Track(Track::Microphone)),
        SYSTEM_SOUND_PART => Some(SnapControl::Track(Track::SystemSound)),
        MAGNET_PART => Some(SnapControl::Magnet),
        CLOSE_PART => Some(SnapControl::Close),
        _ => None,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{COUNTDOWN_PART, PreRecordWords, pre_record_control, pre_record_parts};
    use crate::locale::Catalog;
    use crate::screen_tools::{MicrophoneAccess, PreRecord, SnapKind, SnapMode, SnapOffer, SnapTool, SoundOffer, Track, Tracks};
    use crate::ui::instruments::instrument_bar::BarPart;
    use crate::ui::hexsnap::mode_bar::SnapControl;
    use crate::ui::instruments::bar_menu::MENU_PART;
    use crate::ui::instruments::bar_state::BarControl;

    fn at(part: usize, option: usize) -> BarControl {
        BarControl { part, option }
    }

    #[test]
    fn each_part_of_the_pre_record_bar_asks_for_its_own_thing() {
        let tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0);
        assert_eq!(pre_record_control(at(0, 0), &tool), Some(SnapControl::Take));
        assert_eq!(pre_record_control(at(COUNTDOWN_PART, 0), &tool), Some(SnapControl::Countdown));
        assert_eq!(pre_record_control(at(MENU_PART, 3), &tool), Some(SnapControl::CountdownChoice(3)));
        assert_eq!(pre_record_control(at(MENU_PART, 4), &tool), Some(SnapControl::CountdownChoice(4)), "Other...");
        assert_eq!(pre_record_control(at(MENU_PART, 5), &tool), None, "four countdowns and Other... by default");
        assert_eq!(pre_record_control(at(3, 0), &tool), Some(SnapControl::Track(Track::Microphone)));
        assert_eq!(pre_record_control(at(4, 0), &tool), Some(SnapControl::Track(Track::SystemSound)));
        assert_eq!(pre_record_control(at(7, 0), &tool), Some(SnapControl::Magnet), "between the size and Close");
        assert_eq!(pre_record_control(at(8, 0), &tool), Some(SnapControl::Close));
        assert_eq!(pre_record_control(at(6, 0), &tool), None, "the size takes no click");
    }

    /// Each toggle's state word, whether it is on, and whether it is dim,
    /// with both tracks asked for and the microphone as `microphone`.
    fn switches(microphone: MicrophoneAccess, catalog: &Catalog) -> Vec<(String, bool, bool)> {
        let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0);
        let offer = SoundOffer { microphone, system_sound: true };
        tool.set_pre_record(PreRecord::from_settings(3, Tracks { microphone: true, system_sound: true }, offer));
        let words = PreRecordWords::new(&tool, (640, 480), false, catalog);
        let parts = pre_record_parts(&tool, &words, false);
        parts
            .iter()
            .filter_map(|part| match part {
                BarPart::Switch { state, on, disabled, .. } => Some(((*state).to_owned(), *on, *disabled)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn the_microphone_s_toggle_is_live_when_ready_and_says_why_it_is_dim_when_blocked_or_absent() {
        let english = Catalog::english();
        let on = |word: &str, live: bool| (word.to_owned(), live, !live);
        assert_eq!(switches(MicrophoneAccess::Ready, english), [on("On", true), on("On", true)]);
        assert_eq!(switches(MicrophoneAccess::Blocked, english), [on("Blocked", false), on("On", true)], "the system's sound stays live");
        assert_eq!(switches(MicrophoneAccess::Absent, english), [on("Not found", false), on("On", true)]);
        assert_eq!(switches(MicrophoneAccess::Unknown, english), [on("Off", false), on("On", true)], "not read yet: no claim");
        let french = Catalog::bundled("fr").expect("French is bundled");
        assert_eq!(switches(MicrophoneAccess::Blocked, french)[0].0, "Bloqu\u{e9}");
        assert_eq!(switches(MicrophoneAccess::Absent, french)[0].0, "Introuvable");
    }
}
