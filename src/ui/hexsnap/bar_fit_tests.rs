//! Hexsnap's bars with the magnet on each, in both languages and with Ctrl up
//! and down, against the narrowest work area each is laid in: the drawing
//! bar gives up its modes' words to fit, the capture bar is short, and the
//! pre-record bar, which carries the most, gives its toggles up to its "..."
//! menu, from the end, on the work areas a screen of 1920 pixels leaves it at
//! 200 percent and a little narrower in English, and keeps them all at 1280.

// -- Crate Imports --
use super::held_photo_bar::{HeldPhotoWords, held_photo_parts};
use super::mode_bar::{BarWords, bar_parts};
use super::pre_record_bar::{PreRecordWords, fitted_parts};
use crate::locale::Catalog;
use crate::render::{Glyph, RenderDevice};
use crate::screen_tools::{SnapKind, SnapMode, SnapOffer, SnapTool};
use crate::ui::glyphs::glyph_edit::{CLOSE, MORE};
use crate::ui::glyphs::glyph_instruments::{CLICKS, MAGNET, POINTER};
use crate::ui::glyphs::shell_glyphs::MICROPHONE;
use crate::ui::glyphs::status_glyphs::SPEAKER;
use crate::ui::instruments::instrument_bar::{BarPart, bar_width};

/// The room a bar keeps either side of it, in DIPs.
const MARGIN: f32 = 16.0;
/// The widest area a held bar names.
const LARGEST_AREA: (u32, u32) = (3840, 2160);

/// The narrowest work area, in DIPs, a bar is laid in: the hint list's own
/// narrowest for the bars that adapt or are short, 800 for the pre-record
/// bar in English and 960 in French, where its words are longest.
fn narrowest_work_area(name: &str, tag: &str) -> f32 {
    match (name, tag) {
        ("pre-record bar", "fr") => 960.0,
        ("pre-record bar", _) => 800.0,
        _ => 760.0,
    }
}

fn tool(kind: SnapKind) -> SnapTool {
    SnapTool::new(kind, SnapMode::Region, SnapOffer { screens: 2, text: true, video: true }, 0)
}

