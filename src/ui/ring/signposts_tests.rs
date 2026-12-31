//! Signposts as drawn: what a plate says stays in it at every size and in both
//! languages, a tip shows only for what is cut, and each state draws on both
//! grounds in both styles.

// -- Crate Imports --
use super::draw::wants_tip;
use super::draw_tests::{LONG, SIZES, STYLES, drawn_view, face, pixel, solid, stage, view};
use super::keys::number_place;
use super::layout::{Content, cell_bounds, content};
use super::signposts::ring_form;
use super::words::{choose_items, ring_back};
use super::*;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{LogicalRect, RenderDevice, TextStyle};
use crate::ring::Shape as RingShape;

/// `faces` as signposts, as they open.
fn signposts(faces: &[Option<RingFace>], from: f64) -> Layout {
    ring_form(RingShape::Signposts, faces, &[]).layout(None, faces.len(), from)
}

fn holds(outer: &LogicalRect, inner: &LogicalRect) -> bool {
    inner.left >= outer.left - 0.1 && inner.right <= outer.right + 0.1 && inner.top >= outer.top - 0.6 && inner.bottom <= outer.bottom + 0.6
}

#[test]
fn what_a_plate_says_stays_in_it_and_no_two_boxes_cover_each_other() {
    let device = RenderDevice::new().expect("a render device");
    let measurer = device.text_core().measure_context();
    let measure = |text: &str| measurer.measure_text(text, TextStyle::PlateName).width;
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let mut faces: Vec<RingFace> = LONG.iter().map(|name| face(name, None)).collect();
        faces.extend([face("Lock", None), face("WWWWWWWWWWWWWWW", None), choose_items(catalog), ring_back(catalog)]);
        faces.extend([face(LONG[0], Some("Not installed")), face("Blender", Some("Not installed"))]);
        faces.push(RingFace { opens: true, ..face("Captures and films", None) });
        for item in faces {
            for size in SIZES {
                let (stage, shown) = (stage(640.0, 400.0, size), [Some(item.clone())]);
                let cell = &signposts(&shown, 90.0).cells[0];
                let plate = cell_bounds(&stage, cell);
                let boxes: Content = content(&measure, &item, &stage, cell);
                let (last, whole) = boxes.names.split_last().expect("a name");
                let shrunk = boxes.name_size / 13.0;
                assert!(whole.iter().all(|(line, bounds)| measure(line) * shrunk <= bounds.width() + 0.01), "{tag} {}", item.name);
                let mut drawn = vec![boxes.icon, last.1];
                drawn.extend(whole.iter().map(|(_, bounds)| *bounds));
                drawn.extend(boxes.why.iter().map(|(_, bounds)| *bounds));
                if item.opens {
                    drawn.push(boxes.chevron);
                }
                for (at, inner) in drawn.iter().enumerate() {
                    assert!(holds(&plate, inner), "{tag} {} at {size}: {inner:?} in {plate:?}", item.name);
                    for other in &drawn[at + 1..] {
                        let apart = inner.right <= other.left || other.right <= inner.left || inner.bottom <= other.top || other.bottom <= inner.top;
                        assert!(apart, "{tag} {} at {size}", item.name);
                    }
                }
            }
        }
    }
}

#[test]
fn only_a_cut_name_or_reason_gets_a_tip_and_a_comb_cell_always_does() {
    let device = RenderDevice::new().expect("a render device");
    let whole = ["Lock", "Firefox", "Morning setup", "Verrouiller", "Pr\u{e9}lever une couleur"];
    device
        .draw_pixels(8, 96, |context| {
            let wants = |item: RingFace, shape: RingShape| {
                let faces = [Some(item.clone())];
                let cell = ring_form(shape, &faces, &[]).layout(None, 1, 90.0).cells[0];
                wants_tip(context, &item, &stage(640.0, 400.0, 1.0), &cell)
            };
            for name in whole {
                assert!(!wants(face(name, None), RingShape::Signposts), "{name}");
                assert!(wants(face(name, None), RingShape::Comb), "{name}");
            }
            assert!(!wants(face("Blender", Some("Not installed")), RingShape::Signposts));
            let longer = format!("{} on the shared network drive of the whole office", LONG[0]);
            for name in [longer.as_str(), "Ouvrir le dossier des livrables du trimestre du client sur le lecteur partag\u{e9} du bureau"] {
                assert!(wants(face(name, None), RingShape::Signposts), "{name}");
            }
            assert!(wants(face("Blender", Some("Not available on this PC any more")), RingShape::Signposts));
            Ok(())
        })
        .expect("measured");
}

