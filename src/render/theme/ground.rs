//! The ground a palette is drawn on: dark surfaces under light text, or light
//! surfaces under dark text. The ground picks the default surfaces, the seed
//! ranges, the direction every contrast search runs in and the accent as
//! drawn; the guards' minimums are the same on both.

// -- Crate Imports --
use super::palette::Palette;

// ##########
// # Ground #
// ##########

/// Which way a palette's surfaces and text sit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Dark,
    Light,
}

impl Ground {
    #[cfg(test)]
    pub const ALL: [Ground; 2] = [Ground::Dark, Ground::Light];

    /// The ground a palette is drawn on, read from its base surface.
    pub fn of(palette: &Palette) -> Ground {
        if palette.is_light() { Ground::Light } else { Ground::Dark }
    }

    /// The palette every choice on this ground starts from.
    pub(super) fn base(self) -> Palette {
        match self {
            Ground::Dark => Palette::CORRIDOR,
            Ground::Light => Palette::CORRIDOR_LIGHT,
        }
    }
}
