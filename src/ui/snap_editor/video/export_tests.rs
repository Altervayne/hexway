//! The status bar of an export drawn whole, in both languages and styles at
//! the least width: the progress with Cancel, the question with its two
//! answers, and a line's link; and what answers under the scrim.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{ExportAct, VideoView};
use crate::config::{BarStyle, EditorState};
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{LogicalRect, LogicalSize, RenderDevice};
use crate::screen_tools::Document;
use crate::ui::snap_editor::layout::VIDEO_MINIMUM;
use crate::ui::snap_editor::{BaseStill, CaptionPart, EditorLook, EditorScene, EditorTarget, EditorView, draw_snap_editor};

const STYLES: [BarStyle; 2] = [BarStyle::Premium, BarStyle::Console];

fn video_view() -> EditorView {
    EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), false, true))
}

fn draw(device: &RenderDevice, view: &mut EditorView, (tag, style): (&str, BarStyle), size: LogicalSize) {
    let look = EditorLook {
        palette: &Palette::CORRIDOR,
        instrument: &InstrumentPalette::new(Palette::CORRIDOR),
        style,
        catalog: Catalog::bundled(tag).expect("bundled"),
    };
    let document = Document::new_video(1920, 1080, 185_000).expect("a video");
    let scene = EditorScene { document: &document, base: BaseStill { key: 1, size: document.size(), bgra: &[], scale: 1.0 } };
    device.draw_pixels(size.width as u32, 96, |context| draw_snap_editor(context, look, view, size, &scene)).expect("drawn");
}

fn place_of(view: &EditorView, wanted: EditorTarget) -> LogicalRect {
    view.hits.iter().find(|(_, target)| *target == wanted).map(|(bounds, _)| *bounds).expect("drawn")
}

#[test]
fn an_export_leaves_only_close_and_cancel_to_answer_and_the_progress_fits_the_least_width() {
    let device = RenderDevice::new().expect("a render device");
    for tag in offered_languages() {
        for style in STYLES {
            let mut view = video_view();
            view.begin_export();
            assert!(view.set_export_percent(42) && !view.set_export_percent(42), "only a new percent changes the bar");
            draw(&device, &mut view, (tag, style), VIDEO_MINIMUM);
            let found: Vec<EditorTarget> = view.hits.iter().map(|(_, target)| *target).collect();
            let close = EditorTarget::Caption(CaptionPart::Close);
            assert_eq!(found, [close, EditorTarget::Export(ExportAct::Cancel)], "{tag} {style:?}: under the scrim");
            let cancel = place_of(&view, EditorTarget::Export(ExportAct::Cancel));
            assert!(cancel.right <= VIDEO_MINIMUM.width - 15.9 && cancel.left > 300.0, "{tag} {style:?}: Cancel at the right end, {cancel:?}");
        }
    }
}

#[test]
fn the_question_s_two_buttons_answer_beside_a_question_that_fits_in_every_language_and_style() {
    let device = RenderDevice::new().expect("a render device");
    for tag in offered_languages() {
        for style in STYLES {
            for quit in [false, true] {
                let mut view = video_view();
                view.begin_export();
                view.ask_stop_export(quit, Instant::now());
                draw(&device, &mut view, (tag, style), VIDEO_MINIMUM);
                let which = format!("{tag} {style:?} quit {quit}");
                let (keep, stop) = (place_of(&view, EditorTarget::Export(ExportAct::Keep)), place_of(&view, EditorTarget::Export(ExportAct::Stop)));
                assert!(keep.right < stop.left && stop.right <= VIDEO_MINIMUM.width - 15.9, "{which}");
                assert!(keep.left > 330.0, "{which}: the question keeps its room, Keep starts at {}", keep.left);
                assert!(view.hits.iter().all(|(_, target)| matches!(target, EditorTarget::Caption(CaptionPart::Close) | EditorTarget::Export(_))), "{which}");
            }
        }
    }
}

#[test]
fn a_line_keeps_its_link_and_the_zoom_after_the_export_ended() {
    let device = RenderDevice::new().expect("a render device");
    for tag in offered_languages() {
        let mut view = video_view();
        view.set_outcome(Some(("Saved as Screen Recording 2026-12-04 101500 (edited) (2).mp4".to_owned(), false)));
        assert!(view.set_export_tail(Some(ExportAct::ShowInFolder)) && !view.set_export_tail(Some(ExportAct::ShowInFolder)));
        draw(&device, &mut view, (tag, BarStyle::Premium), VIDEO_MINIMUM);
        let link = place_of(&view, EditorTarget::Export(ExportAct::ShowInFolder));
        let zoom = place_of(&view, EditorTarget::ZoomOut);
        assert!(link.right <= zoom.left && link.left > 100.0, "{tag}: the link ends at {}, the zoom starts at {}", link.right, zoom.left);
        assert!(view.hits.iter().any(|(_, target)| *target == EditorTarget::Done), "{tag}: the window is live again");
    }
}
