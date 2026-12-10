//! The video editor's chrome drawn whole, in both languages and styles: the
//! rail with its three tools, the strip with Done alone, the dock's transport
//! row (its parts apart at the minimum width, Cut and Mute off when they
//! should be), the timeline's gap, chips and playhead as pixels, and the
//! Done menu with Save as... in it.

// -- Crate Imports --
use super::{ChipEnd, TransportPart, VideoView};
use crate::config::{BarStyle, EditorDone, EditorState, EditorTool};
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::{InstrumentPalette, Palette};
use crate::render::{Color, LogicalRect, LogicalSize, RenderDevice};
use crate::screen_tools::{Document, MarkId, MarkKind, Pixel, StillRect, TimeSpan};
use crate::ui::snap_editor::layout::VIDEO_MINIMUM;
use crate::ui::snap_editor::{BaseStill, EditorLook, EditorOutcome, EditorScene, EditorTarget, EditorView, draw_snap_editor};

const INK: Pixel = Pixel { red: 242, green: 140, blue: 40 };
const WIDE: LogicalSize = LogicalSize { width: 1280.0, height: 800.0 };
const STYLES: [BarStyle; 2] = [BarStyle::Premium, BarStyle::Console];

/// A three-minute recording with 18 seconds cut out and a text span over
/// the mark of 68 to 78 seconds.
fn document() -> (Document, MarkId) {
    let mut document = Document::new_video(1920, 1080, 185_000).expect("a video");
    document.cut(20_000, 38_000).expect("a cut");
    let bounds = StillRect { left: 100.0, top: 100.0, right: 400.0, bottom: 140.0 };
    let text = MarkKind::Text { bounds, text: "Pick CSV, then click Export".to_owned(), plate: true, wrap: None };
    let span = TimeSpan::new(68_000, 78_000, 185_000);
    let id = document.add_with_span(text, INK, 20.0, span).expect("a mark");
    (document, id)
}

fn video_view(silent: bool, replace_offered: bool) -> EditorView {
    EditorView::restored_video(&EditorState::default(), (1920, 1080), 96, VideoView::editing((960, 540), silent, replace_offered))
}

fn draw(device: &RenderDevice, view: &mut EditorView, document: &Document, (tag, style): (&str, BarStyle), size: LogicalSize) -> Vec<u8> {
    let look = EditorLook {
        palette: &Palette::CORRIDOR,
        instrument: &InstrumentPalette::new(Palette::CORRIDOR),
        style,
        catalog: Catalog::bundled(tag).expect("bundled"),
    };
    let scene = EditorScene { document, base: BaseStill { key: 1, size: document.size(), bgra: &[], scale: 1.0 } };
    let drawn = device.draw_pixels(size.width as u32, 96, |context| draw_snap_editor(context, look, view, size, &scene));
    drawn.expect("drawn").bytes().to_vec()
}

fn targets(view: &EditorView) -> Vec<EditorTarget> {
    view.hits.iter().map(|(_, target)| *target).collect()
}

fn place_of(view: &EditorView, wanted: EditorTarget) -> LogicalRect {
    view.hits.iter().find(|(_, target)| *target == wanted).map(|(bounds, _)| *bounds).expect("drawn")
}

fn bgra(colour: Color) -> [u8; 4] {
    let byte = |channel: f32| (channel * 255.0).round() as u8;
    [byte(colour.blue), byte(colour.green), byte(colour.red), 255]
}

/// The pixel at `(x, y)` of a picture `side` across.
fn at(picture: &[u8], side: u32, (x, y): (u32, u32)) -> [u8; 4] {
    let start = ((y * side + x) * 4) as usize;
    [picture[start], picture[start + 1], picture[start + 2], picture[start + 3]]
}

/// How many pixels of `area` of a picture `side` across are `colour`.
fn count(picture: &[u8], side: u32, area: LogicalRect, colour: [u8; 4]) -> usize {
    let mut found = 0;
    for y in area.top as u32..area.bottom as u32 {
        for x in area.left as u32..area.right as u32 {
            found += usize::from(at(picture, side, (x, y)) == colour);
        }
    }
    found
}

