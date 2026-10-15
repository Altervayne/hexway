//! Drawing an app's badges: the progress lane, its track the full length in
//! `meter_track` and each piece over it in its role's colour, square-ended
//! in both finishes; and the overlay icon one pixel to one pixel, the one
//! before it while the newest is on its way, nothing once the newest cannot
//! be read. Shared by the bar's buttons and rows and the window list's
//! surfaces.

// -- Crate Imports --
use super::WindowChild;
use super::badges::{BadgeLook, LaneTrack, OverlayShown, overlay_picture_key};
use super::progress_lane::{LanePart, LaneRole, ProgressShown, lane_parts};
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, LogicalRect, RenderContext};

/// How a lane is drawn: still or at which step, and on the active window.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) struct LaneLook {
    pub(in crate::ui) still: bool,
    pub(in crate::ui) step: u8,
    /// The active window's fill takes the active line's colour.
    pub(in crate::ui) active: bool,
}

/// Draw `progress` along `track` from its start: left to right across the
/// screen, top down on a side bar.
pub(in crate::ui) fn draw_lane(
    context: &mut RenderContext<'_>,
    track: LaneTrack,
    progress: ProgressShown,
    look: LaneLook,
    palette: &Palette,
) -> Result<(), RenderError> {
    context.fill_rect(track.rect, palette.meter_track)?;
    let pixel = context.dpi_scale().device_pixel();
    for part in lane_parts(progress, track.pixels, 1.0 / pixel, look.step, look.still) {
        context.fill_rect(piece_rect(track, part, pixel), lane_color(part.role, look.active, palette))?;
    }
    Ok(())
}

/// Where `part` of `track` lies, at `pixel` DIPs a device pixel.
fn piece_rect(track: LaneTrack, part: LanePart, pixel: f32) -> LogicalRect {
    let LaneTrack { rect, horizontal, .. } = track;
    let (from, to) = (part.start as f32 * pixel, (part.start + part.size) as f32 * pixel);
    if horizontal {
        LogicalRect { left: rect.left + from, right: rect.left + to, ..rect }
    } else {
        LogicalRect { top: rect.top + from, bottom: rect.top + to, ..rect }
    }
}

/// The colour of a piece in `role`, on the `active` window or not.
fn lane_color(role: LaneRole, active: bool, palette: &Palette) -> Color {
    match role {
        LaneRole::Lit if active => palette.active_line,
        LaneRole::Lit => palette.text_secondary,
        LaneRole::Paused => palette.text_tertiary,
        LaneRole::Error => palette.status_critical,
    }
}

/// The opacity an overlay draws at: half on a window that stopped
/// responding.
pub(in crate::ui) fn overlay_opacity(hung: bool) -> f32 {
    if hung { 0.5 } else { 1.0 }
}

/// The overlay a window's row under its app or its hive shows and its
/// opacity: none on a row with no window, and half seen on a window that
/// stopped responding.
pub(in crate::ui) fn child_overlay(child: &WindowChild, look: BadgeLook) -> Option<(OverlayShown, f32)> {
    let overlay = look.overlay_of(child.badge).filter(|_| child.window.is_some())?;
    Some((overlay, overlay_opacity(child.hung)))
}

/// The picture shown in place of the newest while it is on its way: the one
/// before it, unless the newest will never come.
fn fallback_key(overlay: OverlayShown, pixels: u32, newest_failed: bool) -> Option<u64> {
    let previous = overlay.previous.filter(|_| !newest_failed)?;
    Some(overlay_picture_key(overlay.epoch, previous, pixels))
}

