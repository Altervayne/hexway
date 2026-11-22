//! Hexsnap's instrument bar: the Photo and Video toggle first, a divider,
//! the modes of that kind, then in Photo a divider and the Delay button with
//! its menu, the magnet and loupe toggles, a divider and Close. Text shows dim while
//! recognition cannot take it. Where the screen leaves the bar too little
//! room, the modes not chosen give up their words and keep their glyphs.
//! What a click on a part asks for is read here, by the part's place, which
//! the kind decides; on a held area the held bar's (`held_photo_bar`, and a
//! video's pre-record bar in `pre_record_bar`).

// -- Crate Imports --
use super::held_photo_bar::held_control;
use crate::locale::Catalog;
use crate::render::{Glyph, RenderContext};
use crate::screen_tools::{DELAYS, SnapKind, SnapMode, SnapTool, Track};
use crate::shortcuts::{Combo, key_by_id};
use crate::ui::copy::{
    SNAP_ALL_SCREENS, SNAP_DELAY, SNAP_DELAY_SECONDS, SNAP_DELAY_SHORT, SNAP_NO_DELAY, SNAP_PHOTO, SNAP_REGION, SNAP_SCREEN,
    SNAP_TEXT, SNAP_VIDEO, SNAP_WINDOW, SPAN_LOUPE_TIP, TIP_CLOSE,
};
use crate::ui::glyphs::glyph_edit::{CLOSE, LETTERS};
use crate::ui::glyphs::glyph_instruments::{ALL_SCREENS, CLOCK, PHOTO, REGION, VIDEO};
use crate::ui::glyphs::glyph_set::{DESKTOP, SEARCH};
use crate::ui::glyphs::glyph_settings::WINDOW;
use crate::ui::instruments::bar_menu::{MENU_PART, MenuItem};
use crate::ui::instruments::bar_state::BarControl;
use crate::ui::instruments::hint_list::ALL_KEYS_PART;
use crate::ui::instruments::instrument_bar::{BarPart, bar_width};
use crate::ui::instruments::magnet_part::MagnetWords;

/// What a click on Hexsnap's bar asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapControl {
    Kind(SnapKind),
    Mode(SnapMode),
    /// The Delay button: its menu opens or closes.
    Delay,
    /// A delay chosen from the menu, in seconds.
    DelayChoice(u8),
    Loupe,
    /// The magnet: snapping off, or on again, and remembered.
    Magnet,
    Close,
    /// The hint's link to the list of every shortcut.
    AllKeys,
    /// The held area's main button: Record, Capture or Read text.
    Take,
    /// The countdown button: its menu opens or closes.
    Countdown,
    /// A countdown chosen from the menu, by its place in it.
    CountdownChoice(usize),
    /// A sound toggle.
    Track(Track),
    /// The pointer toggle: the pointer in the video or not, and remembered.
    Pointer,
    /// The clicks toggle: a ring at each click in the video or not, and
    /// remembered.
    Clicks,
    /// The "..." button of a bar too narrow for its toggles: their menu
    /// opens or closes.
    More,
}

/// The kinds, in the toggle's order.
const KINDS: [SnapKind; 2] = [SnapKind::Photo, SnapKind::Video];

/// The modes' place on the bar, whatever the kind.
pub(super) const MODES_PART: usize = 2;

/// Where each part sits on the bar of a kind: the toggle, the modes, the
/// Delay button (Photo only), the magnet, the loupe and Close.
struct Places {
    toggle: usize,
    modes: usize,
    delay: Option<usize>,
    magnet: usize,
    loupe: usize,
    close: usize,
}

fn places(kind: SnapKind) -> Places {
    match kind {
        SnapKind::Photo => Places { toggle: 0, modes: 2, delay: Some(4), magnet: 5, loupe: 6, close: 8 },
        SnapKind::Video => Places { toggle: 0, modes: 2, delay: None, magnet: 3, loupe: 4, close: 6 },
    }
}

/// What a click on `control` of the bar asks for, with the tool as it stands.
pub fn snap_control(control: BarControl, tool: &SnapTool) -> Option<SnapControl> {
    if tool.held() {
        return held_control(control, tool);
    }
    let places = places(tool.kind());
    match control.part {
        ALL_KEYS_PART => Some(SnapControl::AllKeys),
        MENU_PART => DELAYS.get(control.option).map(|seconds| SnapControl::DelayChoice(*seconds)),
        part if part == places.toggle => KINDS.get(control.option).map(|kind| SnapControl::Kind(*kind)),
        part if part == places.modes => tool.modes().get(control.option).map(|mode| SnapControl::Mode(*mode)),
        part if Some(part) == places.delay => Some(SnapControl::Delay),
        part if part == places.magnet => Some(SnapControl::Magnet),
        part if part == places.loupe => Some(SnapControl::Loupe),
        part if part == places.close => Some(SnapControl::Close),
        _ => None,
    }
}