#[test]
fn a_video_draws_the_rail_of_four_tools_the_transport_and_only_done_on_the_strip() {
    let device = RenderDevice::new().expect("a render device");
    for tag in offered_languages() {
        for style in STYLES {
            for size in [VIDEO_MINIMUM, WIDE] {
                let ((document, _), mut view) = (document(), video_view(false, true));
                draw(&device, &mut view, &document, (tag, style), size);
                let found = targets(&view);
                let tools: Vec<EditorTool> = found.iter().filter_map(|target| if let EditorTarget::Tool(tool) = target { Some(*tool) } else { None }).collect();
                let which = format!("{tag} {style:?} {size:?}");
                assert_eq!(tools, [EditorTool::Select, EditorTool::Text, EditorTool::Hide, EditorTool::Crop], "{which}");
                for part in [TransportPart::FrameBack, TransportPart::PlayPause, TransportPart::FrameForward, TransportPart::Mute, TransportPart::MarkStart, TransportPart::MarkEnd] {
                    assert!(found.contains(&EditorTarget::Transport(part)), "{which}: {part:?}");
                }
                assert!(!found.contains(&EditorTarget::Transport(TransportPart::Cut)), "{which}: Cut waits for both points");
                assert!(!found.contains(&EditorTarget::Copy) && !found.contains(&EditorTarget::SaveAs), "{which}: Save as... is in Done's menu");
                assert!(found.contains(&EditorTarget::Done) && found.contains(&EditorTarget::DoneMenu), "{which}");
            }
        }
    }
}

#[test]
fn a_recording_with_no_sound_has_no_mute_to_press_and_cut_answers_once_both_points_are_set() {
    let device = RenderDevice::new().expect("a render device");
    let ((document, _), mut view) = (document(), video_view(true, true));
    draw(&device, &mut view, &document, ("en", BarStyle::Premium), WIDE);
    assert!(!targets(&view).contains(&EditorTarget::Transport(TransportPart::Mute)), "silent: the toggle is off");
    let points = view.video.as_mut().expect("a video");
    (points.cut_in, points.cut_out) = (Some(90_000), Some(102_000));
    draw(&device, &mut view, &document, ("en", BarStyle::Premium), WIDE);
    assert!(targets(&view).contains(&EditorTarget::Transport(TransportPart::Cut)));
    let points = view.video.as_mut().expect("a video");
    points.cut_out = Some(80_000);
    draw(&device, &mut view, &document, ("en", BarStyle::Premium), WIDE);
    assert!(!targets(&view).contains(&EditorTarget::Transport(TransportPart::Cut)), "an out before the in is no cut");
}

#[test]
fn at_the_minimum_width_in_every_language_the_transport_s_parts_stay_apart_and_inside_the_window() {
    let device = RenderDevice::new().expect("a render device");
    for tag in offered_languages() {
        for style in STYLES {
            let ((document, _), mut view) = (document(), video_view(false, true));
            let points = view.video.as_mut().expect("a video");
            (points.cut_in, points.cut_out) = (Some(90_000), Some(102_000));
            draw(&device, &mut view, &document, (tag, style), VIDEO_MINIMUM);
            let part = |part| place_of(&view, EditorTarget::Transport(part));
            let (back, play, forward) = (part(TransportPart::FrameBack), part(TransportPart::PlayPause), part(TransportPart::FrameForward));
            let (mute, cut) = (part(TransportPart::Mute), part(TransportPart::Cut));
            let which = format!("{tag} {style:?}");
            assert!(back.right <= play.left && play.right <= forward.left, "{which}");
            assert!(forward.right <= mute.left, "{which}: the centred parts end at {}, mute starts at {}", forward.right, mute.left);
            assert!(mute.right <= cut.left && cut.right <= VIDEO_MINIMUM.width - 15.9, "{which}: Cut ends at {}", cut.right);
            let (start, end) = (part(TransportPart::MarkStart), part(TransportPart::MarkEnd));
            assert!(mute.right <= start.left && start.right <= end.left && end.right <= cut.left, "{which}: the mark buttons lie between Mute and Cut: {start:?} {end:?}");
            assert_eq!((back.left + forward.right) / 2.0, (53.0 + VIDEO_MINIMUM.width) / 2.0, "{which}: centred in the dock");
        }
    }
}

