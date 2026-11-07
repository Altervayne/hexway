//! The pre-record bar that takes the place of Hexsnap's bar on a held area:
//! Record, the countdown button with its menu (the bar's painted menu, as
//! the Delay menu is), a divider, the Microphone and System sound toggles,
//! a divider, the area's size and Close. Record is dim while the area is
//! too small, and each toggle while its track cannot be recorded. Its hint is
//! the held area's keys, or what the area is noted for. What a click on a
//! part asks for is read here, by the part's place.

// -- Crate Imports --
use super::mode_bar::SnapControl;
use crate::locale::Catalog;
use crate::screen_tools::{SnapTool, Track};
use crate::ui::copy::{
    RECORD_AREA, RECORD_COUNTDOWN, RECORD_COUNTDOWN_EDIT, RECORD_COUNTDOWN_OFF, RECORD_COUNTDOWN_OTHER, RECORD_MICROPHONE, RECORD_RECORD, RECORD_SYSTEM_SOUND,
    RECORD_TRACK_OFF, RECORD_TRACK_ON, SNAP_DELAY_SECONDS, SNAP_DELAY_SHORT, TIP_CLOSE,
};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::glyph_instruments::CLOCK;
use crate::ui::glyphs::shell_glyphs::MICROPHONE;
use crate::ui::glyphs::status_glyphs::SPEAKER;
use crate::ui::instruments::bar_menu::{MENU_PART, MenuItem};
use crate::ui::instruments::bar_state::BarControl;
use crate::ui::instruments::hint_list::ALL_KEYS_PART;
use crate::ui::instruments::instrument_bar::BarPart;

/// Each part's place on the bar.
const RECORD_PART: usize = 0;
pub(super) const COUNTDOWN_PART: usize = 1;
const MICROPHONE_PART: usize = 3;
const SYSTEM_SOUND_PART: usize = 4;
const CLOSE_PART: usize = 7;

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
    size: String,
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
    pub(super) fn new(tool: &SnapTool, (width, height): (u32, u32), catalog: &'a Catalog) -> PreRecordWords<'a> {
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
            size: catalog.fill(RECORD_AREA, [&format!("{width} x {height}")]),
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
    vec![
        BarPart::Record { label: words.record, disabled: record_off },
        BarPart::Menu { glyph: &CLOCK, label: &words.countdown, open: tool.menu_open() },
        BarPart::Divider,
        BarPart::Switch {
            glyph: &MICROPHONE,
            label: words.microphone,
            state: state(microphone),
            on: microphone,
            disabled: !pre.available.microphone,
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
        BarPart::Button { glyph: &CLOSE, side: 12.0, tip: words.close_tip },
    ]
}

/// What a click on `control` of the pre-record bar asks for.
pub(super) fn pre_record_control(control: BarControl, tool: &SnapTool) -> Option<SnapControl> {
    match control.part {
        ALL_KEYS_PART => Some(SnapControl::AllKeys),
        MENU_PART => (control.option <= tool.countdowns().len()).then_some(SnapControl::CountdownChoice(control.option)),
        RECORD_PART => Some(SnapControl::Record),
        COUNTDOWN_PART => Some(SnapControl::Countdown),
        MICROPHONE_PART => Some(SnapControl::Track(Track::Microphone)),
        SYSTEM_SOUND_PART => Some(SnapControl::Track(Track::SystemSound)),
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
    use crate::screen_tools::{PreRecord, SnapKind, SnapMode, SnapOffer, SnapTool, Track, Tracks};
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
        assert_eq!(pre_record_control(at(0, 0), &tool), Some(SnapControl::Record));
        assert_eq!(pre_record_control(at(COUNTDOWN_PART, 0), &tool), Some(SnapControl::Countdown));
        assert_eq!(pre_record_control(at(MENU_PART, 3), &tool), Some(SnapControl::CountdownChoice(3)));
        assert_eq!(pre_record_control(at(MENU_PART, 4), &tool), Some(SnapControl::CountdownChoice(4)), "Other...");
        assert_eq!(pre_record_control(at(MENU_PART, 5), &tool), None, "four countdowns and Other... by default");
        assert_eq!(pre_record_control(at(3, 0), &tool), Some(SnapControl::Track(Track::Microphone)));
        assert_eq!(pre_record_control(at(4, 0), &tool), Some(SnapControl::Track(Track::SystemSound)));
        assert_eq!(pre_record_control(at(7, 0), &tool), Some(SnapControl::Close));
        assert_eq!(pre_record_control(at(6, 0), &tool), None, "the size takes no click");
    }

    #[test]
    fn each_sound_toggle_is_dim_while_its_track_cannot_be_recorded() {
        let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0);
        let system = Tracks { microphone: false, system_sound: true };
        tool.set_pre_record(PreRecord::from_settings(3, Tracks { microphone: true, system_sound: true }, system));
        let words = PreRecordWords::new(&tool, (640, 480), Catalog::english());
        let parts = pre_record_parts(&tool, &words, false);
        let switches: Vec<(bool, bool)> = parts
            .iter()
            .filter_map(|part| match part {
                BarPart::Switch { on, disabled, .. } => Some((*on, *disabled)),
                _ => None,
            })
            .collect();
        assert_eq!(switches, [(false, true), (true, false)], "the microphone off and dim, the system's sound live");
    }
}
