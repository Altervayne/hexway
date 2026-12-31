//! The lines a popped-out bar says by itself, in every shipped language,
//! measured with the real fonts: each fits a chip whole, with a long hotkey,
//! so none is ever cut short.

// -- Crate Imports --
use super::notice_chip::LINE_ROOM;
use crate::locale::{Catalog, offered_languages};
use crate::render::{RenderDevice, TextStyle};
use crate::ui::controls::CHIP_WIDEST;
use crate::ui::settings_copy as copy;

/// A long hotkey, as a chord is written.
const LONG_CHORD: &str = "Ctrl+Shift+Alt+Space";

#[test]
fn the_pop_out_lines_fit_a_chip_whole_in_every_language() {
    let device = RenderDevice::new().expect("a render device");
    let context = device.text_core().measure_context();
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let lines = [
            catalog.fill(copy::POP_OUT_LINE_HOTKEY, [LONG_CHORD]),
            catalog.text(copy::POP_OUT_LINE).to_owned(),
        ];
        for line in lines {
            let width = context.measure_text(&line, TextStyle::Caption).width.ceil() + LINE_ROOM;
            assert!(width <= CHIP_WIDEST, "{tag} {line:?}: {width}");
        }
    }
}