#[test]
fn a_selected_range_draws_its_handles_and_a_cut_pill_that_answers_as_cut_and_an_empty_bar_draws_neither() {
    let device = RenderDevice::new().expect("a render device");
    let palette = &Palette::CORRIDOR;
    let (document, _) = document();
    let side = WIDE.width as u32;
    let mut view = video_view(false, true);
    let empty = draw(&device, &mut view, &document, ("en", BarStyle::Premium), WIDE);
    assert!(targets(&view).contains(&EditorTarget::Bar), "the bar answers on its own");
    assert!(!targets(&view).iter().any(|target| matches!(target, EditorTarget::RangeEnd(_))), "no range: no handle");
    // 90 to 102 s of 185 s over 1195 DIPs from 69: the range starts at x = 650, its handle 646 to 654, the bar 710 high.
    let handle = (647, 721);
    assert_ne!(at(&empty, side, handle), bgra(palette.accent));
    let points = view.video.as_mut().expect("a video");
    (points.cut_in, points.cut_out) = (Some(90_000), Some(102_000));
    let drawn = draw(&device, &mut view, &document, ("en", BarStyle::Premium), WIDE);
    let found = targets(&view);
    assert!(found.contains(&EditorTarget::RangeEnd(ChipEnd::Start)) && found.contains(&EditorTarget::RangeEnd(ChipEnd::End)));
    assert_eq!(at(&drawn, side, handle), bgra(palette.accent), "the start handle's plate");
    let cuts: Vec<LogicalRect> = view.hits.iter().filter(|(_, target)| *target == EditorTarget::Transport(TransportPart::Cut)).map(|(bounds, _)| *bounds).collect();
    assert_eq!(cuts.len(), 2, "the dock's Cut, and the pill over the range");
    let pill = cuts[1];
    assert_eq!((pill.top, pill.bottom), (668.0, 692.0), "24 high, 30 above the timeline's top");
    assert!(pill.left <= 689.0 && 689.0 <= pill.right, "centred on the range: {pill:?}");
    assert_eq!(at(&drawn, side, (pill.left as u32 + 3, 680)), bgra(palette.accent), "the pill is the accent");
}

#[test]
fn the_timeline_shows_the_gap_hatched_the_playhead_in_the_accent_and_the_play_cell_centred() {
    let device = RenderDevice::new().expect("a render device");
    let palette = &Palette::CORRIDOR;
    let (document, _) = document();
    let mut view = video_view(false, true);
    view.set_playback((72_400, false, false), None);
    let side = WIDE.width as u32;
    let picture = draw(&device, &mut view, &document, ("en", BarStyle::Premium), WIDE);
    // The dock runs 658 to 768; its row is 40 and the timeline's ruler, bar and two lanes follow.
    let play = place_of(&view, EditorTarget::Transport(TransportPart::PlayPause));
    assert_eq!((play.left + play.right) / 2.0, (53.0 + 1280.0) / 2.0, "centred in the dock");
    assert_eq!(at(&picture, side, (play.left as u32 + 4, 678)), bgra(palette.accent), "the primary cell is the accent");
    assert_eq!(at(&picture, side, (100, 727)), bgra(palette.surface_pressed), "the bar before the cut");
    // The cut of 20 to 38 s lies between x = 198 and 315: the base ground, crossed by strokes.
    let gap = LogicalRect { left: 202.0, top: 716.0, right: 312.0, bottom: 738.0 };
    let ground = count(&picture, side, gap, bgra(palette.surface_base));
    let strokes = 110 * 22 - ground;
    assert!(ground > 600 && strokes > 150, "the gap is the base ground under strokes: {strokes} stroked, {ground} ground");
    // 72.4 s of 185 s over 1195 DIPs from 69: the line stands at x = 537, under its cap.
    let line = LogicalRect { left: 534.0, top: 714.0, right: 541.0, bottom: 740.0 };
    assert!(count(&picture, side, line, bgra(palette.accent)) >= 26 * 2 - 4, "the playhead's 2 DIP line crosses the bar");
    assert_eq!(at(&picture, side, (537, 700)), bgra(palette.accent), "the cap's middle");
    assert_ne!(at(&picture, side, (532, 699)), bgra(palette.accent), "the cap is a hexagon: its corner is cut");
}

