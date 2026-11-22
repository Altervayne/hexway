//! The bar that takes the place of Hexsnap's bar on a still's held area, as
//! the pre-record bar does on a video's: one accent button that takes it,
//! "Capture", or "Read text" in Text, a divider, the area's size, the magnet
//! and Close. It is drawn and placed as the pre-record bar is (`held_bar`), with the
//! same button (`pre_record_bar`). What a click on a part asks for is read
//! here, by the part's place.

// -- Crate Imports --
use super::mode_bar::SnapControl;
use super::pre_record_bar::pre_record_control;
use crate::locale::Catalog;
use crate::render::LogicalRect;
use crate::screen_tools::{SnapKind, SnapMode, SnapTool};
use crate::ui::copy::{HINT_CAPTURE, HINT_READ_TEXT, RECORD_AREA, TIP_CLOSE};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::glyph_instruments::PHOTO;
use crate::ui::instruments::bar_state::BarControl;
use crate::ui::instruments::hint_list::ALL_KEYS_PART;
use crate::ui::instruments::instrument_bar::{BarPart, HEIGHT as BAR_HEIGHT};
use crate::ui::instruments::magnet_part::MagnetWords;

/// Each part's place on the bar.
const TAKE_PART: usize = 0;
const MAGNET_PART: usize = 3;
const CLOSE_PART: usize = 4;

/// How far a handle reaches past its area's edge, and what the hint takes
/// under the plate: its gap and its height.
const HANDLE_REACH: f32 = 6.0;
const HINT_UNDER: f32 = 30.0;

/// Whether two rectangles share any area.
fn meets(first: LogicalRect, second: LogicalRect) -> bool {
    first.left < second.right && second.left < first.right && first.top < second.bottom && second.top < first.bottom
}

/// The room `place_bar` is given for a plate `width` wide, `gap` in from the
/// edge: `work_area` itself puts it at the top, centred; where that would
/// cover `held` (its handles included) and the bottom would not, the strip at
/// the bottom of `work_area` puts it there. Where both would, it stays on
/// top.
pub(super) fn bar_room(work_area: LogicalRect, width: f32, gap: f32, held: Option<LogicalRect>) -> LogicalRect {
    let Some(held) = held else {
        return work_area;
    };
    let avoid = LogicalRect {
        left: held.left - HANDLE_REACH,
        top: held.top - HANDLE_REACH,
        right: held.right + HANDLE_REACH,
        bottom: held.bottom + HANDLE_REACH,
    };
    let left = ((work_area.left + work_area.right - width) / 2.0).round();
    let plate = |top: f32| LogicalRect { left, top, right: left + width, bottom: top + BAR_HEIGHT };
    let bottom = work_area.bottom - gap - BAR_HEIGHT - HINT_UNDER;
    if meets(plate(work_area.top + gap), avoid) && !meets(plate(bottom), avoid) {
        return LogicalRect { top: bottom - gap, ..work_area };
    }
    work_area
}

/// The words the bar shows, worded once a frame.
pub(super) struct HeldPhotoWords<'a> {
    take: &'a str,
    size: String,
    magnet: MagnetWords,
    close_tip: &'a str,
}

