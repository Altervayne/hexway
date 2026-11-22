//! The pre-record bar that takes the place of Hexsnap's bar on a held area:
//! Record, the countdown button with its menu (the bar's painted menu, as
//! the Delay menu is), a divider, the Microphone and System sound toggles,
//! the Pointer and Clicks toggles (icons whose tips spell their state), a
//! divider, the area's size, the magnet and Close. Record is dim while the area is
//! too small, and each toggle while its track cannot be recorded, the
//! microphone's saying Windows blocks it or there is none. Its hint is
//! the held area's keys, or what the area is noted for. Where the whole bar
//! does not fit its screen's work area, the toggles leave it from the end
//! (Clicks, Pointer, System sound, then Microphone) for a "..." button whose
//! menu holds them; the rest always stay. What a click on a part asks for
//! is read here, by the part's place on the whole bar.

// -- Crate Imports --
use super::mode_bar::SnapControl;
use crate::locale::Catalog;
use crate::render::RenderContext;
use crate::screen_tools::{MicrophoneAccess, SnapTool, Track};
use crate::ui::copy::{
    RECORD_AREA, RECORD_COUNTDOWN, RECORD_COUNTDOWN_EDIT, RECORD_COUNTDOWN_OFF, RECORD_COUNTDOWN_OTHER, RECORD_MICROPHONE, RECORD_MORE, RECORD_RECORD,
    RECORD_SYSTEM_SOUND, RECORD_TRACK_ABSENT, RECORD_TRACK_BLOCKED, RECORD_TRACK_OFF, RECORD_TRACK_ON, SNAP_DELAY_SECONDS, SNAP_DELAY_SHORT, TIP_CLOSE,
    clicks_tip, pointer_tip,
};
use crate::ui::glyphs::glyph_edit::{CLOSE, MORE};
use crate::ui::glyphs::glyph_instruments::{CLICKS, CLOCK, POINTER, POINTER_HIDDEN};
use crate::ui::glyphs::shell_glyphs::MICROPHONE;
use crate::ui::glyphs::status_glyphs::SPEAKER;
use crate::ui::instruments::bar_menu::{MENU_PART, MenuItem};
use crate::ui::instruments::bar_state::{BarControl, BarState};
use crate::ui::instruments::hint_list::ALL_KEYS_PART;
use crate::ui::instruments::instrument_bar::{BarPart, bar_width};
use crate::ui::instruments::magnet_part::MagnetWords;

/// Each part's place on the whole bar, and the "..." button's past them.
const RECORD_PART: usize = 0;
pub(super) const COUNTDOWN_PART: usize = 1;
const MICROPHONE_PART: usize = 3;
const SYSTEM_SOUND_PART: usize = 4;
const POINTER_PART: usize = 5;
const CLICKS_PART: usize = 6;
const MAGNET_PART: usize = 9;
const CLOSE_PART: usize = 10;
pub(super) const MORE_PART: usize = 11;
/// How many toggles can leave a narrow bar.
const TOGGLES: usize = 4;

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
    pointer_tip: String,
    clicks_tip: String,
    size: String,
    magnet: MagnetWords,
    close_tip: &'a str,
    more: &'a str,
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
            pointer_tip: pointer_tip(tool.pre_record().pointer, catalog),
            clicks_tip: clicks_tip(tool.pre_record().clicks, catalog),
            size: catalog.fill(RECORD_AREA, [&format!("{width} x {height}")]),
            magnet: MagnetWords::new(tool.snapping(), control, catalog),
            close_tip: catalog.text(TIP_CLOSE),
            more: catalog.text(RECORD_MORE),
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
        let named = choices.iter().zip(&self.countdowns).map(|(seconds, label)| MenuItem::words(label, *seconds == chosen));
        named.chain([MenuItem::words(&self.other, false)]).collect()
    }

    /// The "..." menu's items: the `hidden` toggles that left the bar, in its
    /// order, each ticked while on with its glyph, a track dim where it cannot
    /// be recorded, and the pointer and clicks named in their state.
    pub(super) fn more_items(&self, tool: &SnapTool, hidden: usize) -> Vec<MenuItem<'_>> {
        let pre = tool.pre_record();
        let pointer_state = self.pointer_tip.lines().next().unwrap_or_default();
        let clicks_state = self.clicks_tip.lines().next().unwrap_or_default();
        let toggles = [
            MenuItem { label: self.microphone, chosen: pre.tracks.microphone, glyph: Some(&MICROPHONE), dim: !pre.available.has(Track::Microphone) },
            MenuItem { label: self.system_sound, chosen: pre.tracks.system_sound, glyph: Some(&SPEAKER), dim: !pre.available.system_sound },
            MenuItem {
                label: pointer_state,
                chosen: pre.pointer,
                glyph: Some(if pre.pointer { &POINTER } else { &POINTER_HIDDEN }),
                dim: false,
            },
            MenuItem { label: clicks_state, chosen: pre.clicks, glyph: Some(&CLICKS), dim: false },
        ];
        toggles[TOGGLES - hidden.min(TOGGLES)..].to_vec()
    }
}