#[test]
fn a_selected_chip_shows_its_handles_while_paused_and_only_its_outline_while_playing() {
    let device = RenderDevice::new().expect("a render device");
    let palette = &Palette::CORRIDOR;
    let (document, id) = document();
    let side = WIDE.width as u32;
    // The chip of 68 to 78 s starts near x = 508; its left handle reaches 3 out from it.
    let ends = LogicalRect { left: 500.0, top: 742.0, right: 520.0, bottom: 752.0 };
    let accent_at_the_start = |selected: bool, playing: bool| {
        let mut view = video_view(false, true);
        if selected {
            view.select_only(id);
        }
        view.set_playback((10_000, playing, false), None);
        let picture = draw(&device, &mut view, &document, ("en", BarStyle::Premium), WIDE);
        count(&picture, side, ends, bgra(palette.accent))
    };
    let (unselected, paused, playing) = (accent_at_the_start(false, false), accent_at_the_start(true, false), accent_at_the_start(true, true));
    assert_eq!(unselected, 0, "a chip not selected has no accent");
    assert!(playing > 0, "the selection is not lost while it plays");
    assert!(paused > playing * 3, "the handle's 8 by 14 fill, against a 1 DIP outline: {paused} against {playing}");
}

#[test]
fn done_s_menu_of_a_video_offers_keep_both_replace_while_it_may_and_save_as_and_a_pick_of_save_as_asks_for_it() {
    let device = RenderDevice::new().expect("a render device");
    for tag in offered_languages() {
        for offered in [true, false] {
            let ((document, _), mut view) = (document(), video_view(false, offered));
            view.menu_open = true;
            draw(&device, &mut view, &document, (tag, BarStyle::Premium), VIDEO_MINIMUM);
            let found = targets(&view);
            assert!(found.contains(&EditorTarget::DoneChoice(EditorDone::Both)), "{tag}");
            assert_eq!(found.contains(&EditorTarget::DoneChoice(EditorDone::Replace)), offered, "{tag}: Replace answers only while it may");
            assert!(found.contains(&EditorTarget::DoneSaveAs) && found.contains(&EditorTarget::DoneNote), "{tag}");
            assert!(place_of(&view, EditorTarget::DoneNote).left >= 0.0, "{tag}: the menu stays inside the window");
            assert!(view.press(Some(EditorTarget::DoneSaveAs)) && view.menu_open, "a press on an item keeps the menu open");
            assert_eq!(view.release(Some(EditorTarget::DoneSaveAs)), EditorOutcome::SaveAs, "{tag}");
            assert!(!view.menu_open, "{tag}: picked, and the menu closes");
        }
    }
}

#[test]
fn the_rail_of_a_video_never_arms_a_tool_it_leaves_off_and_the_strip_dims_the_text_s_parts_with_nothing_selected() {
    let mut view = video_view(false, true);
    assert!(!view.arm(EditorTool::Pen) && view.tool == EditorTool::Select, "a key cannot arm what the rail leaves off");
    assert!(!view.arm(EditorTool::Step) && view.tool == EditorTool::Select);
    assert!(view.arm(EditorTool::Hide) && view.tool == EditorTool::Hide);
    assert!(view.arm(EditorTool::Text) && view.tool == EditorTool::Text);
    assert!(view.arm(EditorTool::Select));
    assert_eq!(view.strip_shown(), EditorTool::Text, "text is the one mark a video can make");
    assert_eq!(video_view(false, true).strip_tool(), EditorTool::Select, "and the strip still reads as Select's: dimmed");
}

