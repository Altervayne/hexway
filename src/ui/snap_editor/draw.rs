//! One frame of the Hexsnap editor: the title bar, the strip with its rule,
//! the rail with its rule, the status bar, and Done's menu over them when it
//! is open. The window is cleared to the base surface first, which is also
//! the canvas; each part records where it answers as it draws.

// -- Crate Imports --
use super::layout::EditorFrame;
use super::EditorView;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Color, Error as RenderError, LogicalRect, LogicalSize, RenderContext};

/// What the editor draws with.
#[derive(Clone, Copy)]
pub struct EditorLook<'a> {
    pub palette: &'a Palette,
    pub style: BarStyle,
    pub catalog: &'a Catalog,
}

/// The colour of a hairline: subtle in Premium, strong in Console.
pub(super) fn rule_ink(palette: &Palette, style: BarStyle) -> Color {
    match style {
        BarStyle::Premium => palette.stroke_subtle,
        BarStyle::Console => palette.stroke_strong,
    }
}

/// Draw the editor in a window of `size`, recording what answers in `view`.
pub fn draw_snap_editor(
    context: &mut RenderContext<'_>,
    look: EditorLook<'_>,
    view: &mut EditorView,
    size: LogicalSize,
) -> Result<(), RenderError> {
    view.hits.clear();
    let frame = EditorFrame::standard(size);
    let parts = (look.palette, look.style, look.catalog);
    let rule = rule_ink(look.palette, look.style);
    let scale = context.dpi_scale();
    view.draw_caption(context, parts, frame.title)?;
    let boxes = view.draw_strip(context, parts, frame.strip)?;
    let top = scale.snap(frame.strip_rule.top);
    context.fill_rect(LogicalRect { top, bottom: top + scale.device_pixel(), ..frame.strip_rule }, rule)?;
    view.draw_rail(context, (look.palette, look.style), frame.rail)?;
    let left = scale.snap(frame.rail_rule.left);
    context.fill_rect(LogicalRect { left, right: left + scale.device_pixel(), ..frame.rail_rule }, rule)?;
    view.draw_status(context, parts, (frame.status, frame.canvas))?;
    view.draw_done_menu(context, parts, &boxes)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{EditorLook, draw_snap_editor};
    use crate::config::{BarStyle, EditorState, EditorTool};
    use crate::locale::Catalog;
    use crate::render::RenderDevice;
    use crate::render::theme::Palette;
    use crate::ui::snap_editor::{EDITOR_MINIMUM, EditorTarget, EditorView, HideStyle};

    const TOOLS: [EditorTool; 10] = [
        EditorTool::Select,
        EditorTool::Pen,
        EditorTool::Highlighter,
        EditorTool::Arrow,
        EditorTool::Rectangle,
        EditorTool::Ellipse,
        EditorTool::Text,
        EditorTool::Step,
        EditorTool::Hide,
        EditorTool::Crop,
    ];

    fn left_of(view: &EditorView, wanted: EditorTarget) -> f32 {
        view.hits.iter().find(|(_, target)| *target == wanted).map(|(bounds, _)| bounds.left).expect("drawn")
    }

    #[test]
    fn every_tool_draws_in_both_styles_and_languages_at_every_scale_and_its_parts_stay_left_of_copy() {
        let device = RenderDevice::new().expect("a render device");
        for tag in ["en", "fr"] {
            let catalog = Catalog::bundled(tag).expect("bundled");
            for style in [BarStyle::Premium, BarStyle::Console] {
                let look = EditorLook { palette: &Palette::CORRIDOR, style, catalog };
                for dpi in [96, 120, 144, 168] {
                    let side = (EDITOR_MINIMUM.width * dpi as f32 / 96.0).ceil() as u32;
                    let variants = TOOLS.into_iter().map(|tool| (tool, HideStyle::Solid)).chain([(EditorTool::Hide, HideStyle::Mosaic)]);
                    for (tool, hide) in variants {
                        let mut view = EditorView::restored(&EditorState::default(), (1920, 1080), dpi, true);
                        (view.tool, view.hide) = (tool, hide);
                        let drawn = device.draw_pixels(side, dpi, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM));
                        drawn.expect("drawn");
                        let copy = left_of(&view, EditorTarget::Copy);
                        assert!(view.strip_reach <= copy, "{tag} {style:?} {dpi} {tool:?} {hide:?} reaches {}, Copy starts {copy}", view.strip_reach);
                        let cells = view.hits.iter().filter(|(_, target)| matches!(target, EditorTarget::Tool(_))).count();
                        assert_eq!(cells, 10, "the rail answers in every state");
                    }
                }
            }
        }
    }

    #[test]
    fn done_s_menu_answers_only_while_open_and_only_for_a_split_button() {
        let device = RenderDevice::new().expect("a render device");
        let look = EditorLook { palette: &Palette::CORRIDOR, style: BarStyle::Premium, catalog: Catalog::english() };
        let menu_choices = |view: &EditorView| view.hits.iter().filter(|(_, target)| matches!(target, EditorTarget::DoneChoice(_))).count();
        for (saving, open, expected) in [(true, false, 0), (true, true, 2), (false, true, 0)] {
            let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, saving);
            view.menu_open = open;
            device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM)).expect("drawn");
            assert_eq!(menu_choices(&view), expected, "saving {saving}, open {open}");
            assert_eq!(view.hits.iter().any(|(_, target)| *target == EditorTarget::DoneMenu), saving, "the chevron only when split");
        }
    }
}