impl<'a> HeldPhotoWords<'a> {
    /// The words for the area of `tool`, `width` by `height` pixels, `control`
    /// being whether Ctrl is held.
    pub(super) fn new(tool: &SnapTool, (width, height): (u32, u32), control: bool, catalog: &'a Catalog) -> HeldPhotoWords<'a> {
        let take = if tool.mode() == SnapMode::Text { HINT_READ_TEXT } else { HINT_CAPTURE };
        HeldPhotoWords {
            take: catalog.text(take),
            size: catalog.fill(RECORD_AREA, [&format!("{width} x {height}")]),
            magnet: MagnetWords::new(tool.snapping(), control, catalog),
            close_tip: catalog.text(TIP_CLOSE),
        }
    }
}

/// The bar's parts.
pub(super) fn held_photo_parts<'w>(words: &'w HeldPhotoWords<'w>) -> Vec<BarPart<'w>> {
    vec![
        BarPart::Record { label: words.take, glyph: Some(&PHOTO), disabled: false },
        BarPart::Divider,
        BarPart::Words { text: &words.size },
        words.magnet.part(),
        BarPart::Button { glyph: &CLOSE, side: 12.0, tip: words.close_tip },
    ]
}

/// What a click on `control` of the held area's bar asks for, by the kind of
/// the tool: a video's is the pre-record bar's.
pub(super) fn held_control(control: BarControl, tool: &SnapTool) -> Option<SnapControl> {
    if tool.kind() == SnapKind::Video {
        return pre_record_control(control, tool);
    }
    match control.part {
        ALL_KEYS_PART => Some(SnapControl::AllKeys),
        TAKE_PART => Some(SnapControl::Take),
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
    use super::{HeldPhotoWords, bar_room, held_control, held_photo_parts};
    use crate::locale::Catalog;
    use crate::render::LogicalRect;
    use crate::screen_tools::{SnapKind, SnapMode, SnapOffer, SnapTool};
    use crate::ui::copy::RECORD_RECORD;
    use crate::ui::hexsnap::mode_bar::SnapControl;
    use crate::ui::instruments::bar_menu::MENU_PART;
    use crate::ui::instruments::bar_state::BarControl;
    use crate::ui::instruments::hint_list::ALL_KEYS_PART;
    use crate::ui::instruments::instrument_bar::BarPart;

    fn at(part: usize) -> BarControl {
        BarControl { part, option: 0 }
    }

    fn tool(kind: SnapKind, mode: SnapMode) -> SnapTool {
        SnapTool::new(kind, mode, SnapOffer { screens: 1, text: true, video: true }, 0)
    }

    #[test]
    fn each_part_of_the_held_photo_bar_asks_for_its_own_thing() {
        let tool = tool(SnapKind::Photo, SnapMode::Region);
        assert_eq!(held_control(at(0), &tool), Some(SnapControl::Take));
        assert_eq!(held_control(at(1), &tool), None, "a divider answers nothing");
        assert_eq!(held_control(at(2), &tool), None, "the size takes no click");
        assert_eq!(held_control(at(3), &tool), Some(SnapControl::Magnet), "between the size and Close");
        assert_eq!(held_control(at(4), &tool), Some(SnapControl::Close));
        assert_eq!(held_control(at(ALL_KEYS_PART), &tool), Some(SnapControl::AllKeys));
        assert_eq!(held_control(at(MENU_PART), &tool), None, "no menu, no countdown, no sound");
        assert_eq!(held_control(at(5), &tool), None);
    }

    #[test]
    fn the_bar_sits_at_the_top_unless_the_held_area_is_there_and_the_bottom_is_clear() {
        let work = LogicalRect { left: 0.0, top: 48.0, right: 1280.0, bottom: 720.0 };
        let held = |left: f32, top: f32, right: f32, bottom: f32| Some(LogicalRect { left, top, right, bottom });
        let room = |held| bar_room(work, 300.0, 16.0, held);
        assert_eq!(room(None), work, "nothing held: the top");
        assert_eq!(room(held(400.0, 300.0, 800.0, 500.0)), work, "mid-screen: the top");
        let bottom = room(held(400.0, 48.0, 800.0, 200.0));
        assert_eq!(bottom.top, 720.0 - 16.0 - 44.0 - 30.0 - 16.0, "touching the top: the bottom, the hint inside the screen");
        assert_eq!((bottom.left, bottom.right, bottom.bottom), (0.0, 1280.0, 720.0));
        assert_eq!(room(held(400.0, 48.0, 800.0, 720.0)), work, "full height: both meet, so the top");
        assert_eq!(room(held(400.0, 115.0, 800.0, 300.0)), work, "clear of the plate by more than a handle's reach");
        assert_ne!(room(held(400.0, 112.0, 800.0, 300.0)), work, "a handle above the area still meets the plate");
        assert_eq!(room(held(900.0, 48.0, 1200.0, 200.0)), work, "beside the centred plate: the top");
    }

    #[test]
    fn a_held_video_keeps_the_pre_record_bar_s_controls() {
        let video = tool(SnapKind::Video, SnapMode::Region);
        assert_eq!(held_control(at(0), &video), Some(SnapControl::Take), "Record");
        assert_eq!(held_control(at(1), &video), Some(SnapControl::Countdown));
        assert_eq!(held_control(at(9), &video), Some(SnapControl::Magnet));
        assert_eq!(held_control(at(10), &video), Some(SnapControl::Close));
    }

    /// The button's words and the area's, in `catalog`, for `mode`.
    fn words(mode: SnapMode, catalog: &Catalog) -> (String, String, usize) {
        let tool = tool(SnapKind::Photo, mode);
        let words = HeldPhotoWords::new(&tool, (1920, 1080), false, catalog);
        let parts = held_photo_parts(&words);
        let BarPart::Record { label, glyph, disabled } = parts[0] else {
            panic!("the first part is the button");
        };
        assert!(!disabled, "an area held is always takeable");
        assert!(glyph.is_some(), "a still's button carries a glyph, never the record dot");
        assert!(parts.iter().all(|part| !matches!(part, BarPart::Switch { .. } | BarPart::Menu { .. })), "no sound, no countdown");
        (label.to_owned(), words.size.clone(), parts.len())
    }

    #[test]
    fn the_button_says_capture_or_read_text_and_the_bar_shows_the_area_s_size_in_both_languages() {
        let (english, french) = (Catalog::english(), Catalog::bundled("fr").expect("French is bundled"));
        assert_eq!(words(SnapMode::Region, english), ("Capture".to_owned(), "Area 1920 x 1080".to_owned(), 5));
        assert_eq!(words(SnapMode::Text, english).0, "Read text");
        assert_eq!(words(SnapMode::Region, french).0, "Capturer");
        assert_eq!(words(SnapMode::Text, french).0, "Lire le texte");
        assert_eq!(words(SnapMode::Region, french).1, "Zone 1920 x 1080");
        // No label is longer than the longest the pre-record bar's button
        // carries, which the bar's width was set for.
        let longest = french.text(RECORD_RECORD).chars().count();
        for (catalog, mode) in [(english, SnapMode::Region), (english, SnapMode::Text), (french, SnapMode::Region), (french, SnapMode::Text)] {
            let label = words(mode, catalog).0;
            assert!(label.chars().count() <= longest, "{label}");
        }
    }
}
