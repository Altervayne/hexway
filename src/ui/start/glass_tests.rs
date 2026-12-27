//! What Start draws on glass, measured on its pixels as it stands on screen,
//! the layers over the base: its text over anything behind, at rest and
//! wherever the pointer is; the glass under the panel and nowhere else, out
//! of the notch's bite too; what opens over it left opaque; and the frame off
//! glass left as it was.

// Submodules.
pub(super) mod sample_tests;

// -- Std Imports --
use std::rc::Rc;

// -- Crate Imports --
use sample_tests::{Lifted, dragging, laid_over, Whole, controls, opened_over, states, whole};
use super::{Start, StartButton, StartModifiers, StartPainter, StartPointerEvent, draw_start_shadow};
use crate::config::{AccountLayout, BarStyle, DockEdge, PanelSide};
use crate::render::theme::{GlassPanel, Palette};
use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
use crate::render::theme::contrast_ratio;
use crate::render::texts_of;
use crate::ui::glass_frame_tests::{Frame, every_glass, faint_beyond, faint_texts, sheet};

fn assert_read(device: &RenderDevice, name: &str, start: &mut Start, glass: &Rc<GlassPanel>, dpi: u32) {
    start.set_glass(Some(glass.clone()));
    let size = start.size;
    let mut painter = Whole(StartPainter { start, palette: &glass.opaque });
    let mut faint = faint_texts(device, &mut painter, size, dpi, glass.palette.text_disabled);
    // In edit mode a label's outline is the first pixel of its words, on glass
    // and off: the edge of a T or an H lies on that line, and is read from the
    // rest of the letter. Every other column is held to the measure.
    faint.retain(|text| !["Tools", "Head"].iter().any(|label| text.starts_with(&format!("{label:?}")) && text.contains(" at 0, ")));
    assert!(faint.is_empty(), "{name}: {faint:#?}");
}

#[test]
fn every_text_of_every_page_reads_over_white_and_over_black() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        for (what, mut start) in states() {
            assert_read(&device, &format!("{name}, {what}"), &mut start, &glass, 96);
        }
    }
}

/// What is written before something opens over it is covered, not read.
#[test]
fn every_text_of_what_opens_over_start_or_is_dragged_reads_over_white_and_over_black() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        for (what, mut under, mut over) in laid_over() {
            let (_, written) = texts_of(|| whole(&device, &mut under, &glass.opaque, Some(&glass), 96));
            // The first frame measures what the menus are fitted by.
            whole(&device, &mut over, &glass.opaque, Some(&glass), 96);
            let size = over.size;
            let mut painter = Whole(StartPainter { start: &mut over, palette: &glass.opaque });
            let faint = faint_beyond(&device, &mut painter, size, 96, (glass.opaque.text_disabled, &written));
            assert!(faint.is_empty(), "{name}, {what}: {faint:#?}");
        }
    }
}

/// Its window has no glass, and lies over anything.
#[test]
fn a_dragged_tile_reads_as_its_own_window_shows_it_and_is_the_same_on_glass_and_off() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        let mut start = dragging(false);
        let size = start.size;
        let faint = faint_texts(&device, &mut Lifted(&start, &glass.opaque), size, 96, glass.palette.text_disabled);
        assert!(faint.is_empty(), "{name}: {faint:#?}");
        let off = Frame::of(&device, &mut Lifted(&start, &glass.opaque), size, 96);
        start.set_glass(Some(glass.clone()));
        assert!(off.rows == Frame::of(&device, &mut Lifted(&start, &glass.opaque), size, 96).rows, "{name}");
    }
}

/// The accent line round the cell a release would drop in, a mark and no text.
#[test]
fn the_mark_where_a_tile_drops_stands_out_over_white_and_over_black() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        let mut start = dragging(false);
        let frame = whole(&device, &mut start, &glass.opaque, Some(&glass), 96);
        let body = start.geometry().body;
        let slot = start.preview_slots().into_iter().find(|slot| slot.item.is_none()).expect("a place to drop in");
        let place = slot.placed.bounds(body.left, body.top);
        let middle = (place.top + place.bottom) / 2.0;
        for behind in [255.0, 0.0] {
            let beside = frame.shown(place.left - 3.0, middle, behind);
            let mark = (0..4).map(|step| contrast_ratio(frame.shown(place.left + step as f32, middle, behind), beside)).fold(1.0, f32::max);
            assert!(mark >= 3.0, "{name} over {behind}: {mark:.2}");
        }
    }
}

