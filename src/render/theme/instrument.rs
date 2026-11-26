//! The palette the capture instruments draw with: the person's own dark
//! surfaces and dark accent, whatever the mode, since an instrument lies over
//! the screen's own content and not over a Hexway surface. A distinct type, so
//! a live palette cannot be handed to an instrument's drawing.

// -- Std Imports --
use std::ops::Deref;

// -- Crate Imports --
use super::palette::Palette;

/// A palette meant for what lies over a frozen or recorded screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct InstrumentPalette(Palette);

impl InstrumentPalette {
    /// `palette` as the instruments' own; callers hand it the dark-ground
    /// palette of the look.
    pub const fn new(palette: Palette) -> InstrumentPalette {
        InstrumentPalette(palette)
    }
}

impl Deref for InstrumentPalette {
    type Target = Palette;

    fn deref(&self) -> &Palette {
        &self.0
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::InstrumentPalette;
    use crate::render::theme::Palette;

    #[test]
    fn an_instrument_palette_reads_as_the_palette_it_wraps() {
        let wrapped = InstrumentPalette::new(Palette::CORRIDOR);
        assert_eq!(*wrapped, Palette::CORRIDOR);
        assert_eq!(wrapped.accent, Palette::CORRIDOR.accent);
    }
}
