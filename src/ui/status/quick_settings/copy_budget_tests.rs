//! The sound's words in every shipped language, measured with the real fonts:
//! the output row's name and its second line beside the external glyph, the
//! mixer's system sounds and its administrator note across a row, and the
//! volume popup with no output staying a chip, and Quiet mode's and Focus's
//! tiles. English keeps a third more room for a translation still to come.

// -- Crate Imports --
use super::geometry::{Geometry, WIDTH};
use crate::locale::{Catalog, TextKey, offered_languages};
use crate::render::{LogicalRect, RenderDevice, TextStyle};
use crate::ui::copy::{CHIP_NO_OUTPUT, OPENS_SOUND, OUTPUT_UNNAMED, RUNS_AS_ADMINISTRATOR, SYSTEM_SOUNDS, VOLUME_NO_OUTPUT};
use crate::ui::{VolumeChipContent, VolumeChipView};

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;
/// The output row's words: the row's inset, its glyph before them and its
/// external glyph after.
const OUTPUT_WORDS: f32 = WIDTH - 16.0 - 36.0 - 30.0;
/// The widest the volume popup grows with no output: still a chip by the
/// volume, never a banner.
const CHIP_WIDEST: f32 = 120.0;

/// Every shipped catalog, with the growth its words must leave room for.
fn shipped() -> Vec<(&'static Catalog, f32)> {
    offered_languages()
        .map(|tag| (Catalog::bundled(tag).expect("bundled"), if tag == "en" { TRANSLATION_ROOM } else { 1.0 }))
        .collect()
}

#[test]
fn the_sound_words_fit_their_slots_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    let row = LogicalRect {
        left: 0.0,
        top: 0.0,
        right: WIDTH,
        bottom: 48.0,
    };
    let (_, band, level_box) = Geometry::session_parts(row);
    let mixer_words = level_box.right - band.left;
    for (catalog, growth) in shipped() {
        let tag = catalog.tag();
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        let fits = |key: TextKey, style: TextStyle, room: f32| {
            let text = catalog.text(key);
            let width = measure(text, style);
            assert!(width <= room, "{tag} {text:?} needs {width}, has {room}");
        };
        fits(VOLUME_NO_OUTPUT, TextStyle::Body, OUTPUT_WORDS);
        fits(OUTPUT_UNNAMED, TextStyle::Body, OUTPUT_WORDS);
        fits(OPENS_SOUND, TextStyle::Caption, OUTPUT_WORDS);
        fits(SYSTEM_SOUNDS, TextStyle::Caption, mixer_words);
        fits(RUNS_AS_ADMINISTRATOR, TextStyle::Caption, mixer_words);
        let chip = VolumeChipView {
            content: VolumeChipContent::NoOutput,
            capped: false,
            style: crate::config::BarStyle::Premium,
        };
        let plain = |text: &str, style| context.measure_text(text, style).width;
        let width = chip.width(catalog, &plain) * growth;
        assert!(width <= CHIP_WIDEST, "{tag} {:?}: a popup {width} wide", catalog.text(CHIP_NO_OUTPUT));
    }
}

#[test]
fn quiet_mode_and_focus_tiles_say_their_names_and_states_in_every_language() {
    use super::draw_calm::calm_state;
    use crate::ui::copy::{FOCUS, QUIET_MODE};
    use crate::ui::status::QuietShown;
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    // A tile's words start 12 in and end 12 short of its edge.
    let room = super::geometry::TILE_WIDTH - 24.0;
    let states = [
        QuietShown::Off,
        QuietShown::Quiet { until: Some((23, 59)) },
        QuietShown::Quiet { until: None },
        QuietShown::Presenting,
        QuietShown::Focus { minutes_left: 90 },
    ];
    for (catalog, growth) in shipped() {
        let tag = catalog.tag();
        for name in [QUIET_MODE, FOCUS] {
            let width = context.measure_text(catalog.text(name), TextStyle::CaptionStrong).width * growth;
            assert!(width <= room, "{tag} {:?} needs {width}, has {room}", catalog.text(name));
        }
        for state in states {
            let words = calm_state(state, catalog);
            let width = context.measure_text(&words, TextStyle::Caption).width * growth;
            assert!(width <= room, "{tag} {words:?} needs {width}, has {room}");
        }
    }
}