/// One control of each kind: a wrong colour, or two plates over each other,
/// shows on any.
#[test]
fn every_text_still_reads_wherever_the_pointer_rests_or_presses() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass().into_iter().filter(|(name, _)| ["frosted-dark", "amber-light"].contains(&name.as_str())) {
        for (index, (what, mut drawn)) in states().into_iter().enumerate() {
            whole(&device, &mut drawn, &glass.opaque, Some(&glass), 96);
            for (target, at) in controls(&drawn) {
                let mut start = states().swap_remove(index).1;
                whole(&device, &mut start, &glass.opaque, Some(&glass), 96);
                start.on_pointer(StartPointerEvent::Moved { position: at });
                assert_read(&device, &format!("{name}, {what}, on {target:?}"), &mut start, &glass, 96);
                start.on_pointer(StartPointerEvent::Pressed {
                    position: at,
                    button: StartButton::Primary,
                    modifiers: StartModifiers::default(),
                    touch: false,
                });
                assert_read(&device, &format!("{name}, {what}, pressing {target:?}"), &mut start, &glass, 96);
            }
        }
    }
}

// #####################
// # The glass's shape #
// #####################

const FLUSH: [Option<DockEdge>; 5] = [None, Some(DockEdge::Bottom), Some(DockEdge::Top), Some(DockEdge::Left), Some(DockEdge::Right)];

fn on(flush: Option<DockEdge>, layout: AccountLayout) -> Start {
    let mut start = states().swap_remove(0).1;
    (start.flush_edge, start.account.layout) = (flush, layout);
    start
}

#[test]
fn the_panel_lies_over_its_glass_and_leaves_its_round_corners_and_the_bite_empty() {
    let device = RenderDevice::new().expect("a render device");
    let (_, glass) = every_glass().swap_remove(1);
    for flush in FLUSH {
        for layout in [AccountLayout::Notch, AccountLayout::InSearch] {
            let mut start = on(flush, layout);
            let frame = whole(&device, &mut start, &glass.opaque, Some(&glass), 144);
            let plate = start.glass_plate();
            let LogicalRect { left, top, right, bottom } = plate.bounds;
            let corners = [
                (left, top, plate.corners.top_left, 1.0, 1.0),
                (right, top, plate.corners.top_right, -1.0, 1.0),
                (left, bottom, plate.corners.bottom_left, 1.0, -1.0),
                (right, bottom, plate.corners.bottom_right, -1.0, -1.0),
            ];
            assert_eq!(corners.iter().filter(|corner| corner.2 == 0.0).count(), if flush.is_some() { 2 } else { 0 }, "{flush:?}");
            for (x, y, radius, across, down) in corners {
                let alpha = frame.pixel(x + across * 1.0, y + down * 1.0)[3];
                assert_eq!(alpha > 0.0, radius == 0.0, "{flush:?}: {alpha} at {x}, {y}");
            }
            assert_eq!(plate.bite.is_some(), layout == AccountLayout::Notch, "{flush:?}, {layout:?}");
            if let Some(bite) = plate.bite {
                // Between the avatar and the rim along the bite, straight down.
                let middle = (bite.left + bite.right) / 2.0;
                assert_eq!(frame.pixel(middle, bite.bottom - 2.0)[3], 0.0, "{flush:?}: the gap round the avatar");
                assert!(frame.pixel(middle, bite.bottom + 3.0)[3] > 0.0, "{flush:?}: the panel under it");
            }
        }
    }
}

#[test]
fn a_shadow_beneath_glass_lies_beside_the_panel_and_never_under_it() {
    const MARGIN: f32 = 60.0;
    let device = RenderDevice::new().expect("a render device");
    let panel = LogicalRect { left: MARGIN, top: MARGIN, right: MARGIN + 400.0, bottom: MARGIN + 300.0 };
    let palette = Palette::CORRIDOR;
    let cast = |under| {
        let drawn = device.draw_pixels_at((520, 420), 96, |context| draw_start_shadow(context, &palette, BarStyle::Premium, panel, (None, under)));
        let bytes = drawn.expect("a shadow").bytes().to_vec();
        move |x: f32, y: f32| bytes[((y as usize) * 520 + x as usize) * 4 + 3]
    };
    let whole = cast(None);
    for flush in FLUSH {
        let cut = cast(Some(flush));
        for (x, y) in [(80.0, 80.0), (260.0, 210.0), (62.0, 200.0), (457.0, 200.0), (260.0, 62.0), (260.0, 357.0)] {
            assert_eq!(cut(x, y), 0, "{flush:?}: at {x}, {y}");
            assert!(whole(x, y) > 0, "a solid Start keeps it at {x}, {y}");
        }
        for (x, y) in [(50.0, 210.0), (470.0, 210.0), (260.0, 370.0)] {
            assert_eq!(cut(x, y), whole(x, y), "{flush:?}: beside it at {x}, {y}");
        }
    }
}