/// How many magnets a bar carries.
fn magnets(parts: &[BarPart<'_>]) -> usize {
    parts.iter().filter(|part| matches!(part, BarPart::Toggle { glyph, .. } if **glyph == MAGNET)).count()
}

/// Every bar of `catalog` laid for the work area its name gets, as
/// `(name, width, room, magnets)`.
fn bars(catalog: &Catalog, control: bool) -> Vec<(&'static str, f32, f32, usize)> {
    let device = RenderDevice::new().expect("a render device");
    let mut found = Vec::new();
    let room_of = |name: &str| narrowest_work_area(name, catalog.tag()) - MARGIN * 2.0;
    let drawn = device.draw_pixels(8, 96, |context| {
        for (name, kind) in [("drawing bar, Photo", SnapKind::Photo), ("drawing bar, Video", SnapKind::Video)] {
            let (tool, mut modes) = (tool(kind), Vec::new());
            let words = BarWords::new(&tool, control, catalog);
            let parts = bar_parts(context, (&tool, &words, &mut modes), (false, room_of(name)));
            found.push((name, bar_width(context, &parts), room_of(name), magnets(&parts)));
        }
        let still = tool(SnapKind::Photo);
        let words = HeldPhotoWords::new(&still, LARGEST_AREA, control, catalog);
        let parts = held_photo_parts(&words);
        found.push(("capture bar", bar_width(context, &parts), room_of("capture bar"), magnets(&parts)));
        let video = tool(SnapKind::Video);
        let words = PreRecordWords::new(&video, LARGEST_AREA, control, catalog);
        let (parts, _) = fitted_parts(context, (&video, &words), (false, room_of("pre-record bar")));
        found.push(("pre-record bar", bar_width(context, &parts), room_of("pre-record bar"), magnets(&parts)));
        Ok(())
    });
    drawn.expect("drawn");
    found
}

/// The pre-record bar of `catalog` on a work area `wide` DIPs across, Ctrl as
/// `control`: how many toggles left it, its width, and the room it had.
fn fitted(catalog: &Catalog, wide: f32, control: bool) -> (usize, f32, f32, Vec<&'static Glyph>) {
    let device = RenderDevice::new().expect("a render device");
    let (room, mut found) = (wide - MARGIN * 2.0, (0, 0.0, Vec::new()));
    let drawn = device.draw_pixels(8, 96, |context| {
        let video = tool(SnapKind::Video);
        let words = PreRecordWords::new(&video, LARGEST_AREA, control, catalog);
        let (parts, hidden) = fitted_parts(context, (&video, &words), (false, room));
        let glyphs = parts.iter().filter_map(|part| match part {
            BarPart::Toggle { glyph, .. } | BarPart::Switch { glyph, .. } | BarPart::Button { glyph, .. } => Some(*glyph),
            _ => None,
        });
        found = (hidden, bar_width(context, &parts), glyphs.collect());
        Ok(())
    });
    drawn.expect("drawn");
    (found.0, found.1, room, found.2)
}

#[test]
fn the_pre_record_bar_gives_its_toggles_up_from_the_end_where_its_screen_is_narrow_and_keeps_them_all_at_1280() {
    let english = Catalog::english();
    let french = Catalog::bundled("fr").expect("French is bundled");
    let cases = [(english, 800.0, 3), (english, 960.0, 0), (english, 1280.0, 0), (french, 800.0, 3), (french, 960.0, 3), (french, 1280.0, 0)];
    let mut laid = Vec::new();
    for (catalog, wide, _) in cases {
        laid.push((catalog.tag().to_owned(), wide, fitted(catalog, wide, false), fitted(catalog, wide, true)));
    }
    let hidden: Vec<_> = laid.iter().map(|(tag, wide, up, down)| (tag.as_str(), *wide, up.0, down.0)).collect();
    let widths: Vec<_> = laid.iter().map(|(tag, wide, up, down)| format!("{tag} {wide}: {} / {} in {}", up.1, down.1, up.2)).collect();
    let expected: Vec<_> = cases.iter().map(|(catalog, wide, gone)| (catalog.tag(), *wide, *gone, *gone)).collect();
    assert_eq!(hidden, expected, "toggles gone with Ctrl up and down; widths {widths:?}");
    for (catalog, wide, _) in cases {
        for control in [false, true] {
            let (hidden, width, room, glyphs) = fitted(catalog, wide, control);
            let context = format!("{}, {wide}, Ctrl {control}: {width} DIPs in {room}", catalog.tag());
            assert!(width <= room, "{context}");
            let toggles = [&MICROPHONE, &SPEAKER, &POINTER, &CLICKS];
            let kept: Vec<_> = toggles.iter().filter(|glyph| glyphs.contains(*glyph)).copied().collect();
            assert_eq!(kept, toggles[..4 - hidden].to_vec(), "{context}: the last toggles leave first");
            assert_eq!(glyphs.contains(&&MORE), hidden > 0, "{context}: \"...\" only where a toggle left");
            assert!(glyphs.contains(&&MAGNET) && glyphs.contains(&&CLOSE), "{context}: the magnet and Close stay");
        }
    }
}

#[test]
fn every_bar_carries_one_magnet_and_stands_inside_its_narrowest_work_area_in_both_languages() {
    for catalog in [Catalog::english(), Catalog::bundled("fr").expect("French is bundled")] {
        for control in [false, true] {
            for (name, width, room, magnets) in bars(catalog, control) {
                let context = format!("{name}, {}, Ctrl {control}", catalog.tag());
                assert_eq!(magnets, 1, "{context}: one magnet");
                assert!(width <= room, "{context}: {width} DIPs wide, over the {room} its work area leaves");
            }
        }
    }
}