/// The key of the bar's `control`, from the shortcut tables; `None` for a
/// control with no key.
pub fn snap_shortcut(control: BarControl, tool: &SnapTool) -> Option<Combo> {
    let (id, place) = match snap_control(control, tool)? {
        SnapControl::Kind(_) => ("snap.kind", 0),
        SnapControl::Mode(mode) => ("snap.mode", tool.modes().iter().position(|each| *each == mode)?),
        SnapControl::Loupe => ("snap.loupe", 0),
        SnapControl::Magnet => ("snap.snap", 0),
        SnapControl::Close => ("snap.cancel", 0),
        SnapControl::Take => ("snap.capture", 0),
        SnapControl::Delay
        | SnapControl::DelayChoice(_)
        | SnapControl::AllKeys
        | SnapControl::Countdown
        | SnapControl::CountdownChoice(_)
        | SnapControl::Track(_)
        | SnapControl::Pointer
        | SnapControl::Clicks
        | SnapControl::More => return None,
    };
    key_by_id(id)?.keys.get(place).copied()
}

/// The words the bar shows, worded once a frame.
pub(super) struct BarWords<'a> {
    kinds: [(Option<&'static Glyph>, &'a str); 2],
    modes: Vec<(Option<&'static Glyph>, &'a str)>,
    delay: String,
    loupe_tip: &'a str,
    magnet: MagnetWords,
    close_tip: &'a str,
    pub(super) delays: Vec<String>,
}

impl<'a> BarWords<'a> {
    /// The words for `tool`, `control` being whether Ctrl is held.
    pub(super) fn new(tool: &SnapTool, control: bool, catalog: &'a Catalog) -> BarWords<'a> {
        let mode = |mode: SnapMode| -> (Option<&'static Glyph>, &'a str) {
            match mode {
                SnapMode::Region => (Some(&REGION), catalog.text(SNAP_REGION)),
                SnapMode::Window => (Some(&WINDOW), catalog.text(SNAP_WINDOW)),
                SnapMode::Screen => (Some(&DESKTOP), catalog.text(SNAP_SCREEN)),
                SnapMode::AllScreens => (Some(&ALL_SCREENS), catalog.text(SNAP_ALL_SCREENS)),
                SnapMode::Text => (Some(&LETTERS), catalog.text(SNAP_TEXT)),
            }
        };
        let delay = match tool.delay() {
            0 => catalog.text(SNAP_DELAY).to_owned(),
            seconds => catalog.fill(SNAP_DELAY_SHORT, [&seconds.to_string()]),
        };
        let delays = DELAYS
            .iter()
            .map(|seconds| match seconds {
                0 => catalog.text(SNAP_NO_DELAY).to_owned(),
                seconds => catalog.fill(SNAP_DELAY_SECONDS, [&seconds.to_string()]),
            })
            .collect();
        BarWords {
            kinds: [(Some(&PHOTO), catalog.text(SNAP_PHOTO)), (Some(&VIDEO), catalog.text(SNAP_VIDEO))],
            modes: tool.modes().into_iter().map(mode).collect(),
            delay,
            loupe_tip: catalog.text(SPAN_LOUPE_TIP),
            magnet: MagnetWords::new(tool.snapping(), control, catalog),
            close_tip: catalog.text(TIP_CLOSE),
            delays,
        }
    }

    /// The words of the mode at `place` on the bar, for its tip while the bar
    /// shows only its glyph.
    pub(super) fn mode_label(&self, place: usize) -> &str {
        self.modes.get(place).map_or("", |(_, label)| label)
    }

    /// The menu's items, the chosen delay ticked.
    pub(super) fn menu_items(&self, tool: &SnapTool) -> Vec<MenuItem<'_>> {
        let chosen = |seconds: u8| seconds == tool.delay();
        DELAYS.iter().zip(&self.delays).map(|(seconds, label)| MenuItem::words(label, chosen(*seconds))).collect()
    }
}

