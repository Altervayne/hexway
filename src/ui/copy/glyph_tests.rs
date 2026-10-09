//! Every character of every shipped catalog draws in Hexway's own fonts, in
//! every style: a language whose text needs a font Hexway does not name is
//! not one that drops in.

// -- Crate Imports --
use crate::locale::{Catalog, offered_languages};
use crate::render::RenderDevice;

#[test]
fn every_catalog_draws_in_hexways_own_fonts() {
    let device = RenderDevice::new().expect("a render device");
    for tag in offered_languages() {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let text: String = catalog.every_character().into_iter().collect();
        let missing = device.text_core().missing_characters(&text);
        assert!(missing.is_empty(), "{tag}: no glyph for {missing:?}");
    }
}