/// The pre-record bar as `room` DIPs take it: the whole bar where it fits,
/// or else with the fewest toggles, from the end, given up to the "..."
/// button. Returns its parts and how many toggles left it.
pub(super) fn fitted_parts<'w>(
    context: &RenderContext<'_>,
    (tool, words): (&SnapTool, &'w PreRecordWords<'w>),
    (record_off, room): (bool, f32),
) -> (Vec<BarPart<'w>>, usize) {
    let shown = |hidden: usize| {
        let mut parts = pre_record_parts(tool, words, record_off);
        if hidden > 0 {
            let more = BarPart::Toggle { glyph: &MORE, on: tool.more_open(), ring: false, tip: words.more };
            parts.splice(CLICKS_PART + 1 - hidden..=CLICKS_PART, [more]);
        }
        parts
    };
    let hidden = (0..TOGGLES).find(|hidden| bar_width(context, &shown(*hidden)) <= room).unwrap_or(TOGGLES);
    (shown(hidden), hidden)
}

/// The control on the whole bar of `control`, laid on a bar without `hidden`
/// toggles: the "..." button is `MORE_PART`, the parts after it move up.
pub(super) fn whole_control(control: BarControl, hidden: usize) -> BarControl {
    let more = CLICKS_PART + 1 - hidden.min(TOGGLES);
    let part = match control.part {
        part if hidden == 0 || part < more || part > CLOSE_PART + 1 - hidden => part,
        part if part == more => MORE_PART,
        part => part + hidden - 1,
    };
    BarControl { part, ..control }
}

/// Where `control` of the whole bar stands on one without `hidden` toggles:
/// none for a toggle that left it.
pub(super) fn shown_control(control: BarControl, hidden: usize) -> Option<BarControl> {
    let more = CLICKS_PART + 1 - hidden.min(TOGGLES);
    let part = match control.part {
        part if hidden == 0 || part < more || part > MORE_PART => Some(part),
        MORE_PART => Some(more),
        part if part <= CLICKS_PART => None,
        part => Some(part + 1 - hidden),
    }?;
    Some(BarControl { part, ..control })
}

/// Whether the pre-record bar `bar` last laid gave toggles up to its "..."
/// button.
pub fn pre_record_folded(bar: &BarState) -> bool {
    bar.placed.as_ref().is_some_and(|placed| placed.holds(BarControl { part: MORE_PART, option: 0 }))
}

