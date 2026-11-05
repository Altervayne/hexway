//! A menu hung under one of the instrument bar's controls, painted inside
//! the overlay with the bar: a raised plate of items, one a line, the chosen
//! one ticked on the accent wash. Its items are controls of the bar, found
//! before anything under them, so the hint plate it covers takes no click.

// -- Crate Imports --
use super::bar_state::{BarControl, BarPlaced};
use crate::config::BarStyle;
use crate::render::theme::Palette;
use crate::render::{
    Error as RenderError, Fill, GlyphFinish, LogicalPoint, LogicalRect, RenderContext, Shadow, Shape, TextAlignment,
    TextStyle,
};
use crate::ui::controls::centred_box;
use crate::ui::glyphs::glyph_edit::CHECK;

/// The part the menu's items answer as: past every part a tool has, before
/// the hint's link.
pub(in crate::ui) const MENU_PART: usize = usize::MAX - 1;

/// The menu's width, its padding, an item's height, its tick and the room
/// round it, and how far under the control's top the menu starts.
const WIDTH: f32 = 176.0;
const PADDING: f32 = 4.0;
const ITEM: f32 = 32.0;
const TICK: f32 = 14.0;
const ITEM_PADDING: f32 = 8.0;
const DROP: f32 = 40.0;

/// One item: its words and whether it is the one chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::ui) struct MenuItem<'a> {
    pub(in crate::ui) label: &'a str,
    pub(in crate::ui) chosen: bool,
}

/// Hang a menu of `count` items under `under`, which the bar placed; the
/// items become controls of the bar, ahead of every other.
pub(in crate::ui) fn place_bar_menu(placed: &mut BarPlaced, under: BarControl, count: usize) {
    let Some(anchor) = placed.controls.iter().find(|(control, _)| *control == under).map(|(_, bounds)| *bounds) else {
        return;
    };
    let top = anchor.top + DROP;
    let menu = LogicalRect { left: anchor.left, top, right: anchor.left + WIDTH, bottom: top + PADDING * 2.0 + ITEM * count as f32 };
    let items = (0..count).map(|option| {
        let item_top = menu.top + PADDING + ITEM * option as f32;
        let bounds = LogicalRect { left: menu.left + PADDING, top: item_top, right: menu.right - PADDING, bottom: item_top + ITEM };
        (BarControl { part: MENU_PART, option }, bounds)
    });
    placed.controls.splice(0..0, items);
    placed.menu = Some(menu);
}

/// Draw the menu where `placed` hung it, `hovered` lit.
pub(in crate::ui) fn draw_bar_menu(
    context: &mut RenderContext<'_>,
    (palette, style): (&Palette, BarStyle),
    placed: &BarPlaced,
    (items, hovered): (&[MenuItem<'_>], Option<BarControl>),
) -> Result<(), RenderError> {
    let Some(menu) = placed.menu else {
        return Ok(());
    };
    let rounded = |bounds: LogicalRect, radius: f32| match style {
        BarStyle::Premium => Shape::RoundedRect { bounds, radius },
        BarStyle::Console => Shape::Rect(bounds),
    };
    let plate = rounded(menu, 8.0);
    context.draw_shadow(&[plate], Shadow { offset: LogicalPoint { x: 0.0, y: 2.0 }, blur: 8.0, color: palette.shadow_key })?;
    context.fill_shape(&plate, Fill::VerticalGradient { top: palette.raised_top, bottom: palette.raised_bottom })?;
    context.outline_shape(&plate, if style == BarStyle::Premium { palette.stroke_subtle } else { palette.stroke_strong })?;
    let finish = if style == BarStyle::Premium { GlyphFinish::Round } else { GlyphFinish::Square };
    let boxes = placed.controls.iter().filter(|(control, _)| control.part == MENU_PART);
    for ((control, bounds), item) in boxes.zip(items) {
        let wash = match (item.chosen, hovered == Some(*control)) {
            (true, _) => Some(palette.accent_wash),
            (false, true) => Some(palette.surface_control),
            (false, false) => None,
        };
        if let Some(wash) = wash {
            context.fill_shape(&rounded(*bounds, 4.0), Fill::Solid(wash))?;
        }
        let tick = LogicalRect { left: bounds.left + ITEM_PADDING, right: bounds.left + ITEM_PADDING + TICK, ..*bounds };
        if item.chosen {
            context.stroke_glyph(&CHECK, centred_box(tick, TICK), palette.text_primary, finish)?;
        }
        let words = LogicalRect { left: tick.right + ITEM_PADDING, right: bounds.right - ITEM_PADDING, ..*bounds };
        context.draw_text(item.label, TextStyle::Body, words, palette.text_primary, TextAlignment::Leading)?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{MENU_PART, place_bar_menu};
    use crate::render::{LogicalPoint, LogicalRect};
    use crate::ui::instruments::bar_state::{BarControl, BarPlaced, BarState};

    #[test]
    fn the_menu_hangs_under_its_control_and_its_items_answer_before_what_lies_under_them() {
        let button = BarControl { part: 3, option: 0 };
        let under = LogicalRect { left: 400.0, top: 22.0, right: 500.0, bottom: 54.0 };
        let mut placed = BarPlaced::with_controls(vec![(button, under)]);
        placed.hint = LogicalRect { left: 300.0, top: 66.0, right: 900.0, bottom: 90.0 };
        let link = BarControl { part: usize::MAX, option: 0 };
        placed.controls.push((link, LogicalRect { left: 400.0, top: 66.0, right: 600.0, bottom: 90.0 }));
        place_bar_menu(&mut placed, button, 4);
        let menu = placed.menu.expect("hung");
        assert_eq!((menu.left, menu.top, menu.bottom), (400.0, 62.0, 62.0 + 8.0 + 128.0));
        assert_eq!(placed.control_at(LogicalPoint { x: 450.0, y: 80.0 }), Some(BarControl { part: MENU_PART, option: 0 }));
        assert_eq!(placed.control_at(LogicalPoint { x: 450.0, y: 170.0 }), Some(BarControl { part: MENU_PART, option: 3 }));
        let bar = BarState { placed: Some(placed), ..BarState::default() };
        assert!(bar.on_bar(LogicalPoint { x: 560.0, y: 180.0 }), "a press on the menu is the bar's");
    }
}