/// The bar's parts for `tool`, the loupe `on` or off, in `room` DIPs wide at
/// most: the unchosen modes' words go when the whole bar does not fit.
pub(super) fn bar_parts<'w>(
    context: &RenderContext<'_>,
    (tool, words, modes): (&SnapTool, &'w BarWords<'w>, &'w mut Vec<(Option<&'static Glyph>, &'w str)>),
    (on, room): (bool, f32),
) -> Vec<BarPart<'w>> {
    let chosen_mode = tool.modes().iter().position(|mode| *mode == tool.mode()).unwrap_or(0);
    let chosen_kind = KINDS.iter().position(|kind| *kind == tool.kind()).unwrap_or(0);
    let text = tool.modes().iter().position(|mode| *mode == SnapMode::Text).filter(|_| !tool.can_choose(SnapMode::Text));
    let video = KINDS.iter().position(|kind| *kind == SnapKind::Video).filter(|_| !tool.can_take(SnapKind::Video));
    *modes = words.modes.clone();
    let assemble = |modes: &'w [(Option<&'static Glyph>, &'w str)]| {
        let mut parts = vec![
            BarPart::Choice { options: &words.kinds, chosen: chosen_kind, small: false, disabled: video },
            BarPart::Divider,
            BarPart::Choice { options: modes, chosen: chosen_mode, small: false, disabled: text },
        ];
        if tool.kind() == SnapKind::Photo {
            parts.push(BarPart::Divider);
            parts.push(BarPart::Menu { glyph: &CLOCK, label: &words.delay, open: tool.menu_open() });
        }
        parts.push(words.magnet.part());
        parts.push(BarPart::Toggle { glyph: &SEARCH, on, ring: false, tip: words.loupe_tip });
        parts.push(BarPart::Divider);
        parts.push(BarPart::Button { glyph: &CLOSE, side: 12.0, tip: words.close_tip });
        parts
    };
    let full = assemble(&words.modes);
    if bar_width(context, &full) <= room {
        return full;
    }
    for (index, option) in modes.iter_mut().enumerate() {
        if index != chosen_mode {
            option.1 = "";
        }
    }
    let compact: &'w [(Option<&'static Glyph>, &'w str)] = modes;
    assemble(compact)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SnapControl, snap_control, snap_shortcut};
    use crate::screen_tools::{SnapKind, SnapMode, SnapOffer, SnapTool};
    use crate::shortcuts::{Combo, KeyRef};
    use crate::ui::instruments::bar_menu::MENU_PART;
    use crate::ui::instruments::bar_state::BarControl;
    use crate::ui::instruments::hint_list::ALL_KEYS_PART;

    fn at(part: usize, option: usize) -> BarControl {
        BarControl { part, option }
    }

    fn tool(kind: SnapKind, screens: usize) -> SnapTool {
        SnapTool::new(kind, SnapMode::Region, SnapOffer { screens, text: true, video: true }, 0)
    }

    #[test]
    fn each_part_of_the_photo_bar_asks_for_its_own_thing() {
        let tool = tool(SnapKind::Photo, 2);
        assert_eq!(snap_control(at(0, 1), &tool), Some(SnapControl::Kind(SnapKind::Video)));
        assert_eq!(snap_control(at(2, 3), &tool), Some(SnapControl::Mode(SnapMode::AllScreens)));
        assert_eq!(snap_control(at(4, 0), &tool), Some(SnapControl::Delay));
        assert_eq!(snap_control(at(MENU_PART, 2), &tool), Some(SnapControl::DelayChoice(5)));
        assert_eq!(snap_control(at(5, 0), &tool), Some(SnapControl::Magnet), "right after Delay");
        assert_eq!(snap_control(at(6, 0), &tool), Some(SnapControl::Loupe));
        assert_eq!(snap_control(at(8, 0), &tool), Some(SnapControl::Close));
        assert_eq!(snap_control(at(ALL_KEYS_PART, 0), &tool), Some(SnapControl::AllKeys));
        assert_eq!(snap_control(at(1, 0), &tool), None, "a divider answers nothing");
        assert_eq!(snap_control(at(7, 0), &tool), None, "nor the divider before Close");
    }

    #[test]
    fn the_video_bar_has_no_delay_and_its_parts_move_up() {
        let tool = tool(SnapKind::Video, 2);
        assert_eq!(snap_control(at(2, 3), &tool), None, "three modes in Video");
        assert_eq!(snap_control(at(3, 0), &tool), Some(SnapControl::Magnet), "right after the modes");
        assert_eq!(snap_control(at(4, 0), &tool), Some(SnapControl::Loupe));
        assert_eq!(snap_control(at(6, 0), &tool), Some(SnapControl::Close));
        assert_eq!(snap_control(at(5, 0), &tool), None);
    }

    #[test]
    fn the_bar_s_controls_have_the_keys_the_tables_give_them() {
        let tool = tool(SnapKind::Photo, 1);
        assert_eq!(snap_shortcut(at(0, 0), &tool), Some(Combo::bare(KeyRef::Letter(b'V'))));
        assert_eq!(snap_shortcut(at(2, 3), &tool), Some(Combo::by_place(KeyRef::Digit(4))), "Text is fourth on one screen");
        assert_eq!(snap_shortcut(at(5, 0), &tool), Some(Combo::bare(KeyRef::Letter(b'S'))), "the magnet");
        assert_eq!(snap_shortcut(at(6, 0), &tool), Some(Combo::bare(KeyRef::Letter(b'L'))));
        assert_eq!(snap_shortcut(at(8, 0), &tool), Some(Combo::bare(KeyRef::Escape)));
        assert_eq!(snap_shortcut(at(4, 0), &tool), None, "the Delay button has no key");
    }
}