#[test]
fn a_number_stays_clear_of_its_plate_s_icon_and_of_the_other_plates() {
    let faces: Vec<Option<RingFace>> = LONG.iter().map(|name| Some(face(name, None))).collect();
    for size in SIZES {
        let (stage, layout) = (stage(640.0, 400.0, size), signposts(&faces, 0.0));
        for (index, cell) in layout.cells.iter().enumerate() {
            let at = number_place(&stage, cell, 18.0);
            let chip = LogicalRect { left: at.x, right: at.x + 18.0, top: at.y - 9.0, bottom: at.y + 9.0 };
            let icon = content(&|text| text.len() as f32 * 7.0, &face("Lock", None), &stage, cell).icon;
            let clear = |other: &LogicalRect| chip.right <= other.left || other.right <= chip.left || chip.bottom <= other.top + 0.1 || other.bottom <= chip.top + 0.1;
            assert!(clear(&icon), "{size}: {index}");
            for (other, neighbour) in layout.cells.iter().enumerate() {
                assert!(other == index || clear(&cell_bounds(&stage, neighbour)), "{size}: {index} over {other}");
            }
        }
    }
}

#[test]
fn plates_and_spokes_draw_in_their_state_on_both_grounds_and_styles() {
    let device = RenderDevice::new().expect("a render device");
    // One above the hub, one below: both whole in the picture.
    let faces = [Some(face("Lock", None)), Some(face("Blender", Some("Not installed")))];
    let empty = [Some(face("Lock", None)), None];
    let layout = signposts(&faces, 0.0);
    let bare = signposts(&empty, 0.0);
    // At the end of the top plate, on its spoke, and at the end of the bottom.
    let (top, spoke, bottom) = ((270, 200 - 114), (200, 200 - 70), (270, 200 + 114));
    for palette in [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT] {
        for style in STYLES {
            let rest = drawn_view(&device, &palette, style, &view(&faces, &layout));
            assert_eq!(pixel(&rest, top.0, top.1)[3], 255);
            assert_eq!(pixel(&rest, bottom.0, bottom.1), solid(palette.surface_base));
            assert_eq!(pixel(&rest, 2, 2)[3], 0, "nothing round the ring");
            let lit = drawn_view(&device, &palette, style, &RingView { aim: Some(Aim::Slot(0)), ..view(&faces, &layout) });
            assert_eq!(pixel(&lit, top.0, top.1), solid(palette.accent));
            assert_eq!(pixel(&lit, spoke.0, spoke.1), solid(palette.accent), "the spoke lights with its plate");
            assert_ne!(pixel(&rest, spoke.0, spoke.1), solid(palette.accent));
            let off = drawn_view(&device, &palette, style, &RingView { aim: Some(Aim::Slot(1)), ..view(&faces, &layout) });
            assert_eq!(pixel(&off, bottom.0, bottom.1), solid(palette.surface_base), "never lit");
            assert!(off != rest);
            let running = drawn_view(&device, &palette, style, &RingView { aim: Some(Aim::Slot(0)), only: Some(0), ..view(&faces, &layout) });
            assert!(pixel(&running, bottom.0, bottom.1)[3] < 80, "the others fade");
            // An empty slot has its dashed plate and no spoke.
            let hollow = drawn_view(&device, &palette, style, &view(&empty, &bare));
            assert_eq!(pixel(&hollow, bottom.0, bottom.1), solid(palette.surface_base));
            assert_eq!(pixel(&hollow, 200, 200 + 70)[3] / 128, 0);
        }
    }
}

#[test]
fn a_premium_corner_is_rounded_and_a_console_one_cut() {
    let device = RenderDevice::new().expect("a render device");
    let faces = [Some(face("Lock", None))];
    let layout = signposts(&faces, 0.0);
    // The plate's top left corner, and its top right one.
    let (left, right, top) = (200 - 80, 200 + 79, 200 - 114 - 19);
    let drawn = |style| drawn_view(&device, &Palette::CORRIDOR, style, &RingView { aim: Some(Aim::Slot(0)), ..view(&faces, &layout) });
    let (premium, console) = (drawn(BarStyle::Premium), drawn(BarStyle::Console));
    assert!(pixel(&premium, left, top)[3] < 200 && pixel(&premium, right, top)[3] < 200);
    assert!(pixel(&console, left, top)[3] == 0 && pixel(&console, right, top)[3] > 0);
}
