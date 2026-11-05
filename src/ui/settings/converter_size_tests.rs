//! The converter window at its full height and at its minimum, at 100, 150
//! and 250 percent, in both languages and both styles: every control inside
//! the window and apart from the others, the rail's search box and rows at
//! the heights each window height gives them, the page clear of the key
//! hints, and a search's hits inside the column.

// -- Crate Imports --
use super::converter_picker_tests::{bounds_of, draw_at, sized};
use super::converter_window_tests::{converter_hits, press, type_text};
use crate::config::BarStyle;
use crate::render::RenderDevice;
use crate::ui::converter::ConverterTarget;
use crate::ui::start::{StartKey, StartModifiers};

const CONTROL: StartModifiers = StartModifiers { shift: false, control: true, alt: false };

/// The window heights, each at the scales checked.
const CASES: [(f32, u32); 6] = [(400.0, 100), (400.0, 150), (400.0, 250), (360.0, 100), (360.0, 150), (360.0, 250)];

#[test]
fn the_rail_and_the_page_fit_at_each_height_scale_language_and_style() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for (height, percent) in CASES {
                let wanted = format!("{tag} {style:?} {height} at {percent}");
                let mut view = sized(tag, style, height);
                draw_at(&device, &mut view, percent);
                let compact = height < 400.0;
                let (search_top, search_height, list_top, row, header) =
                    if compact { (44.0, 28.0, 74.0, 24.0, 20.0) } else { (48.0, 32.0, 84.0, 28.0, 24.0) };
                let search = bounds_of(&view, ConverterTarget::Search);
                assert_eq!((search.top, search.height()), (search_top, search_height), "{wanted}: the search box");
                let mut rows: Vec<_> = converter_hits(&view)
                    .into_iter()
                    .filter(|(_, target)| matches!(target, ConverterTarget::Category(_)))
                    .map(|(bounds, _)| bounds)
                    .collect();
                rows.sort_by(|left, right| left.top.total_cmp(&right.top));
                assert!(rows.len() >= 8, "{wanted}: {} rows", rows.len());
                assert_eq!(rows[0].top, list_top + header, "{wanted}: the first kind sits under the first header");
                let whole = rows.iter().filter(|bounds| (bounds.height() - row).abs() < 0.01).count();
                assert!(whole + 1 >= rows.len() && rows.iter().all(|bounds| bounds.height() <= row + 0.01), "{wanted}: rows of {row}");
                assert!(rows.iter().all(|bounds| bounds.bottom <= height && bounds.top >= list_top), "{wanted}: rows in the list");

                let hits = converter_hits(&view);
                for (index, (bounds, target)) in hits.iter().enumerate() {
                    let inside = bounds.left >= 0.0 && bounds.right <= 560.0 && bounds.top >= 0.0 && bounds.bottom <= height;
                    assert!(inside, "{wanted}: {target:?} at {bounds:?}");
                    for (other, other_target) in &hits[index + 1..] {
                        let apart = bounds.right <= other.left || other.right <= bounds.left || bounds.bottom <= other.top || other.bottom <= bounds.top;
                        assert!(apart, "{wanted}: {target:?} overlaps {other_target:?}");
                    }
                }
                let copy = bounds_of(&view, ConverterTarget::Copy);
                assert!(copy.bottom <= height - 36.0, "{wanted}: Copy ends at {} over the key hints", copy.bottom);
            }
        }
    }
}

#[test]
fn a_search_at_the_minimum_height_lists_its_hits_inside_the_column() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let mut view = sized(tag, BarStyle::Premium, 360.0);
        press(&mut view, StartKey::Find, CONTROL);
        type_text(&mut view, "ang");
        draw_at(&device, &mut view, 100);
        let hits: Vec<_> = converter_hits(&view).into_iter().filter(|(_, target)| matches!(target, ConverterTarget::Hit(_))).collect();
        assert!(hits.len() >= 2, "{tag}: {} hits", hits.len());
        for (bounds, target) in hits {
            let inside = bounds.left >= 0.0 && bounds.right <= 152.0 && bounds.top >= 74.0 && bounds.bottom <= 360.0;
            assert!(inside && bounds.height() <= 38.0, "{tag}: {target:?} at {bounds:?}");
        }
    }
}
