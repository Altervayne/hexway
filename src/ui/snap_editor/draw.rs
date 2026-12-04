//! One frame of the Hexsnap editor: the canvas and, over a video, the dock
//! under it, the title bar, the strip with
//! its rule, the rail with its rule, the status bar, and Done's menu, the
//! zoom menu and the custom ink's popup over them when open, the band asking
//! before a close over the canvas's top while it shows, then the ring of the
//! cell the keyboard rests on. A recording being exported has all of it but
//! the status bar under the scrim, the title bar's Close excepted. The window is cleared to the base surface
//! first, which is also the canvas's ground; each part records where it
//! answers as it draws.

// -- Crate Imports --
use super::draw_canvas::EditorScene;
use super::layout::{EDITOR_CAPTION_HEIGHT, EditorFrame};
use super::EditorView;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{Color, Error as RenderError, LogicalRect, LogicalSize, RenderContext};

/// What the editor draws with: its chrome in `palette`, and the instrument
/// kit's dark ground over the captured still (the crop's dim).
#[derive(Clone, Copy)]
pub struct EditorLook<'a> {
    pub palette: &'a Palette,
    pub instrument: &'a InstrumentPalette,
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

/// Draw the editor in a window of `size` showing `scene`, recording what
/// answers in `view`.
pub fn draw_snap_editor(
    context: &mut RenderContext<'_>,
    look: EditorLook<'_>,
    view: &mut EditorView,
    size: LogicalSize,
    scene: &EditorScene<'_>,
) -> Result<(), RenderError> {
    view.hits.clear();
    let parts = (look.palette, look.style, look.catalog);
    if view.is_cannot_edit() {
        return view.draw_cannot_edit(context, parts, size);
    }
    let standard = EditorFrame::of(size, EDITOR_CAPTION_HEIGHT, view.dock_height());
    let frame = if view.asks_close() { standard.asking() } else { standard };
    let rule = rule_ink(look.palette, look.style);
    let scale = context.dpi_scale();
    view.draw_canvas(context, (look.palette, look.instrument, look.style), frame.canvas, scene)?;
    view.draw_text_box(context, (look.palette, look.catalog), frame.canvas)?;
    if let Some(dock) = frame.dock {
        view.draw_dock(context, parts, dock, scene.document)?;
    }
    view.draw_caption(context, parts, frame.title)?;
    let boxes = view.draw_strip(context, parts, frame.strip)?;
    let top = scale.snap(frame.strip_rule.top);
    context.fill_rect(LogicalRect { top, bottom: top + scale.device_pixel(), ..frame.strip_rule }, rule)?;
    view.draw_rail(context, (look.palette, look.style), frame.rail)?;
    let left = scale.snap(frame.rail_rule.left);
    context.fill_rect(LogicalRect { left, right: left + scale.device_pixel(), ..frame.rail_rule }, rule)?;
    if view.is_exporting() {
        view.draw_export_scrim(context, look.palette, &frame)?;
    }
    let zoom = view.draw_status(context, parts, (frame.status, scene.document))?;
    view.draw_done_menu(context, parts, &boxes)?;
    view.draw_zoom_menu(context, parts, (frame.status, &zoom))?;
    view.draw_ink_popup(context, parts, (frame.strip, size))?;
    // Last, so its buttons answer before what lies under it.
    if let Some(band) = frame.band {
        view.draw_band(context, parts, band)?;
    }
    view.draw_focus(context, (look.palette, look.style))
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
    use crate::render::theme::{InstrumentPalette, Palette};
    use crate::screen_tools::Document;
    use crate::ui::snap_editor::{BaseStill, EDITOR_MINIMUM, EditorScene, EditorTarget, EditorView, HideStyle};

    /// A document over a still of `size` pixels that the device holds no
    /// image of, so the canvas draws the chrome's ground alone.
    fn bare(size: (u32, u32)) -> Document {
        Document::new(size.0, size.1).expect("a document")
    }

    fn scene(document: &Document, size: (u32, u32)) -> EditorScene<'_> {
        EditorScene { document, base: BaseStill { key: 1, size, bgra: &[], scale: 1.0 } }
    }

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
                let look = EditorLook { palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style, catalog };
                for dpi in [96, 120, 144, 168] {
                    let side = (EDITOR_MINIMUM.width * dpi as f32 / 96.0).ceil() as u32;
                    let variants = TOOLS.into_iter().map(|tool| (tool, HideStyle::Solid)).chain([(EditorTool::Hide, HideStyle::Mosaic)]);
                    for (tool, hide) in variants {
                        let mut view = EditorView::restored(&EditorState::default(), (1920, 1080), dpi, true);
                        (view.tool, view.hide) = (tool, hide);
                        let document = bare((1920, 1080));
                        let scene = scene(&document, (1920, 1080));
                        let drawn = device.draw_pixels(side, dpi, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene));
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
        let look = EditorLook { palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style: BarStyle::Premium, catalog: Catalog::english() };
        let menu_choices = |view: &EditorView| view.hits.iter().filter(|(_, target)| matches!(target, EditorTarget::DoneChoice(_))).count();
        for (saving, open, expected) in [(true, false, 0), (true, true, 2), (false, true, 0)] {
            let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, saving);
            view.menu_open = open;
            let document = bare((800, 450));
            let scene = scene(&document, (800, 450));
            device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene)).expect("drawn");
            assert_eq!(menu_choices(&view), expected, "saving {saving}, open {open}");
            assert_eq!(view.hits.iter().any(|(_, target)| *target == EditorTarget::DoneMenu), saving, "the chevron only when split");
        }
    }

    fn middle_of(view: &EditorView, wanted: EditorTarget) -> crate::render::LogicalPoint {
        let (bounds, _) = view.hits.iter().find(|(_, target)| *target == wanted).expect("drawn");
        crate::render::LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 }
    }

    #[test]
    fn done_s_open_menu_lights_the_choice_under_the_pointer_and_a_click_on_it_picks_it() {
        use crate::config::EditorDone;
        use crate::ui::snap_editor::EditorOutcome;
        let device = RenderDevice::new().expect("a render device");
        let look = EditorLook { palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style: BarStyle::Premium, catalog: Catalog::english() };
        let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, true);
        let document = bare((800, 450));
        let scene = scene(&document, (800, 450));
        let draw = |view: &mut EditorView| device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, view, EDITOR_MINIMUM, &scene)).expect("drawn");
        draw(&mut view);
        let chevron = middle_of(&view, EditorTarget::DoneMenu);
        view.press(view.target_at(chevron));
        assert_eq!(view.release(view.target_at(chevron)), EditorOutcome::Nothing);
        assert!(view.menu_open, "the chevron opens the menu");
        draw(&mut view);
        let both = EditorTarget::DoneChoice(EditorDone::Both);
        let row = middle_of(&view, both);
        assert_eq!(view.target_at(row), Some(both), "the row answers over the plate");
        assert!(view.hover(view.target_at(row)) && view.is_hot(both).0, "the pointer lights the row");
        let first = view.hits.iter().find(|(_, target)| matches!(target, EditorTarget::DoneChoice(_))).map(|(bounds, _)| *bounds).expect("drawn");
        let edge = crate::render::LogicalPoint { x: first.left + 10.0, y: first.top - 2.0 };
        assert_eq!(view.target_at(edge), Some(EditorTarget::DoneNote), "the plate's own margin round the rows");
        view.press(view.target_at(edge));
        assert_eq!(view.release(view.target_at(edge)), EditorOutcome::Nothing);
        assert!(view.menu_open && view.done == EditorDone::Replace, "a click on the margin leaves the menu open and picks nothing");
        assert!(view.press(view.target_at(row)) && view.menu_open, "a press on a row keeps the menu open");
        assert_eq!(view.release(view.target_at(row)), EditorOutcome::Done(EditorDone::Both));
        assert!(!view.menu_open && view.done == EditorDone::Both, "picked, remembered, and the menu closes");
        draw(&mut view);
        view.press(view.target_at(chevron));
        view.release(view.target_at(chevron));
        draw(&mut view);
        let copy = middle_of(&view, EditorTarget::Copy);
        assert!(view.press(view.target_at(copy)) && !view.menu_open, "a press outside closes it");
        assert_eq!(view.release(view.target_at(copy)), EditorOutcome::Nothing, "and goes no further");
    }

    #[test]
    fn the_zoom_menu_s_choices_answer_over_its_plate() {
        use crate::ui::snap_editor::view::ZoomStop;
        let device = RenderDevice::new().expect("a render device");
        let look = EditorLook { palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style: BarStyle::Console, catalog: Catalog::english() };
        let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, true);
        view.zoom_menu_open = true;
        let document = bare((800, 450));
        let scene = scene(&document, (800, 450));
        device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene)).expect("drawn");
        let choice = EditorTarget::ZoomChoice(ZoomStop::Percent(200));
        let row = middle_of(&view, choice);
        assert_eq!(view.target_at(row), Some(choice));
        assert!(view.hover(view.target_at(row)) && view.is_hot(choice).0, "the pointer lights the row");
        let first = view.hits.iter().find(|(_, target)| matches!(target, EditorTarget::ZoomChoice(_))).map(|(bounds, _)| *bounds).expect("drawn");
        let edge = crate::render::LogicalPoint { x: first.left + 10.0, y: first.top - 2.0 };
        assert_eq!(view.target_at(edge), Some(EditorTarget::ZoomNote), "the plate's own margin");
        let before = view.zoom.percent();
        view.press(view.target_at(edge));
        view.release(view.target_at(edge));
        assert!(view.zoom_menu_open && view.zoom.percent() == before, "a click on the margin leaves the menu open and picks nothing");
        view.press(view.target_at(row));
        view.release(view.target_at(row));
        assert!(!view.zoom_menu_open && view.zoom.percent() == 200, "picked, and the menu closes");
    }

    #[test]
    fn the_status_bar_answers_with_its_four_zoom_cells_and_the_zoom_menu_with_its_seven_choices_only_while_open() {
        let device = RenderDevice::new().expect("a render device");
        for tag in ["en", "fr"] {
            let look = EditorLook { palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style: BarStyle::Console, catalog: Catalog::bundled(tag).expect("bundled") };
            for (open, choices) in [(false, 0), (true, 7)] {
                let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, true);
                view.zoom_menu_open = open;
                let document = bare((800, 450));
                let scene = scene(&document, (800, 450));
                device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene)).expect("drawn");
                let count = |wanted: fn(&EditorTarget) -> bool| view.hits.iter().filter(|(_, target)| wanted(target)).count();
                assert_eq!(count(|target| matches!(target, EditorTarget::ZoomChoice(_))), choices, "{tag} open {open}");
                let cells = |target: &EditorTarget| matches!(target, EditorTarget::ZoomOut | EditorTarget::ZoomIn | EditorTarget::ZoomMenu | EditorTarget::ZoomFit);
                assert_eq!(count(cells), 4, "{tag}");
                assert_eq!(count(|target| *target == EditorTarget::ZoomNote), usize::from(open));
            }
        }
    }

    #[test]
    fn the_close_band_draws_its_three_buttons_right_of_its_question_in_both_languages_and_styles() {
        let device = RenderDevice::new().expect("a render device");
        for tag in ["en", "fr"] {
            for (style, saving) in [(BarStyle::Premium, true), (BarStyle::Console, false)] {
                let look = EditorLook { palette: &Palette::CORRIDOR, instrument: &InstrumentPalette::new(Palette::CORRIDOR), style, catalog: Catalog::bundled(tag).expect("bundled") };
                let mut view = EditorView::restored(&EditorState::default(), (800, 450), 96, saving);
                let document = bare((800, 450));
                let scene = scene(&document, (800, 450));
                let band = |view: &EditorView| view.hits.iter().filter(|(_, target)| matches!(target, EditorTarget::Band(_))).map(|(bounds, _)| *bounds).collect::<Vec<_>>();
                device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene)).expect("drawn");
                assert!(band(&view).is_empty(), "{tag}: no band until a close asks");
                let (fit, origin) = (view.zoom.per_pixel(), view.zoom.placement().origin);
                view.ask_close();
                device.draw_pixels(720, 96, |context| draw_snap_editor(context, look, &mut view, EDITOR_MINIMUM, &scene)).expect("drawn");
                assert_eq!((view.zoom.per_pixel(), view.zoom.placement().origin), (fit, origin), "{tag}: the band moves nothing under it");
                let buttons = band(&view);
                assert_eq!(buttons.len(), 3, "{tag} {style:?}");
                let middle = |bounds: &crate::render::LogicalRect| crate::render::LogicalPoint { x: (bounds.left + bounds.right) / 2.0, y: (bounds.top + bounds.bottom) / 2.0 };
                assert!(matches!(view.target_at(middle(&buttons[2])), Some(EditorTarget::Band(_))), "{tag}: its buttons answer first");
                assert!(buttons.iter().all(|button| button.top >= 85.0 && button.bottom <= 133.0), "{tag}: inside the band");
                assert!(buttons[0].left > 360.0 && buttons[2].right <= 708.0, "{tag}: at the right end, {buttons:?}");
            }
        }
    }
}
