//! Start's window on its frame. With the notch the window is taller than the
//! frame by the avatar's overhang: the content draws that far down, and only
//! the frame and the avatar's box take the pointer, so a click in the rest
//! of the margin, transparent, reaches what lies under it. Without a notch
//! the whole window takes it.

// -- Crate Imports --
use super::start_frame::StartFrame;
use super::start_instance::StartInstance;
use super::start_lifecycle::physical_size;
use crate::platform::ScreenRectangle;
use crate::render::{DpiScale, Error as RenderError, LogicalPoint, LogicalRect};

impl StartInstance {
    /// Move Start's window and its shadow's surface onto `frame`, at the
    /// frame's scale: the content set under the overhang's margin, and the
    /// pointer kept to the frame and the avatar. Start already holds the
    /// layout this frame was found for.
    pub(super) fn place_on(&mut self, frame: &StartFrame) -> Result<(), RenderError> {
        // Start's scale before the move: any resize the move reports takes it.
        self.dpi = frame.dpi;
        self.handle.move_to(frame.window);
        self.shadow_panel = frame.panel_in_shadow();
        match hit_parts(frame, self.start.notch_avatar()) {
            Some(parts) => self.handle.set_hit_region(&parts),
            None => self.handle.clear_hit_region(),
        }
        self.surface.resize(physical_size(frame.window), frame.dpi)?;
        self.shadow_surface.resize(physical_size(frame.shadow), frame.dpi)?;
        self.surface.set_content_origin(LogicalPoint { x: 0.0, y: frame.overhang })
    }
}

