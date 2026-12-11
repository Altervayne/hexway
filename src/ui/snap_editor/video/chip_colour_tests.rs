//! The timeline's chip colours: a text chip rests on the control surface, a
//! hide of either kind on the hide tint, and a selected chip of any kind on
//! the accent wash.

// -- Crate Imports --
use super::timeline::{ChipBox, ChipKind};
use super::timeline_draw::chip_colours;
use crate::render::LogicalRect;
use crate::render::theme::Palette;
use crate::screen_tools::MarkId;

fn chip(kind: ChipKind, selected: bool) -> ChipBox {
    let bounds = LogicalRect { left: 0.0, top: 0.0, right: 40.0, bottom: 14.0 };
    ChipBox { id: MarkId(0), kind, bounds, selected, text: String::new() }
}

#[test]
fn a_hide_rests_on_the_hide_tint_and_a_text_chip_on_the_control_surface() {
    for palette in [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT] {
        assert_eq!(chip_colours(&palette, &chip(ChipKind::Text, false)).0, palette.surface_control);
        for kind in [ChipKind::Solid, ChipKind::Mosaic] {
            let (fill, _, ink) = chip_colours(&palette, &chip(kind, false));
            assert_eq!((fill, ink), (palette.hide_tint, palette.text_primary), "{kind:?}");
        }
    }
}

#[test]
fn a_selected_chip_is_the_accent_wash_whatever_its_kind() {
    let palette = Palette::CORRIDOR;
    for kind in [ChipKind::Text, ChipKind::Solid, ChipKind::Mosaic] {
        let (fill, outline, _) = chip_colours(&palette, &chip(kind, true));
        assert_eq!((fill, outline), (palette.accent_wash_strong, palette.accent), "{kind:?}");
    }
}
