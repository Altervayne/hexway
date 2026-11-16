//! Drawing an inline confirm of the history window, wherever it opened (the
//! detail sheet, the selection strip, the rail): its plate, and its two
//! buttons, the one that acts in the critical colour and Cancel. While it
//! arms, the button that acts is dimmed and a line along its foot fills; once
//! armed it reads in the critical colour. Both answer from the start: the
//! confirm itself refuses an input that began before it armed.

// -- Crate Imports --
use super::WindowTarget;
use super::draw::Scene;
use crate::render::{Error as RenderError, Fill, LogicalRect, RenderContext};
use crate::ui::controls::{ButtonKind, ButtonState, button_width, control_plate, draw_button, draw_focus_ring};
use crate::ui::copy::HISTORY_CONFIRM_CANCEL;

/// The buttons' height and the room between them.
pub(super) const CONFIRM_BUTTON: f32 = 28.0;
const BUTTON_GAP: f32 = 6.0;
/// The line that fills along the foot of the button that acts as it arms.
const ARMING_LINE: f32 = 2.0;

/// The width the two buttons take side by side, the one that acts saying
/// `go`, with the narrower padding when `small`.
pub(super) fn confirm_buttons_width(context: &RenderContext<'_>, scene: &Scene<'_>, go: &str, small: bool) -> f32 {
    button_width(context, go, small) + BUTTON_GAP + button_width(context, scene.catalog.text(HISTORY_CONFIRM_CANCEL), small)
}

/// Draw a confirm's plate at `bounds`.
pub(super) fn draw_confirm_plate(context: &mut RenderContext<'_>, scene: &Scene<'_>, bounds: LogicalRect) -> Result<(), RenderError> {
    let shape = control_plate(scene.style, bounds, 8.0);
    context.fill_shape(&shape, Fill::Solid(scene.palette.surface_control))?;
    context.outline_shape(&shape, scene.palette.stroke_strong)
}

/// Draw the two buttons from `left` at `top`, the one that acts saying `go`,
/// with a narrower padding when they would not fit `room`, and record what
/// answers in `hits`. Where they end on the right.
pub(super) fn draw_confirm_buttons(
    context: &mut RenderContext<'_>,
    scene: &Scene<'_>,
    (left, top, room): (f32, f32, f32),
    go: &str,
    hits: &mut Vec<(LogicalRect, WindowTarget)>,
) -> Result<f32, RenderError> {
    let palette = scene.palette;
    let small = confirm_buttons_width(context, scene, go, false) > room;
    let arming = scene.state.arming_share(scene.now);
    let go_box = LogicalRect { left, top, right: left + button_width(context, go, small), bottom: top + CONFIRM_BUTTON };
    let (hovered, pressed) = scene.is_hot(WindowTarget::ConfirmGo);
    let state = ButtonState { hovered: hovered && arming.is_none(), pressed: pressed && arming.is_none(), disabled: arming.is_some(), small: false };
    draw_button(context, palette, scene.style, go_box, go, ButtonKind::Critical, state)?;
    if let Some(share) = arming {
        let line = LogicalRect { top: go_box.bottom - ARMING_LINE, right: go_box.left + go_box.width() * share, ..go_box };
        context.with_clip(go_box, |context| context.fill_rect(line, palette.status_critical))?;
    }
    let cancel = scene.catalog.text(HISTORY_CONFIRM_CANCEL);
    let cancel_left = go_box.right + BUTTON_GAP;
    let cancel_box = LogicalRect { left: cancel_left, right: cancel_left + button_width(context, cancel, small), ..go_box };
    let (hovered, pressed) = scene.is_hot(WindowTarget::ConfirmCancel);
    let state = ButtonState { hovered, pressed, disabled: false, small: false };
    draw_button(context, palette, scene.style, cancel_box, cancel, ButtonKind::Plain, state)?;
    for (bounds, target) in [(go_box, WindowTarget::ConfirmGo), (cancel_box, WindowTarget::ConfirmCancel)] {
        if scene.shows_focus(target) {
            draw_focus_ring(context, palette, scene.style, bounds, 6.0)?;
        }
        hits.push((bounds, target));
    }
    Ok(cancel_box.right)
}
