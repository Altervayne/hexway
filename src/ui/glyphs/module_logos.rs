//! The module logos: Hexsnap, Hexpick, Hexspan and Hexboard, each Hexway's
//! brackets around a motif of its own, with the corridor bar cut back to its
//! two end tabs. The brackets are the logo's own and draw from its hinted rows; the
//! tabs and the motifs here are vector figures on the logo's canvas, drawn at
//! every size as they are, only scaled.

// -- Crate Imports --
use super::logo::CANVAS;
use crate::config::Module;
use crate::render::theme::LogoInks;
use crate::render::{Color, Glyph, GlyphStep};

use GlyphStep::{Close, Line, Move};

/// A module's logo.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ModuleLogo {
    /// A hexagonal aperture of six blades.
    Hexsnap,
    /// A honeycomb of seven cells, the centre one ringed by alternating petals.
    Hexpick,
    /// A double arrow through the opening.
    Hexspan,
    /// Two hexagons, one in front of the other.
    Hexboard,
}

/// The ink a motif figure takes from the logo's inks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MotifInk {
    Bar,
    Motif,
    PetalNear,
    PetalFar,
}

impl MotifInk {
    /// This ink in `inks`.
    pub(super) fn of(self, inks: &LogoInks) -> Color {
        match self {
            MotifInk::Bar => inks.bar,
            MotifInk::Motif => inks.motif,
            MotifInk::PetalNear => inks.petal_near,
            MotifInk::PetalFar => inks.petal_far,
        }
    }
}

impl ModuleLogo {
    /// The logo `module` wears.
    pub(in crate::ui) fn of(module: Module) -> ModuleLogo {
        match module {
            Module::Hexpick => ModuleLogo::Hexpick,
            Module::Hexsnap => ModuleLogo::Hexsnap,
            Module::Hexspan => ModuleLogo::Hexspan,
            Module::Hexboard => ModuleLogo::Hexboard,
        }
    }

    /// The motif's figures and the ink each takes, drawn in this order.
    pub(super) fn motif(self) -> &'static [(Glyph, MotifInk)] {
        match self {
            ModuleLogo::Hexsnap => &[(HEXSNAP_BLADES, MotifInk::Motif)],
            ModuleLogo::Hexpick => &[
                (HEXPICK_CENTRE, MotifInk::Motif),
                (HEXPICK_NEAR, MotifInk::PetalNear),
                (HEXPICK_FAR, MotifInk::PetalFar),
            ],
            ModuleLogo::Hexspan => &[(HEXSPAN_ARROW, MotifInk::Bar)],
            ModuleLogo::Hexboard => &[(HEXBOARD_BACK, MotifInk::Bar), (HEXBOARD_FRONT, MotifInk::Motif)],
        }
    }
}

/// The bar's two end tabs, left then right, in the bar's ink.
pub(super) const TABS: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
        Move(0.0, 250.0),
        Line(16.015, 222.494),
        Line(80.075, 222.494),
        Line(80.157, 222.494),
        Line(64.276, 250.0),
        Line(80.157, 277.506),
        Line(80.075, 277.506),
        Line(16.015, 277.506),
        Close,
        Move(435.724, 250.0),
        Line(419.843, 222.494),
        Line(419.925, 222.494),
        Line(483.985, 222.494),
        Line(500.0, 250.0),
        Line(483.985, 277.506),
        Line(419.925, 277.506),
        Line(419.843, 277.506),
        Close,
    ],
    parts: &[],
};