// ########################
// # What stays as it was #
// ########################

#[test]
fn what_opens_over_start_is_drawn_as_it_is_off_glass() {
    use crate::render::LayerPainter;
    let device = RenderDevice::new().expect("a render device");
    let (_, glass) = every_glass().swap_remove(1);
    for (what, mut start, key) in opened_over() {
        let mut layer = |glass_now: Option<&Rc<GlassPanel>>| {
            whole(&device, &mut start, &glass.opaque, glass_now, 96);
            let size = (start.size.width as u32, start.size.height as u32);
            let mut painter = StartPainter { start: &mut start, palette: &glass.opaque };
            device.draw_pixels_at(size, 96, |context| painter.paint_layer(key, context)).expect("a layer").bytes().to_vec()
        };
        let off = layer(None);
        assert!(off.chunks(4).any(|pixel| pixel[3] == 255), "{what}: it has a ground of its own");
        assert!(off == layer(Some(&glass)), "{what}");
    }
}

#[test]
fn a_start_taken_off_glass_draws_what_it_drew_before_it_had_any() {
    let device = RenderDevice::new().expect("a render device");
    let (_, glass) = every_glass().swap_remove(1);
    for (what, mut start) in states() {
        // The first frame measures what the next ones are laid out by.
        whole(&device, &mut start, &glass.opaque, None, 96);
        let before = whole(&device, &mut start, &glass.opaque, None, 96);
        let lit = whole(&device, &mut start, &glass.opaque, Some(&glass), 96);
        let after = whole(&device, &mut start, &glass.opaque, None, 96);
        assert!(before.rows == after.rows && before.rows != lit.rows, "{what}");
    }
}

#[test]
fn a_ground_that_changes_has_every_layer_painted_again_and_the_same_one_none() {
    let mut start = states().swap_remove(0).1;
    let (_, glass) = every_glass().swap_remove(1);
    let clean = |start: &mut Start| (start.motion.page_dirty, start.motion.overlay_dirty, start.motion.menu_dirty) = (false, false, false);
    for (ground, paints) in [(Some(&glass), true), (Some(&glass), false), (None, true), (None, false)] {
        clean(&mut start);
        start.set_glass(ground.cloned());
        assert_eq!([start.motion.page_dirty, start.motion.overlay_dirty, start.motion.menu_dirty], [paints; 3]);
    }
}

#[test]
fn a_chamfered_start_takes_no_glass() {
    let mut start = states().swap_remove(0).1;
    assert!(start.takes_glass());
    start.style = BarStyle::Console;
    assert!(!start.takes_glass());
}

/// Writes Start in every material on both grounds at 100 and 150 percent
/// into the folder `HEXWAY_PICTURES` names.
#[test]
#[ignore = "writes pictures"]
fn start_on_glass_is_written_as_pictures() {
    use crate::ui::bar::{png, wallpaper};
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for dpi in [96, 144] {
        for (name, glass) in every_glass() {
            let mut frames: Vec<Frame> = Vec::new();
            for (what, mut start) in states() {
                match what {
                    "edit" => (start.flush_edge, start.side) = (Some(DockEdge::Bottom), PanelSide::Left),
                    "home" => start.account.layout = AccountLayout::Notch,
                    "all apps" | "results" | "answer" => {}
                    _ => continue,
                }
                whole(&device, &mut start, &glass.opaque, Some(&glass), dpi);
                start.on_pointer(StartPointerEvent::Moved { position: LogicalPoint { x: 60.0, y: 340.0 } });
                frames.push(whole(&device, &mut start, &glass.opaque, Some(&glass), dpi));
            }
            for (_, mut start, _) in opened_over().into_iter().take(2) {
                frames.push(whole(&device, &mut start, &glass.opaque, Some(&glass), dpi));
            }
            for (over, behind) in [("wallpaper", wallpaper as fn(f32, f32) -> [f32; 3]), ("white", |_, _| [255.0; 3]), ("black", |_, _| [0.0; 3])] {
                let (rows, width, height) = sheet(&frames, behind);
                std::fs::write(folder.join(format!("start-{name}-{over}-{}.png", dpi * 100 / 96)), png(&rows, width, height)).expect("written");
            }
        }
    }
}
