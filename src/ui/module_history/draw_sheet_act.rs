//! Drawing one button of the detail sheet: the lead button in the accent
//! (Open, or Copy when there is no file) or one of the pair under it (Copy and
//! Show in folder). A button says its glyph and its words centred, the glyph
//! left out of words that would not fit beside it, and once the application
//! tells how a copy went the button says "Copied" or "Not copied".

// -- Crate Imports --
use super::WindowTarget;
use super::draw::Scene;
use super::menu::{act_glyph, act_label};
use crate::render::{Error as RenderError, LogicalRect, RenderContext, TextAlignment, TextStyle};
use crate::ui::controls::{ButtonKind, ButtonState, centred_box, draw_button};
use crate::ui::copy::{HISTORY_COPIED, HISTORY_NOT_COPIED};
use crate::ui::glyphs::glyph_edit::CHECK;
use crate::ui::glyphs::glyph_tools::CHEVRON_DOWN;
use crate::ui::status::{RowAction, middle_trimmed};

/// The glyph on the lead button, on the pair's, and the room after it.
const LEAD_GLYPH: f32 = 16.0;
pub(super) const PAIR_GLYPH: f32 = 14.0;
const GLYPH_GAP: f32 = 6.0;
/// The chevron's glyph.
const CHEVRON_GLYPH: f32 = 12.0;
/// The room a button keeps clear at each side of its words.
const BUTTON_PADDING: f32 = 8.0;

/// The chevron half of a split Edit button at `bounds`, on the accent like
/// the half beside it, dimmed when the menu's Open cannot be done. Whether it
/// answers a click.
pub(super) fn draw_chevron(context: &mut RenderContext<'_>, scene: &Scene<'_>, bounds: LogicalRect, enabled: bool) -> Result<bool, RenderError> {
    let (hovered, pressed) = scene.is_hot(WindowTarget::SheetMore);
    let state = ButtonState { hovered: hovered && enabled, pressed: pressed && enabled, disabled: !enabled, small: false };
    draw_button(context, scene.palette, scene.style, bounds, "", ButtonKind::Accent, state)?;
    let ink = if enabled { scene.palette.on_accent } else { scene.palette.text_disabled };
    context.stroke_glyph(&CHEVRON_DOWN, centred_box(bounds, CHEVRON_GLYPH), ink, scene.finish())?;
    Ok(enabled)
}

/// One button of the sheet at `bounds`: its plate, then its glyph and words
/// centred, or how its copy went. Whether it answers a click.
pub(super) fn draw_act(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    bounds: LogicalRect,
    (action, lead): (RowAction, bool),
    key: u64,
) -> Result<bool, RenderError> {
    let palette = scene.palette;
    let (hovered, pressed) = scene.is_hot(WindowTarget::SheetAct(action.act));
    let kind = if lead { ButtonKind::Accent } else { ButtonKind::Plain };
    let state = ButtonState { hovered: hovered && action.enabled, pressed: pressed && action.enabled, disabled: !action.enabled, small: false };
    draw_button(context, palette, scene.style, bounds, "", kind, state)?;
    let copied = scene.state.copied_for(key, scene.now).filter(|_| action.act.copies());
    let (glyph, words, tint) = match copied {
        Some(false) => (Some(&CHECK), HISTORY_COPIED, None),
        Some(true) => (None, HISTORY_NOT_COPIED, Some(palette.status_critical)),
        None => (act_glyph(action.act), act_label(action.act), None),
    };
    let ink = match (action.enabled, lead) {
        (false, _) => palette.text_disabled,
        (true, true) => palette.on_accent,
        (true, false) => palette.text_primary,
    };
    let ink = tint.unwrap_or(ink);
    let style = if lead && action.enabled { TextStyle::CaptionStrong } else { TextStyle::Caption };
    let side = if lead { LEAD_GLYPH } else { PAIR_GLYPH };
    // Words that do not fit beside their glyph lose the glyph, then are cut in the middle.
    let (room, measure) = (bounds.width() - 2.0 * BUTTON_PADDING, |text: &str| context.measure_text(text, style).width.ceil());
    let whole = scene.catalog.text(words);
    let glyph = glyph.filter(|_| measure(whole) + side + GLYPH_GAP <= room);
    let text = middle_trimmed(whole, room - glyph.map_or(0.0, |_| side + GLYPH_GAP), &measure);
    let total = measure(&text) + glyph.map_or(0.0, |_| side + GLYPH_GAP);
    let mut left = (bounds.left + bounds.right - total) / 2.0;
    if let Some(glyph) = glyph {
        let place = centred_box(LogicalRect { left, right: left + side, ..bounds }, side);
        context.stroke_glyph(glyph, place, ink, scene.finish())?;
        left += side + GLYPH_GAP;
    }
    context.draw_text(&text, style, LogicalRect { left, right: bounds.right, ..bounds }, ink, TextAlignment::Leading)?;
    Ok(action.enabled && copied.is_none())
}