/// Hexsnap's six blades, from the left one round below and back over the
/// top.
pub(super) const HEXSNAP_BLADES: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
        Move(94.433, 250.0),
        Line(153.857, 147.074),
        Line(220.0, 185.262),
        Line(97.792, 255.819),
        Close,
        Move(112.799, 281.811),
        Line(178.948, 243.62),
        Line(178.948, 384.725),
        Line(172.216, 384.725),
        Close,
        Move(208.948, 384.725),
        Line(208.948, 308.344),
        Line(331.149, 378.897),
        Line(327.784, 384.725),
        Close,
        Move(280.0, 314.724),
        Line(402.202, 244.171),
        Line(405.567, 250.0),
        Line(346.149, 352.915),
        Close,
        Move(321.052, 256.381),
        Line(321.052, 115.275),
        Line(327.784, 115.275),
        Line(387.202, 218.19),
        Close,
        Move(168.856, 121.095),
        Line(172.216, 115.275),
        Line(291.052, 115.275),
        Line(291.052, 191.656),
        Close,
    ],
    parts: &[],
};

/// Hexpick's centre cell.
pub(super) const HEXPICK_CENTRE: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
        Move(300.465, 250.0),
        Line(275.232, 293.704),
        Line(224.768, 293.704),
        Line(199.535, 250.0),
        Line(224.768, 206.296),
        Line(275.232, 206.296),
        Close,
    ],
    parts: &[],
};

/// Hexpick's near petals: the top, lower left and lower right cells.
pub(super) const HEXPICK_NEAR: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
        Move(300.465, 148.725),
        Line(275.232, 192.429),
        Line(224.768, 192.429),
        Line(199.535, 148.725),
        Line(224.768, 105.021),
        Line(275.232, 105.021),
        Close,
        Move(187.4, 344.122),
        Line(136.935, 344.122),
        Line(111.702, 300.419),
        Line(136.935, 256.715),
        Line(187.4, 256.715),
        Line(212.632, 300.419),
        Close,
        Move(362.888, 257.022),
        Line(388.12, 300.726),
        Line(362.888, 344.43),
        Line(312.423, 344.43),
        Line(287.19, 300.726),
        Line(312.423, 257.022),
        Close,
    ],
    parts: &[],
};

/// Hexpick's far petals: the bottom, upper right and upper left cells.
pub(super) const HEXPICK_FAR: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
        Move(300.465, 351.275),
        Line(275.232, 394.979),
        Line(224.768, 394.979),
        Line(199.535, 351.275),
        Line(224.768, 307.571),
        Line(275.232, 307.571),
        Close,
        Move(363.065, 243.285),
        Line(312.6, 243.285),
        Line(287.368, 199.581),
        Line(312.6, 155.878),
        Line(363.065, 155.878),
        Line(388.298, 199.581),
        Close,
        Move(187.577, 155.57),
        Line(212.81, 199.274),
        Line(187.577, 242.978),
        Line(137.112, 242.978),
        Line(111.88, 199.274),
        Line(137.112, 155.57),
        Close,
    ],
    parts: &[],
};

/// Hexspan's double arrow.
pub(super) const HEXSPAN_ARROW: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
        Move(148.57, 159.223),
        Line(200.845, 159.223),
        Line(164.316, 222.494),
        Line(335.684, 222.494),
        Line(299.155, 159.223),
        Line(351.351, 159.223),
        Line(403.969, 250.0),
        Line(351.43, 340.777),
        Line(299.155, 340.777),
        Line(335.684, 277.506),
        Line(164.316, 277.506),
        Line(200.845, 340.777),
        Line(148.649, 340.777),
        Line(96.031, 250.0),
        Close,
    ],
    parts: &[],
};

/// Hexboard's back hexagon, cut where the front one covers it.
pub(super) const HEXBOARD_BACK: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
        Move(152.633, 283.237),
        Line(113.031, 214.645),
        Line(163.838, 126.645),
        Line(265.451, 126.645),
        Line(290.111, 169.355),
        Line(218.383, 169.355),
        Close,
    ],
    parts: &[],
};

/// Hexboard's front hexagon.
pub(super) const HEXBOARD_FRONT: Glyph = Glyph {
    canvas: CANVAS,
    steps: &[
        Move(386.969, 285.355),
        Line(336.162, 373.355),
        Line(234.549, 373.355),
        Line(183.742, 285.355),
        Line(234.549, 197.355),
        Line(336.162, 197.355),
        Close,
    ],
    parts: &[],
};
