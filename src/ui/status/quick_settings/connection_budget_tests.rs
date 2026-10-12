//! The network's, the radios' and the power's words in every shipped
//! language, measured with the real fonts: a tile's name and state beside
//! Wi-Fi's split, the strip's question with its button, a refusal on two
//! lines at most, each row to Windows' pages with its "Opens Settings" in
//! full, the network row's verdict beside today's widest rates, the footer's
//! battery, and the run chip's countdown. English keeps a third more room
//! for a translation still to come.

// -- Crate Imports --
use super::geometry::{TILE_SPLIT, TILE_WIDTH, WIDTH};
use crate::locale::{Catalog, TextKey, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::wrap;
use crate::ui::copy::{
    BATTERY_CHARGING, BATTERY_FULL, GUARD_LINE, GUARD_QUESTION, KEEP_OFF, LINK_AIRPLANE, LINK_DO_NOT_DISTURB, LINK_ENERGY_SAVER,
    LINK_NIGHT_LIGHT, LINK_POWER_MODE, NETWORK_ETHERNET, NETWORK_INTERNET, NETWORK_NOT_CONNECTED, NETWORK_NO_INTERNET,
    NETWORK_RATES, NETWORK_SETTINGS, NETWORK_WIFI, OPENS_SETTINGS, POWER_MODE_BALANCED, POWER_MODE_EFFICIENCY,
    POWER_MODE_PERFORMANCE, POWER_SETTINGS, RADIO_BLUETOOTH, RADIO_CONNECTED, RADIO_OFF, RADIO_ON, RADIO_REFUSED,
    RADIO_TURNING_OFF, RADIO_TURNING_ON, RADIO_UNAVAILABLE, RADIO_WIFI, battery_percent, battery_state,
};
use crate::ui::status::BatteryShown;

/// How much longer than the English a translation may run.
const TRANSLATION_ROOM: f32 = 1.3;
/// A tile's words beside Wi-Fi's split: from 12 in to 6 before the split.
const TILE_WORDS: f32 = TILE_WIDTH - 12.0 - TILE_SPLIT - 6.0;
/// The strip and a refusal's room inside it.
const STRIP: f32 = WIDTH - 32.0;
const STRIP_WORDS: f32 = STRIP - 24.0;
/// A row to Windows' pages: its words from 36 in, its note and external
/// glyph in its last 28 and 8 between.
const LINK_ROOM: f32 = WIDTH - 16.0 - 36.0 - 28.0 - 8.0;
/// The network row's second line, and the footer beside the gear.
const NETWORK_LINE: f32 = WIDTH - 16.0 - 36.0 - 8.0;
const FOOTER_ROOM: f32 = 312.0 - 44.0 - 8.0;
/// The widest the run chip's countdown line runs, with its button.
const CHIP_LINE: f32 = 420.0;

/// Every shipped catalog, with the growth its words must leave room for.
fn shipped() -> Vec<(&'static Catalog, f32)> {
    offered_languages()
        .map(|tag| (Catalog::bundled(tag).expect("bundled"), if tag == "en" { TRANSLATION_ROOM } else { 1.0 }))
        .collect()
}

#[test]
fn the_radio_and_power_words_fit_their_slots_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for (catalog, growth) in shipped() {
        let tag = catalog.tag();
        let measure = |text: &str, style| context.measure_text(text, style).width * growth;
        let fits = |key: TextKey, style: TextStyle, room: f32| {
            let text = catalog.text(key);
            let width = measure(text, style);
            assert!(width <= room, "{tag} {text:?} needs {width}, has {room}");
        };
        for name in [RADIO_WIFI, RADIO_BLUETOOTH] {
            fits(name, TextStyle::CaptionStrong, TILE_WORDS);
        }
        let states = [RADIO_ON, RADIO_OFF, RADIO_CONNECTED, NETWORK_NOT_CONNECTED, RADIO_TURNING_ON, RADIO_TURNING_OFF, RADIO_UNAVAILABLE];
        for state in states {
            fits(state, TextStyle::Caption, TILE_WORDS);
        }
        let question = measure(catalog.text(GUARD_QUESTION), TextStyle::Caption);
        let button = measure(catalog.text(KEEP_OFF), TextStyle::Caption) + 16.0;
        assert!(12.0 + question + 8.0 + button + 12.0 <= STRIP, "{tag}: the strip's question and button");
        let plain = |text: &str| context.measure_text(text, TextStyle::Caption).width * growth;
        let refusal = wrap(&plain, catalog.text(RADIO_REFUSED), STRIP_WORDS);
        assert!(refusal.len() <= 2, "{tag}: a refusal on {} lines", refusal.len());
        let note = measure(catalog.text(OPENS_SETTINGS), TextStyle::Caption);
        for label in [LINK_AIRPLANE, LINK_DO_NOT_DISTURB, LINK_NIGHT_LIGHT, LINK_ENERGY_SAVER, LINK_POWER_MODE] {
            let width = measure(catalog.text(label), TextStyle::Body) + note;
            assert!(width <= LINK_ROOM, "{tag} {:?}: {width} of {LINK_ROOM}", catalog.text(label));
        }
        for value in [RADIO_ON, RADIO_OFF, POWER_MODE_EFFICIENCY, POWER_MODE_BALANCED, POWER_MODE_PERFORMANCE] {
            let width = measure(catalog.text(value), TextStyle::Caption) + note;
            assert!(width <= LINK_ROOM, "{tag} {:?}: {width} of {LINK_ROOM}", catalog.text(value));
        }
        for kind in [NETWORK_WIFI, NETWORK_ETHERNET, NETWORK_NOT_CONNECTED] {
            fits(kind, TextStyle::Body, NETWORK_LINE);
        }
        let rates = measure(&catalog.fill(NETWORK_RATES, ["999K", "999K"]), TextStyle::Caption);
        for verdict in [NETWORK_INTERNET, NETWORK_NO_INTERNET, NETWORK_NOT_CONNECTED] {
            let width = measure(catalog.text(verdict), TextStyle::Caption) + 12.0 + rates;
            assert!(width <= NETWORK_LINE, "{tag} {:?} beside the rates: {width}", catalog.text(verdict));
        }
        let longest = BatteryShown { percent: Some(100), charging: false, full: false, minutes_left: Some(23 * 60 + 59) };
        let percent = measure(&battery_percent(&longest, catalog), TextStyle::BarValue);
        for key in [BATTERY_CHARGING, BATTERY_FULL] {
            assert!(percent + 8.0 + measure(catalog.text(key), TextStyle::Caption) <= FOOTER_ROOM, "{tag} {key:?}");
        }
        let left = battery_state(&longest, catalog).expect("a time left");
        assert!(percent + 8.0 + measure(&left, TextStyle::Caption) <= FOOTER_ROOM, "{tag} {left:?}");
        let line = catalog.fill(GUARD_LINE, ["15"]);
        assert!(measure(&line, TextStyle::Caption) + button + 64.0 <= CHIP_LINE, "{tag} {line:?}");
        for entry in [NETWORK_SETTINGS, POWER_SETTINGS] {
            fits(entry, TextStyle::Body, 336.0 - 48.0);
        }
    }
}