/// The parts of `frame`'s window that take the pointer, in its pixels from
/// its top left: the frame under the margin, and `avatar` (frame DIPs) cut
/// to the window. `None` when there is no margin: the whole window takes it.
pub(super) fn hit_parts(frame: &StartFrame, avatar: Option<LogicalRect>) -> Option<Vec<ScreenRectangle>> {
    let margin = frame.placement.top - frame.window.top;
    if margin <= 0 {
        return None;
    }
    let (width, height) = (frame.window.width(), frame.window.height());
    let body = ScreenRectangle { left: 0, top: margin, right: width, bottom: height };
    let scale = DpiScale::from_dots_per_inch(frame.dpi);
    let pixels = |logical: f32| scale.logical_to_physical(logical);
    let head = avatar.map(|avatar| ScreenRectangle {
        left: pixels(avatar.left).max(0),
        top: (margin + pixels(avatar.top)).max(0),
        right: pixels(avatar.right).min(width),
        bottom: (margin + pixels(avatar.bottom)).min(height),
    });
    Some(std::iter::once(body).chain(head).collect())
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::hit_parts;
    use crate::app::state::start_frame::{StartFrame, notch_rows};
    use crate::config::{AccountLayout, DockEdge, NotchSize, drawn_layout};
    use crate::platform::ScreenRectangle;
    use crate::render::LogicalRect;
    use crate::ui::head_overhang;

    /// A work area `height` pixels tall over the whole width of a screen.
    fn tall(height: i32) -> ScreenRectangle {
        ScreenRectangle { left: 0, top: 0, right: 1920, bottom: height }
    }

    /// The notch's avatar on a left side panel: 56 DIP, half over the edge.
    const AVATAR: LogicalRect = LogicalRect { left: 100.0, top: -28.0, right: 156.0, bottom: 28.0 };

    #[test]
    fn the_notch_costs_a_row_only_in_the_last_28_dip_before_a_row_boundary() {
        // The height Start may use, its work area less 16, at 100 percent.
        for (may_use, plain, notched) in [(600, 9, 8), (680, 11, 10), (728, 12, 11), (740, 12, 11), (756, 12, 12), (800, 12, 12), (1032, 12, 12)] {
            let work_area = tall(may_use + 16);
            assert_eq!(notch_rows(12, work_area, 96, 0.0), (plain, 0.0), "{may_use} without the notch");
            assert_eq!(notch_rows(12, work_area, 96, 28.0), (notched, 28.0), "{may_use} with it");
        }
    }

    #[test]
    fn the_notch_never_takes_start_under_its_fewest_rows() {
        // 6 rows fit with 8 DIP to spare: the notch would leave 5.
        let work_area = tall(152 + 48 * 6 + 16 + 8);
        assert_eq!(notch_rows(6, work_area, 96, 28.0), (6, 0.0), "no room: no overhang, Start draws stacked");
        // A screen already under six rows loses none to the notch, or keeps none.
        let short = tall(152 + 48 * 4 + 16 + 40);
        assert_eq!(notch_rows(12, short, 96, 28.0), (4, 28.0), "the overhang fits in what is left over");
        let tight = tall(152 + 48 * 4 + 16 + 8);
        assert_eq!(notch_rows(12, tight, 96, 28.0), (4, 0.0));
    }

    #[test]
    fn a_large_notch_costs_a_row_where_a_medium_one_fits_and_draws_stacked_under_the_fewest_rows() {
        // 30 DIP to spare under the whole rows: the medium overhang (28) fits,
        // the large one (36) does not.
        let spare = |rows: i32| tall(152 + 48 * rows + 16 + 30);
        let overhangs = [(NotchSize::Small, 22.0), (NotchSize::Medium, 28.0), (NotchSize::Large, 36.0)];
        for (size, overhang) in overhangs {
            assert_eq!(head_overhang(AccountLayout::Notch, size), overhang, "{size:?}");
        }
        assert_eq!(notch_rows(12, spare(9), 96, 22.0), (9, 22.0), "small");
        assert_eq!(notch_rows(12, spare(9), 96, 28.0), (9, 28.0), "medium");
        assert_eq!(notch_rows(12, spare(9), 96, 36.0), (8, 36.0), "large gives up a row");
        let (rows, kept) = notch_rows(12, spare(6), 96, 36.0);
        assert_eq!((rows, kept), (6, 0.0), "never under the fewest rows: no overhang");
        let edge = Some(DockEdge::Bottom);
        assert_eq!(drawn_layout(AccountLayout::Notch, edge, kept > 0.0), AccountLayout::Stacked, "so Start draws stacked");
        let (_, medium) = notch_rows(12, spare(6), 96, 28.0);
        assert_eq!(drawn_layout(AccountLayout::Notch, edge, medium > 0.0), AccountLayout::Notch, "the medium one still fits");
    }

    #[test]
    fn the_window_grows_up_by_the_overhang_and_the_frame_keeps_its_place_at_the_bar() {
        let work_area = ScreenRectangle { bottom: 1032, ..tall(1032) };
        let bar = ScreenRectangle { left: 0, top: 1032, right: 1920, bottom: 1080 };
        let anchor = LogicalRect { left: 4.0, top: 0.0, right: 52.0, bottom: 48.0 };
        for dpi in [96, 120, 144, 168] {
            let plain = StartFrame::anchored(anchor, bar, (dpi, DockEdge::Bottom), work_area, (6, 0.0));
            let notched = StartFrame::anchored(anchor, bar, (dpi, DockEdge::Bottom), work_area, (6, 28.0));
            assert_eq!(plain.window, plain.placement, "{dpi}: no margin without the notch");
            assert_eq!(notched.placement, plain.placement, "{dpi}: the frame stays flush on the bar");
            let margin = notched.placement.top - notched.window.top;
            assert_eq!(margin, (28 * dpi as i32) / 96, "{dpi}: the overhang on whole pixels");
            assert_eq!(notched.overhang, 28.0, "{dpi}");
            assert_eq!(notched.shadow, plain.shadow, "{dpi}: the shadow follows the frame");
        }
    }

    #[test]
    fn a_frame_at_the_screens_top_moves_down_so_the_avatar_stays_on_it() {
        let work_area = ScreenRectangle { left: 48, ..tall(1080) };
        let bar = ScreenRectangle { left: 0, top: 0, right: 48, bottom: 1080 };
        let anchor = LogicalRect { left: 0.0, top: 0.0, right: 48.0, bottom: 48.0 };
        let frame = StartFrame::anchored(anchor, bar, (96, DockEdge::Left), work_area, (12, 28.0));
        assert_eq!(frame.window.top, 8, "the work area's margin");
        assert_eq!(frame.placement.top, 36);
        assert!(frame.placement.bottom <= work_area.bottom - 8);
    }

    #[test]
    fn only_the_frame_and_the_avatar_take_the_pointer_under_a_notch() {
        let work_area = tall(1032);
        let frame = StartFrame::centred(work_area, 144, (8, 28.0));
        let parts = hit_parts(&frame, Some(AVATAR)).expect("a margin");
        let (width, height) = (frame.window.width(), frame.window.height());
        assert_eq!(parts[0], ScreenRectangle { left: 0, top: 42, right: width, bottom: height }, "the frame, under 42 pixels of margin");
        assert_eq!(parts[1], ScreenRectangle { left: 150, top: 0, right: 234, bottom: 84 }, "the avatar, from the window's top");
        let plain = StartFrame::centred(work_area, 144, (8, 0.0));
        assert_eq!(hit_parts(&plain, None), None, "no notch: the whole window");
    }
}
