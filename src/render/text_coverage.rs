//! Which characters the fonts Hexway draws in lack: the tests' check that a
//! language draws in Hexway's own fonts.

// -- Windows Imports --
use windows::Win32::Graphics::DirectWrite::IDWriteFontCollection;

// -- Crate Imports --
use super::text::TextCore;
use super::text_style::TextStyle;

impl TextCore {
    /// The characters of `text` with no glyph in the font a style draws in,
    /// each with its style.
    pub fn missing_characters(&self, text: &str) -> Vec<(TextStyle, char)> {
        let mut collection: Option<IDWriteFontCollection> = None;
        // SAFETY: the out-param is a valid `Option` slot.
        unsafe { self.factory.GetSystemFontCollection(&mut collection, false) }
            .expect("the system fonts");
        let collection = collection.expect("the system fonts");
        let mut missing = Vec::new();
        for style in TextStyle::ALL {
            let format = &self.formats[style.index()];
            let mut index = 0u32;
            let mut exists = windows::core::BOOL::default();
            // SAFETY: a valid format reports its family name into a buffer of
            // the length it gave, its terminator included; the name then
            // finds its family, whose first matching font is the one drawn.
            let font = unsafe {
                let mut name = vec![0u16; format.GetFontFamilyNameLength() as usize + 1];
                format.GetFontFamilyName(&mut name).expect("a family name");
                collection
                    .FindFamilyName(
                        windows::core::PCWSTR(name.as_ptr()),
                        &mut index,
                        &mut exists,
                    )
                    .expect("a family lookup");
                collection.GetFontFamily(index).and_then(|family| {
                    family.GetFirstMatchingFont(
                        format.GetFontWeight(),
                        format.GetFontStretch(),
                        format.GetFontStyle(),
                    )
                })
            }
            .expect("the format's font");
            for character in text.chars() {
                // SAFETY: a valid font answers for one code point.
                let has = unsafe { font.HasCharacter(u32::from(character)) };
                if !has.is_ok_and(|has| has.as_bool()) {
                    missing.push((style, character));
                }
            }
        }
        missing
    }
}
