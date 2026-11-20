//! Hexsnap's bars with the magnet on each, in both languages and with Ctrl up
//! and down, against the narrowest work area each is laid in: the drawing
//! bar gives up its modes' words to fit, the capture bar is short, and the
//! pre-record bar, which carries the most, keeps to the work areas a screen
//! of 1920 pixels leaves it at 200 percent and a little narrower in English.

// -- Crate Imports --
use super::held_photo_bar::{HeldPhotoWords, held_photo_parts};
use super::mode_bar::{BarWords, bar_parts};
use super::pre_record_bar::{PreRecordWords, pre_record_parts};
use crate::locale::Catalog;
use crate::render::RenderDevice;
use crate::screen_tools::{SnapKind, SnapMode, SnapOffer, SnapTool};
use crate::ui::glyphs::glyph_instruments::MAGNET;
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
        let parts = pre_record_parts(&video, &words, false);
        found.push(("pre-record bar", bar_width(context, &parts), room_of("pre-record bar"), magnets(&parts)));
        Ok(())
    });
    drawn.expect("drawn");
    found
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