/// The control the "..." menu's item at `option` answers as: the toggle's
/// own on the whole bar.
pub(super) fn more_item_control(option: usize, hidden: usize) -> BarControl {
    BarControl { part: MENU_PART, option: CLICKS_PART + 1 - hidden.min(TOGGLES) + option }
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
        BarPart::Toggle {
            glyph: if pre.pointer { &POINTER } else { &POINTER_HIDDEN },
            on: pre.pointer,
            ring: false,
            tip: &words.pointer_tip,
        },
        BarPart::Toggle { glyph: &CLICKS, on: pre.clicks, ring: false, tip: &words.clicks_tip },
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
        MENU_PART if tool.more_open() => {
            let toggle = (MICROPHONE_PART..=CLICKS_PART).contains(&control.option);
            toggle.then(|| pre_record_control(BarControl { part: control.option, option: 0 }, tool)).flatten()
        }
        MENU_PART => (control.option <= tool.countdowns().len()).then_some(SnapControl::CountdownChoice(control.option)),
        MORE_PART => Some(SnapControl::More),
        RECORD_PART => Some(SnapControl::Take),
        COUNTDOWN_PART => Some(SnapControl::Countdown),
        MICROPHONE_PART => Some(SnapControl::Track(Track::Microphone)),
        SYSTEM_SOUND_PART => Some(SnapControl::Track(Track::SystemSound)),
        POINTER_PART => Some(SnapControl::Pointer),
        CLICKS_PART => Some(SnapControl::Clicks),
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
    use super::{
        COUNTDOWN_PART, MORE_PART, PreRecordWords, more_item_control, pre_record_control, pre_record_parts, shown_control, whole_control,
    };
    use crate::locale::Catalog;
    use crate::screen_tools::{MicrophoneAccess, PreRecord, SnapKind, SnapMode, SnapOffer, SnapTool, SoundOffer, Track, Tracks};
    use crate::ui::glyphs::glyph_instruments::{CLICKS, POINTER, POINTER_HIDDEN};
    use crate::ui::glyphs::status_glyphs::SPEAKER;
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
        assert_eq!(pre_record_control(at(5, 0), &tool), Some(SnapControl::Pointer), "after the system's sound");
        assert_eq!(pre_record_control(at(6, 0), &tool), Some(SnapControl::Clicks));
        assert_eq!(pre_record_control(at(9, 0), &tool), Some(SnapControl::Magnet), "between the size and Close");
        assert_eq!(pre_record_control(at(10, 0), &tool), Some(SnapControl::Close));
        assert_eq!(pre_record_control(at(7, 0), &tool), None, "the divider takes no click");
        assert_eq!(pre_record_control(at(8, 0), &tool), None, "the size takes no click");
    }

    #[test]
    fn the_pointer_and_clicks_toggles_follow_the_system_sound_lit_with_their_state_and_tipped_in_words() {
        let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0);
        let english = Catalog::english();
        for (pointer, clicks) in [(true, false), (false, true)] {
            tool.set_pre_record(PreRecord::default().with_cursor(pointer, clicks));
            let words = PreRecordWords::new(&tool, (640, 480), false, english);
            let parts = pre_record_parts(&tool, &words, false);
            assert_eq!(parts.len(), 11);
            assert!(matches!(parts[4], BarPart::Switch { glyph, .. } if *glyph == SPEAKER));
            let BarPart::Toggle { glyph, on, ring: false, tip } = parts[5] else { panic!("the pointer is a toggle") };
            let shown = if pointer { (&POINTER, "Pointer: shown") } else { (&POINTER_HIDDEN, "Pointer: hidden") };
            assert_eq!((glyph, on, tip.lines().next()), (shown.0, pointer, Some(shown.1)));
            let BarPart::Toggle { glyph, on, ring: false, tip } = parts[6] else { panic!("the clicks are a toggle") };
            let state = if clicks { "Clicks: shown" } else { "Clicks: hidden" };
            assert_eq!((glyph, on, tip.lines().next()), (&CLICKS, clicks, Some(state)), "one glyph, lit or plain");
            assert!(matches!(parts[7], BarPart::Divider));
        }
    }

    #[test]
    fn a_bar_without_toggles_answers_as_the_whole_bar_and_its_more_button_as_more() {
        let tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0);
        // Two toggles gone: Record, countdown, divider, Mic, Sys, "...", divider, size, magnet, Close.
        let whole: Vec<usize> = (0..10).map(|place| whole_control(at(place, 0), 2).part).collect();
        assert_eq!(whole, [0, 1, 2, 3, 4, MORE_PART, 7, 8, 9, 10]);
        assert_eq!(pre_record_control(whole_control(at(5, 0), 2), &tool), Some(SnapControl::More));
        assert_eq!(pre_record_control(whole_control(at(8, 0), 2), &tool), Some(SnapControl::Magnet));
        assert_eq!(whole_control(at(MENU_PART, 1), 2), at(MENU_PART, 1), "a menu's items keep theirs");
        let shown: Vec<_> = [3, 4, 5, 6, 7, 10, MORE_PART].map(|part| shown_control(at(part, 0), 2).map(|control| control.part)).to_vec();
        assert_eq!(shown, [Some(3), Some(4), None, None, Some(6), Some(9), Some(5)], "the toggles gone are not drawn");
        assert_eq!(whole_control(at(5, 0), 0), at(5, 0), "nothing gone, nothing moves");
        assert_eq!(shown_control(at(6, 0), 0), Some(at(6, 0)));
    }

    #[test]
    fn every_shown_place_goes_to_the_whole_bar_and_back_and_each_more_item_is_its_toggle() {
        for hidden in 0..=4 {
            let parts = if hidden == 0 { 11 } else { 12 - hidden };
            for place in (0..parts).chain([MENU_PART, usize::MAX]) {
                let shown = at(place, 1);
                assert_eq!(shown_control(whole_control(shown, hidden), hidden), Some(shown), "{hidden} gone, place {place}");
            }
            for option in 0..hidden {
                let toggle = more_item_control(option, hidden);
                assert_eq!(toggle, at(MENU_PART, 7 - hidden + option), "{hidden} gone, item {option}");
                assert!(shown_control(at(toggle.option, 0), hidden).is_none(), "the item's toggle is off the bar");
            }
        }
    }

    #[test]
    fn the_more_menu_holds_the_toggles_gone_and_an_item_flips_its_toggle_and_the_menu_stays() {
        let mut tool = SnapTool::new(SnapKind::Video, SnapMode::Region, SnapOffer { screens: 1, text: true, video: true }, 0).with_held_area();
        tool.set_pre_record(PreRecord::from_settings(3, Tracks::default(), SoundOffer::UNREAD).with_cursor(true, false));
        tool.toggle_countdown_menu();
        tool.toggle_more_menu();
        assert!(tool.more_open() && !tool.menu_open(), "the \"...\" menu takes the countdown's place");
        let english = Catalog::english();
        let words = PreRecordWords::new(&tool, (640, 480), false, english);
        let items = words.more_items(&tool, 3);
        let labels: Vec<_> = items.iter().map(|item| (item.label, item.chosen, item.dim)).collect();
        assert_eq!(labels, [("System sound", false, false), ("Pointer: shown", true, false), ("Clicks: hidden", false, false)]);
        assert_eq!(items[2].glyph, Some(&CLICKS));
        assert!(words.more_items(&tool, 4)[0].dim, "the microphone is not read yet");
        let clicks = more_item_control(2, 3);
        assert_eq!(pre_record_control(clicks, &tool), Some(SnapControl::Clicks));
        assert_eq!(pre_record_control(more_item_control(0, 3), &tool), Some(SnapControl::Track(Track::SystemSound)));
        assert_eq!(tool.toggle_clicks(), Some(true));
        let words = PreRecordWords::new(&tool, (640, 480), false, english);
        assert_eq!(words.more_items(&tool, 3)[2].label, "Clicks: shown");
        assert!(tool.more_open(), "the menu stays for the next");
        tool.toggle_more_menu();
        assert!(!tool.more_open() && !tool.menu_open());
        assert_eq!(pre_record_control(at(MENU_PART, 2), &tool), Some(SnapControl::CountdownChoice(2)), "closed: the countdown's");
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
