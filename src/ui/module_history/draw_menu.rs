//! Drawing the context menu above everything else in the window, in the
//! house menu's look: a control-coloured plate with a hairline, items of 32
//! with their glyph and words, the one under the pointer or the keys lit,
//! the ones that cannot be done dimmed, and a hairline between the entry's
//! own acts and Remove from history and Delete file, the last in the
//! critical colour. The plate answers nothing of its own and the rest of the
//! window answers by closing the menu.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::{Drawn, Scene};
use super::menu::{MenuEntry, act_glyph, act_label, entries_of, menu_layout, separator_line};
use crate::config::BarStyle;
use crate::locale::TextKey;
use crate::render::{Error as RenderError, Fill, Glyph, LogicalRect, RenderContext, Shape, TextAlignment, TextStyle};
use crate::ui::controls::{centred_box, control_plate};
use crate::ui::copy::{HISTORY_DELETE_FILE, HISTORY_REMOVE_FROM_HISTORY};
use crate::ui::glyphs::glyph_edit::CLOSE;
use crate::ui::glyphs::glyph_tools::BIN;

/// How far in the glyph sits, its side, and the room between it and the words.
const GLYPH_LEFT: f32 = 10.0;
const GLYPH: f32 = 16.0;
const GLYPH_GAP: f32 = 10.0;
/// The lit plate's inset from the item's box.
const LIT_INSET_X: f32 = 4.0;
const LIT_INSET_Y: f32 = 2.0;

/// The words and the glyph of `entry`.
fn face(entry: MenuEntry) -> (TextKey, Option<&'static Glyph>) {
    match entry {
        MenuEntry::Act(action) => (act_label(action.act), act_glyph(action.act)),
        MenuEntry::Remove => (HISTORY_REMOVE_FROM_HISTORY, Some(&CLOSE)),
        MenuEntry::Delete => (HISTORY_DELETE_FILE, Some(&BIN)),
    }
}

/// Draw the menu when one is open, and put what answers in front of every
/// other control.
pub(super) fn draw_menu(context: &mut RenderContext<'_>, scene: &Scene<'_>, drawn: &mut Drawn) -> Result<(), RenderError> {
    let Some(menu) = scene.state.menu() else {
        return Ok(());
    };
    let Some(item) = scene.state.row(menu.key) else {
        return Ok(());
    };
    let palette = scene.palette;
    let (entries, separated) = entries_of(menu, item);
    let (plate, boxes) = menu_layout(menu.at, entries.len(), separated, scene.size);
    let shape = match scene.style {
        BarStyle::Premium => Shape::RoundedRect { bounds: plate, radius: 8.0 },
        BarStyle::Console => Shape::Rect(plate),
    };
    context.fill_shape(&shape, Fill::Solid(palette.surface_control))?;
    context.outline_shape(&shape, palette.stroke_subtle)?;
    if let Some(first) = separated.and_then(|first| boxes.get(first)) {
        let hairline = if scene.style == BarStyle::Console { palette.stroke_strong } else { palette.stroke_subtle };
        context.fill_rect(separator_line(*first), hairline)?;
    }
    let mut hits = Vec::new();
    for (index, (entry, bounds)) in entries.iter().zip(&boxes).enumerate() {
        let target = WindowTarget::MenuItem(index);
        let enabled = entry.enabled();
        let lit = enabled && (menu.selected == Some(index) || scene.hover == Some(target));
        if lit {
            let inset = LogicalRect {
                left: bounds.left + LIT_INSET_X,
                top: bounds.top + LIT_INSET_Y,
                right: bounds.right - LIT_INSET_X,
                bottom: bounds.bottom - LIT_INSET_Y,
            };
            context.fill_shape(&control_plate(scene.style, inset, 6.0), Fill::Solid(palette.plate_hover))?;
        }
        let ink = match (enabled, entry) {
            (false, _) => palette.text_disabled,
            (true, MenuEntry::Delete) => palette.written.critical,
            (true, _) => palette.text_primary,
        };
        let (words, glyph) = face(*entry);
        let mut text = LogicalRect { left: bounds.left + GLYPH_LEFT, ..*bounds };
        if let Some(glyph) = glyph {
            let place = centred_box(LogicalRect { right: text.left + GLYPH, ..text }, GLYPH);
            context.stroke_glyph(glyph, place, ink, scene.finish())?;
            text.left += GLYPH + GLYPH_GAP;
        }
        context.draw_text(scene.catalog.text(words), TextStyle::Body, text, ink, TextAlignment::Leading)?;
        if enabled {
            hits.push((*bounds, target));
        }
    }
    hits.push((plate, WindowTarget::Menu));
    let whole = LogicalRect { left: 0.0, top: scene.title, right: scene.size.width, bottom: scene.size.height };
    hits.push((whole, WindowTarget::MenuAway));
    drawn.hits.splice(0..0, hits);
    Ok(())
}
