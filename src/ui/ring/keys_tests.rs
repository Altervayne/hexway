//! What a ring draws for the keys and under a second ring: the focus, the
//! numbers, the item named, and the way back.

// -- Crate Imports --
use super::draw::named;
use super::draw_tests::{LONG, SIZES, STYLES, drawn_view, face, inside, pixel, solid, stage, view};
use super::keys::number_middle;
use super::layout::{cell_bounds, content};
use super::trail::trail;
use super::words::ring_back;
use super::*;
use crate::locale::Catalog;
use crate::render::RenderDevice;
use crate::render::theme::Palette;
use crate::ring::Shape as RingShape;

#[test]
fn the_focus_is_an_outline_in_the_text_colour_and_the_numbers_sit_on_the_filled_cells() {
    let device = RenderDevice::new().expect("a render device");
    let faces = [Some(face("Lock", None)), None, Some(face("Blender", Some("Not installed")))];
    let layout = Layout::new(RingShape::Comb, 3, 0.0);
    // On the top cell's left side, and inside it, clear of its content.
    let (side, inside) = ((200 - 42, 200 - 94), (200 - 34, 200 - 94));
    // Beside the digit on each cell's chip.
    let chips: Vec<(u32, u32)> = layout
        .cells
        .iter()
        .map(|cell| ((200.0 + cell.centre.x) as u32 - 7, number_middle(200.0 + cell.centre.y as f32, 1.0) as u32))
        .collect();
    for palette in [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT] {
        for style in STYLES {
            let rest = drawn_view(&device, &palette, style, &view(&faces, &layout));
            let focused = RingView { focus: Some(0), numbers: true, ..view(&faces, &layout) };
            let keys = drawn_view(&device, &palette, style, &focused);
            assert_eq!(pixel(&keys, side.0, side.1), solid(palette.text_primary));
            assert_eq!(pixel(&keys, inside.0, inside.1), pixel(&rest, inside.0, inside.1), "never the accent's fill");
            let same: Vec<bool> = chips.iter().map(|&(x, y)| pixel(&keys, x, y) == pixel(&rest, x, y)).collect();
            assert_eq!(pixel(&keys, chips[0].0, chips[0].1), solid(palette.surface_control));
            assert_eq!(same, [false, true, false], "an empty slot has no number");
        }
    }
}

#[test]
fn a_number_never_covers_its_cell_s_icon_nor_another_cell() {
    for size in SIZES {
        let stage = stage(640.0, 400.0, size);
        for count in 1..=8 {
            let cells = Layout::new(RingShape::Comb, count, 0.0).cells;
            for (index, cell) in cells.iter().enumerate() {
                let (centre, bounds) = (stage.point(cell.centre), cell_bounds(&stage, cell));
                let middle = number_middle(centre.y, size);
                let boxes = content(&|text| text.len() as f32 * 6.0, &face(LONG[0], None), &stage, cell);
                assert!(middle + 9.0 <= boxes.icon.top, "{size}");
                assert!(middle - 9.0 >= bounds.top - 3.0, "{size}");
                let above = cells.iter().enumerate().filter(|&(other, _)| other != index);
                for (_, other) in above {
                    let corners = [-10.0, 10.0].map(|x| (centre.x + x, middle - 9.0));
                    assert!(corners.iter().all(|&(x, y)| !inside(other, &stage, x, y)), "{size}: {count}");
                }
            }
        }
    }
}

#[test]
fn the_item_named_under_the_ring_is_the_aimed_one_or_the_focused_one() {
    let faces = [Some(face("Lock", None)), None, Some(face("Blender", Some("Not installed")))];
    let layout = Layout::new(RingShape::Comb, 3, 0.0);
    let name = |aim, focus| named(&RingView { aim, focus, ..view(&faces, &layout) }).map(|face| face.name.as_str());
    assert_eq!(name(None, Some(2)), Some("Blender"));
    assert_eq!(name(Some(Aim::Slot(0)), None), Some("Lock"));
    assert_eq!(name(Some(Aim::Hub), None), None);
    assert_eq!(name(Some(Aim::Slot(1)), None), None);
    assert_eq!(name(None, None), None);
}

#[test]
fn a_second_ring_keeps_the_first_hub_and_a_trail_in_sight() {
    let device = RenderDevice::new().expect("a render device");
    let back = ring_back(Catalog::english());
    assert_eq!((back.name.as_str(), back.opens), ("Back", false));
    let faces = [Some(back), Some(face("Lock", None))];
    // Back above, so the first ring is there too.
    let layout = Layout::new(RingShape::Comb, 2, 0.0);
    let palette = Palette::CORRIDOR;
    for style in STYLES {
        let alone = drawn_view(&device, &palette, style, &view(&faces, &layout));
        let first = Some(Point::new(140.0, 0.0));
        let second = drawn_view(&device, &palette, style, &RingView { first, ..view(&faces, &layout) });
        let beside = pixel(&second, 200 + 140, 200 + 20);
        assert!(beside[3] > 100 && beside[3] < 255 && pixel(&alone, 200 + 140, 200 + 20)[3] < beside[3], "{beside:?}");
        let inked = (240..300).filter(|&x| pixel(&second, x, 200) == solid(palette.accent)).count();
        assert!((10..40).contains(&inked), "dashes, not a line: {inked}");
    }
    let at = |x, y| LogicalPoint { x, y };
    let dashes = trail(at(0.0, 0.0), at(0.0, 20.0));
    assert_eq!(dashes, [(at(0.0, 0.0), at(0.0, 3.0)), (at(0.0, 9.0), at(0.0, 12.0)), (at(0.0, 18.0), at(0.0, 20.0))]);
    assert!(trail(at(5.0, 5.0), at(5.0, 5.0)).is_empty(), "both rings on one centre");
}
