//! Where an editor's caption answers, handed to the window's hit test in
//! physical pixels: the band that drags, the top band that resizes, the three
//! caption buttons and the controls drawn in the band, which take clicks
//! rather than drag. A caption button asks the window for its system command.

// -- Crate Imports --
use crate::platform::{CaptionButton, CaptionHitMap, ScreenRectangle, SystemCommand};
use crate::render::{DpiScale, LogicalRect};
use crate::ui::{CaptionPart, EDITOR_CAPTION_HEIGHT, caption_cells};

/// How far down from the top a restored window resizes.
const RESIZE_BAND: f32 = 4.0;

/// The caption's parts in a client `width` pixels across at `dpi`, with the
/// `controls` the band holds, in DIPs.
pub(super) fn caption_map(width: u32, dpi: u32, controls: &[LogicalRect]) -> CaptionHitMap {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let physical = |cell: LogicalRect| ScreenRectangle {
        left: scale.logical_to_physical(cell.left),
        top: scale.logical_to_physical(cell.top),
        right: scale.logical_to_physical(cell.right),
        bottom: scale.logical_to_physical(cell.bottom),
    };
    let across = scale.physical_to_logical(width as i32);
    let parts = [CaptionButton::Minimize, CaptionButton::Maximize, CaptionButton::Close];
    let buttons = caption_cells(across)
        .into_iter()
        .zip(parts)
        .map(|(cell, button)| {
            let cell = physical(cell);
            // The last cell reaches the client's edge whatever the rounding.
            (button, if button == CaptionButton::Close { ScreenRectangle { right: width as i32, ..cell } } else { cell })
        })
        .collect();
    CaptionHitMap {
        caption_bottom: scale.logical_to_physical(EDITOR_CAPTION_HEIGHT),
        resize_band: scale.logical_to_physical(RESIZE_BAND),
        buttons,
        controls: controls.iter().map(|control| physical(*control)).collect(),
    }
}

/// The system command a caption button asks for, a maximized window
/// restoring where a restored one maximizes.
pub(super) fn command_of(part: CaptionPart, maximized: bool) -> SystemCommand {
    match part {
        CaptionPart::Minimize => SystemCommand::Minimize,
        CaptionPart::Maximize if maximized => SystemCommand::Restore,
        CaptionPart::Maximize => SystemCommand::Maximize,
        CaptionPart::Close => SystemCommand::Close,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{caption_map, command_of};
    use crate::platform::{CaptionButton, ScreenRectangle, SystemCommand};
    use crate::render::LogicalRect;
    use crate::ui::CaptionPart;

    fn cell(left: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top: 0, right, bottom }
    }

    #[test]
    fn the_caption_band_drags_its_top_edge_resizes_and_its_right_end_holds_three_buttons_at_every_scale() {
        let at_100 = caption_map(720, 96, &[]);
        assert_eq!((at_100.caption_bottom, at_100.resize_band), (40, 4));
        assert_eq!(
            at_100.buttons,
            [
                (CaptionButton::Minimize, cell(582, 628, 40)),
                (CaptionButton::Maximize, cell(628, 674, 40)),
                (CaptionButton::Close, cell(674, 720, 40)),
            ]
        );
        assert!(at_100.controls.is_empty());
        let at_150 = caption_map(1080, 144, &[]);
        assert_eq!((at_150.caption_bottom, at_150.resize_band), (60, 6));
        assert_eq!(at_150.buttons[2], (CaptionButton::Close, cell(1011, 1080, 60)));
        assert_eq!(at_150.buttons[0].1.left, 873);
    }

    #[test]
    fn the_controls_in_the_band_come_out_in_physical_pixels() {
        let undo = LogicalRect { left: 500.0, top: 8.0, right: 540.0, bottom: 32.0 };
        let map = caption_map(720, 144, &[undo]);
        assert_eq!(map.controls, [ScreenRectangle { left: 750, top: 12, right: 810, bottom: 48 }]);
    }

    #[test]
    fn a_maximized_window_restores_where_a_restored_one_maximizes() {
        assert_eq!(command_of(CaptionPart::Maximize, false), SystemCommand::Maximize);
        assert_eq!(command_of(CaptionPart::Maximize, true), SystemCommand::Restore);
        assert_eq!(command_of(CaptionPart::Minimize, true), SystemCommand::Minimize);
        assert_eq!(command_of(CaptionPart::Close, false), SystemCommand::Close);
    }
}