/// `document()` with a solid hide over 100 to 110 s and a mosaic over 150 to 160 s.
fn hidden_document() -> (Document, MarkId, MarkId) {
    let (mut document, _) = document();
    let bounds = StillRect { left: 100.0, top: 100.0, right: 400.0, bottom: 140.0 };
    let solid = document.add_with_span(MarkKind::Solid { bounds }, INK, 1.0, TimeSpan::new(100_000, 110_000, 185_000)).expect("a hide");
    let mosaic = document.add_with_span(MarkKind::Mosaic { bounds, block: 20 }, INK, 1.0, TimeSpan::new(150_000, 160_000, 185_000)).expect("a hide");
    (document, solid, mosaic)
}

#[test]
fn a_hide_draws_its_chip_on_the_second_lane_with_a_glyph_for_its_kind_and_the_text_chip_stays_on_the_first() {
    let device = RenderDevice::new().expect("a render device");
    let palette = &Palette::CORRIDOR;
    let (document, solid, mosaic) = hidden_document();
    let side = WIDE.width as u32;
    let mut view = video_view(false, true);
    let picture = draw(&device, &mut view, &document, ("en", BarStyle::Premium), WIDE);
    let (solid_chip, mosaic_chip) = (place_of(&view, EditorTarget::Chip(solid)), place_of(&view, EditorTarget::Chip(mosaic)));
    assert_eq!([solid_chip, mosaic_chip].map(|chip| (chip.top, chip.bottom)), [(754.0, 768.0); 2], "the hide lane of a dock that runs 658 to 768");
    let text = view.hits.iter().find(|(_, target)| matches!(target, EditorTarget::Chip(id) if *id != solid && *id != mosaic)).map(|(bounds, _)| *bounds);
    assert_eq!(text.map(|bounds| (bounds.top, bounds.bottom)), Some((740.0, 754.0)));
    let ink = |chip: LogicalRect| {
        let middle = ((chip.left + chip.right) / 2.0, (chip.top + chip.bottom) / 2.0);
        let glyph = LogicalRect { left: middle.0 - 4.0, top: middle.1 - 4.0, right: middle.0 + 4.0, bottom: middle.1 + 4.0 };
        count(&picture, side, glyph, bgra(palette.text_primary))
    };
    let (filled, checker) = (ink(solid_chip), ink(mosaic_chip));
    assert!(filled >= 20, "a filled square: {filled}");
    assert!(checker > 0 && checker < filled, "a checker is part of the square: {checker} against {filled}");
}

#[test]
fn at_720_by_600_in_both_languages_the_dock_is_110_tall_with_the_hide_lane_at_its_foot_and_the_row_above_it() {
    let device = RenderDevice::new().expect("a render device");
    let (document, solid, _) = hidden_document();
    for tag in offered_languages() {
        for style in STYLES {
            let mut view = video_view(false, true);
            draw(&device, &mut view, &document, (tag, style), VIDEO_MINIMUM);
            let which = format!("{tag} {style:?}");
            let (timeline, chip) = (place_of(&view, EditorTarget::Timeline), place_of(&view, EditorTarget::Chip(solid)));
            assert_eq!((timeline.top, timeline.bottom, timeline.bottom - timeline.top), (498.0, 568.0, 70.0), "{which}");
            assert_eq!((chip.top, chip.bottom), (554.0, 568.0), "{which}: the hide lane is the timeline's last 14");
            assert!(chip.left >= timeline.left && chip.right <= timeline.right, "{which}");
            for part in [TransportPart::FrameBack, TransportPart::PlayPause, TransportPart::Mute, TransportPart::MarkStart, TransportPart::MarkEnd] {
                let bounds = place_of(&view, EditorTarget::Transport(part));
                assert!(bounds.top >= 458.0 && bounds.bottom <= timeline.top, "{which} {part:?}: the row of 40 sits above the timeline: {bounds:?}");
            }
        }
    }
}