/// Draw `overlay` in `bounds` at `opacity`.
pub(in crate::ui) fn draw_overlay(
    context: &mut RenderContext<'_>,
    overlay: OverlayShown,
    bounds: LogicalRect,
    opacity: f32,
) -> Result<(), RenderError> {
    let pixels = context.dpi_scale().logical_to_physical(bounds.width()).max(1) as u32;
    let key = overlay_picture_key(overlay.epoch, overlay.sequence, pixels);
    if context.draw_image(key, bounds, opacity)? {
        return Ok(());
    }
    if let Some(previous) = fallback_key(overlay, pixels, context.image_failed(key)) {
        context.draw_image(previous, bounds, opacity)?;
    }
    Ok(())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{child_overlay, fallback_key, lane_color, overlay_opacity, piece_rect};
    use crate::ui::bar::window_list::badges::{BadgeLook, SlotBadge};
    use crate::ui::bar::window_list::{MemberRow, WindowChild};
    use crate::render::LogicalRect;
    use crate::render::theme::Palette;
    use crate::ui::bar::window_list::badges::{LaneTrack, OverlayShown, overlay_picture_key};
    use crate::ui::bar::window_list::progress_lane::{LanePart, LaneRole};

    #[test]
    fn the_one_before_shows_only_while_the_newest_may_still_come() {
        let overlay = OverlayShown { epoch: 2, sequence: 9, previous: Some(4) };
        assert_eq!(fallback_key(overlay, 16, false), Some(overlay_picture_key(2, 4, 16)));
        assert_eq!(fallback_key(overlay, 16, true), None, "a newest that failed shows nothing");
        assert_eq!(fallback_key(OverlayShown { previous: None, ..overlay }, 16, false), None);
    }

    #[test]
    fn a_hung_window_s_overlay_is_half_seen() {
        assert_eq!((overlay_opacity(true), overlay_opacity(false)), (0.5, 1.0));
    }

    #[test]
    fn a_window_row_s_overlay_is_half_seen_while_its_window_hangs_and_none_without_a_window() {
        let overlay = OverlayShown { epoch: 1, sequence: 2, previous: None };
        let row = WindowChild {
            key: 10,
            window: Some(501),
            title: "Notes".to_owned(),
            active: false,
            member: None,
            badge: SlotBadge { overlay: Some(overlay), progress: None, call: None },
            hung: false,
        };
        let look = BadgeLook::default();
        assert_eq!(child_overlay(&row, look), Some((overlay, 1.0)));
        let hung = WindowChild { hung: true, ..row.clone() };
        assert_eq!(child_overlay(&hung, look), Some((overlay, 0.5)));
        let member = WindowChild { member: Some(MemberRow { icon: None, initial: 'N', color: None }), ..hung.clone() };
        assert_eq!(child_overlay(&member, look), Some((overlay, 0.5)), "a hive member's row too");
        assert_eq!(child_overlay(&WindowChild { window: None, ..hung.clone() }, look), None, "a closed member or New window");
        assert_eq!(child_overlay(&hung, BadgeLook { overlays: false, ..look }), None, "Focus or Windows' switch");
    }

    #[test]
    fn a_piece_runs_along_the_lane_from_its_start_in_device_pixels() {
        let rect = LogicalRect { left: 100.0, top: 40.0, right: 128.0, bottom: 43.0 };
        let part = LanePart { start: 4, size: 6, role: LaneRole::Lit };
        let across = piece_rect(LaneTrack { rect, pixels: 28, horizontal: true }, part, 1.0);
        assert_eq!(across, LogicalRect { left: 104.0, right: 110.0, ..rect });
        let halved = piece_rect(LaneTrack { rect, pixels: 56, horizontal: true }, part, 0.5);
        assert_eq!((halved.left, halved.right), (102.0, 105.0), "pixels, not DIPs");
        let side = LogicalRect { left: 2.0, top: 200.0, right: 5.0, bottom: 228.0 };
        let down = piece_rect(LaneTrack { rect: side, pixels: 28, horizontal: false }, part, 1.0);
        assert_eq!(down, LogicalRect { top: 204.0, bottom: 210.0, ..side }, "top down on a side bar");
    }

    #[test]
    fn each_piece_takes_its_role_s_colour_and_the_active_fill_the_active_line_s() {
        let palette = Palette::CORRIDOR;
        let roles = [palette.active_line, palette.text_secondary, palette.text_tertiary, palette.status_critical];
        for (index, color) in roles.iter().enumerate() {
            assert!(roles[index + 1..].iter().all(|other| other != color), "the roles differ");
        }
        assert_eq!(lane_color(LaneRole::Lit, true, &palette), palette.active_line);
        assert_eq!(lane_color(LaneRole::Lit, false, &palette), palette.text_secondary);
        assert_eq!(lane_color(LaneRole::Paused, true, &palette), palette.text_tertiary, "only a fill turns");
        assert_eq!(lane_color(LaneRole::Error, true, &palette), palette.status_critical);
    }
}
