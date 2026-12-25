//! A Wide bar's rows under an app's row: a window's title on a guide down the
//! icon's column, the active window's row held, the plate of the call its
//! window makes (glowing from the row's bottom) under its window's own
//! progress lane, laid as the app's row lays its own, its window's overlay
//! icon at 12 before the row's end (half seen while the window stopped
//! responding), and "New window" as a plus and the words. A hive's member
//! rows are drawn in `member_row`.

// -- Crate Imports --
use super::WindowChild;
use super::badge_draw::{LaneLook, child_overlay, draw_lane, draw_overlay};
use super::badges::{LaneTrack, row_end_overlay, wide_lane};
use super::button::pressed_only;
use super::call_plates::{CallShown, call_plate_in, draw_call_plate, glow_toward};
use super::progress_lane::ProgressShown;
use crate::render::{
    DpiScale, Error as RenderError, GlyphFinish, LogicalRect, RenderContext, TextAlignment, TextStyle,
};
use crate::ui::bar::layout::{ContainerKind, PlacedElement};
use crate::ui::bar::plates::{draw_plates, plate_shape};
use crate::ui::bar::spec::BarLook;
use crate::ui::copy::NEW_WINDOW;
use crate::ui::glyphs::glyph_edit::PLUS;
use crate::ui::widget::WidgetState;

/// The plate of the call a row makes, over its held and pressed plates;
/// Focus keeps it off.
pub(super) fn draw_row_call(
    context: &mut RenderContext<'_>,
    (element, container): (&PlacedElement, ContainerKind),
    look: &BarLook<'_>,
    call: Option<CallShown>,
) -> Result<(), RenderError> {
    let Some(call) = call.filter(|_| look.attention.plate()) else {
        return Ok(());
    };
    let shape = plate_shape(element, container, look);
    let toward = glow_toward(look.spec.edge, true);
    draw_call_plate(context, &shape, call_plate_in(call.kind, look, toward))
}

/// The lane a window's row draws its own window's progress in, laid as the
/// app's row lays its own: a row holding a call's plate always shows that
/// call's shape beside it. A hive member's row lays its lane itself.
pub(super) fn window_row_lane(child: &WindowChild, row: LogicalRect, scale: DpiScale) -> Option<(LaneTrack, ProgressShown)> {
    let progress = child.badge.progress.filter(|_| child.window.is_some() && child.member.is_none())?;
    Some((wide_lane(row, scale), progress))
}

/// A window row, or the "New window" row, under an app's row: a guide down
/// the icon's column, then the title, or a plus and "New window".
pub(super) fn draw_child(
    context: &mut RenderContext<'_>,
    element: &PlacedElement,
    container: ContainerKind,
    look: &BarLook<'_>,
    child: &WindowChild,
    state: WidgetState,
) -> Result<(), RenderError> {
    if let Some(member) = &child.member {
        return super::member_row::draw_member_row(context, (element, container), look, (child, member), state);
    }
    let palette = look.palette;
    let row = element.visual;
    let held = WidgetState {
        open: child.active && child.badge.call.is_none(),
        ..pressed_only(state)
    };
    draw_plates(context, element, container, look.beside_call(held, child.badge.call.is_some()), look)?;
    draw_row_call(context, (element, container), look, child.badge.call)?;
    let pixel = context.dpi_scale().device_pixel();
    let guide = LogicalRect {
        left: row.left + 19.0,
        right: row.left + 19.0 + pixel,
        ..row
    };
    context.fill_rect(guide, palette.stroke_subtle)?;
    if let Some((track, progress)) = window_row_lane(child, row, context.dpi_scale()) {
        let lane = LaneLook { still: look.badges.still, step: look.badges.step, active: child.active };
        draw_lane(context, track, progress, lane, palette)?;
    }
    let mut text = LogicalRect {
        left: row.left + 40.0,
        right: row.right - 12.0,
        ..row
    };
    if let Some((overlay, opacity)) = child_overlay(child, look.badges) {
        let corner = row_end_overlay(row, context.dpi_scale());
        draw_overlay(context, overlay, corner, opacity)?;
        text.right = corner.left - 8.0;
    }
    if child.window.is_some() {
        return context.draw_text(
            &child.title,
            TextStyle::Caption,
            text,
            palette.text_primary,
            TextAlignment::Leading,
        );
    }
    let middle = (row.top + row.bottom) / 2.0;
    let glyph = LogicalRect {
        left: text.left,
        top: middle - 6.0,
        right: text.left + 12.0,
        bottom: middle + 6.0,
    };
    let finish = if look.spec.is_console() {
        GlyphFinish::Square
    } else {
        GlyphFinish::Round
    };
    context.stroke_glyph(&PLUS, glyph, palette.text_secondary, finish)?;
    context.draw_text(
        look.catalog.text(NEW_WINDOW),
        TextStyle::Caption,
        LogicalRect {
            left: glyph.right + 6.0,
            ..text
        },
        palette.text_secondary,
        TextAlignment::Leading,
    )
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::window_row_lane;
    use crate::render::{DpiScale, LogicalRect};
    use crate::ui::bar::window_list::{CallKind, CallShown, LaneState, MemberRow, ProgressShown, SlotBadge, WindowChild};

    fn row_holding(state: LaneState, kind: CallKind) -> WindowChild {
        let badge = SlotBadge {
            progress: Some(ProgressShown { state, value: Some(30_000) }),
            call: Some(CallShown { kind, breath: None }),
            ..SlotBadge::default()
        };
        WindowChild { key: 11, window: Some(11), title: "a".to_owned(), active: false, member: None, badge, hung: false }
    }

    #[test]
    fn a_window_row_holding_a_call_shows_its_own_lane_shape_at_its_bottom() {
        let row = LogicalRect { left: 8.0, top: 100.0, right: 232.0, bottom: 132.0 };
        let scale = DpiScale::from_dots_per_inch(96);
        for (state, kind) in [(LaneState::Paused, CallKind::Paused), (LaneState::Error, CallKind::Error)] {
            let (track, progress) = window_row_lane(&row_holding(state, kind), row, scale).expect("its own lane");
            assert_eq!(progress.state, state, "the plate's own shape");
            assert!(track.horizontal && track.rect.left >= row.left + 40.0 && track.rect.right <= row.right - 12.0, "{track:?}");
            assert!(track.rect.bottom <= row.bottom && track.rect.top > (row.top + row.bottom) / 2.0, "at the row's bottom: {track:?}");
        }
        let mut idle = row_holding(LaneState::Paused, CallKind::Paused);
        idle.badge.progress = None;
        assert!(window_row_lane(&idle, row, scale).is_none(), "no progress, no lane");
        let new_window = WindowChild { window: None, ..row_holding(LaneState::Paused, CallKind::Paused) };
        assert!(window_row_lane(&new_window, row, scale).is_none());
        let member = WindowChild { member: Some(MemberRow { icon: None, initial: 'A', color: None }), ..row_holding(LaneState::Paused, CallKind::Paused) };
        assert!(window_row_lane(&member, row, scale).is_none(), "a member's row lays its own");
    }
}
