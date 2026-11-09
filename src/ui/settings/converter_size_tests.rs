//! The converter window at its minimum width, at its full height and at its
//! minimum, at 100, 150 and 250 percent, in both languages and both styles:
//! every control inside the window and apart from the others, the rail's search
//! box and rows at the heights each window height gives them, the page clear
//! of the key hints, and a search's hits inside the column. Then at the
//! minimum, the opening size and a large one: the rail and the page following
//! the width, the Tools pages and the density field, and the size kept for the
//! next window.

// -- Crate Imports --
use super::converter_picker_tests::{bounds_of, draw_at, sized, sized_to};
use super::converter_window_tests::{converter_hits, is_scroll_bar, press, type_text};
use super::target::Target;
use super::{SettingsView, test_model};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Rgb8;
use crate::render::{LogicalRect, LogicalSize, RenderDevice};
use crate::ui::converter::{ConverterMemory, ConverterTarget, Side};
use crate::ui::start::converter_core::unit_named;
use crate::ui::start::{Prefill, StartKey, StartModifiers};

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
                        assert!(apart || is_scroll_bar(*target) || is_scroll_bar(*other_target), "{wanted}: {target:?} overlaps {other_target:?}");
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

/// The sizes checked: the minimum, the size the window opens at and a large
/// one, with the rail's column at each, and the scales.
const SIZES: [(f32, f32, f32); 3] = [(560.0, 360.0, 152.0), (680.0, 460.0, 200.0), (1000.0, 700.0, 232.0)];
const SCALES: [u32; 3] = [100, 150, 250];
/// The room between the rail and the page, and the page and the window's edge.
const MARGIN: f32 = 20.0;

/// Whether `target` is one of the rail's.
fn in_rail(target: ConverterTarget) -> bool {
    is_scroll_bar(target)
        || matches!(target, ConverterTarget::Search | ConverterTarget::SearchClear | ConverterTarget::Category(_) | ConverterTarget::Hit(_) | ConverterTarget::Tool(_))
}

fn apart(bounds: &LogicalRect, other: &LogicalRect) -> bool {
    bounds.right <= other.left || other.right <= bounds.left || bounds.bottom <= other.top || other.bottom <= bounds.top
}

#[test]
fn the_rail_and_the_unit_page_follow_the_window_from_the_minimum_to_a_large_size() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for (width, height, rail) in SIZES {
                for percent in SCALES {
                    let wanted = format!("{tag} {style:?} {width} x {height} at {percent}");
                    let mut view = sized_to(tag, style, LogicalSize { width, height });
                    draw_at(&device, &mut view, percent);
                    let hits = converter_hits(&view);
                    for (index, (bounds, target)) in hits.iter().enumerate() {
                        let inside = bounds.left >= 0.0 && bounds.right <= width && bounds.top >= 0.0 && bounds.bottom <= height;
                        assert!(inside, "{wanted}: {target:?} at {bounds:?}");
                        if in_rail(*target) {
                            assert!(bounds.right <= rail, "{wanted}: {target:?} runs past the rail's {rail}");
                        } else if *target != ConverterTarget::Pin {
                            assert!(bounds.left >= rail + MARGIN && bounds.right <= width - MARGIN, "{wanted}: {target:?} leaves the page at {bounds:?}");
                        }
                        for (other, other_target) in &hits[index + 1..] {
                            assert!(apart(bounds, other) || is_scroll_bar(*target) || is_scroll_bar(*other_target), "{wanted}: {target:?} overlaps {other_target:?}");
                        }
                    }
                    let kinds = hits.iter().filter(|(_, target)| matches!(target, ConverterTarget::Category(_))).count();
                    let at_least = if height > 600.0 { 16 } else if height > 400.0 { 10 } else { 8 };
                    assert!(kinds >= at_least, "{wanted}: {kinds} kinds in the rail");

                    let [from, unit, to, to_unit, swap, copy] =
                        [
                            ConverterTarget::Field(Side::From),
                            ConverterTarget::Unit(Side::From),
                            ConverterTarget::Field(Side::To),
                            ConverterTarget::Unit(Side::To),
                            ConverterTarget::Swap,
                            ConverterTarget::Copy,
                        ]
                        .map(|target| bounds_of(&view, target));
                    assert_eq!((from.left, to.left), (rail + MARGIN, rail + MARGIN), "{wanted}: fields start at the page");
                    assert_eq!((unit.right, to_unit.right, copy.right), (width - MARGIN, width - MARGIN, width - MARGIN), "{wanted}: buttons end at the page");
                    assert_eq!((from.right + 12.0, to.right + 12.0), (unit.left, to_unit.left), "{wanted}: a field ends 12 before its button");
                    assert_eq!((from.width(), unit.width()), (to.width(), to_unit.width()), "{wanted}: the rows match");
                    assert!(copy.left <= unit.left, "{wanted}: Copy is as wide as a unit button");
                    assert!(unit.width() >= 132.0 && (width == 560.0) == (unit.width() == 132.0), "{wanted}: buttons stretch with the width: {}", unit.width());
                    assert!(copy.bottom <= height - 36.0, "{wanted}: Copy ends at {} over the key hints", copy.bottom);
                    let page_middle = (rail + MARGIN + width - MARGIN) / 2.0;
                    assert!(((swap.left + swap.right) / 2.0 - page_middle).abs() <= 1.0, "{wanted}: Swap is centred on the page");
                    assert!(swap.top >= from.bottom && swap.bottom <= to.top, "{wanted}: Swap sits between the rows");
                }
            }
        }
    }
}

#[test]
fn the_tools_pages_and_the_density_field_follow_the_window_size() {
    let device = RenderDevice::new().expect("a render device");
    let (points, pixel) = (unit_named("pt").expect("pt"), unit_named("px").expect("px"));
    let answers = [
        Prefill::Colour { rgb: Rgb8::new(242, 140, 40), alpha: 128 },
        Prefill::Bases { value: u64::MAX, base: 10 },
        Prefill::Unit { category: points.category(), from: points, to: Some(pixel), value: 12.0, dpi: Some(9600.0) },
    ];
    for tag in ["en", "fr"] {
        for style in [BarStyle::Premium, BarStyle::Console] {
            for (width, height, rail) in SIZES {
                for percent in [100, 250] {
                    for answer in &answers {
                        let wanted = format!("{tag} {style:?} {width} x {height} at {percent}: {answer:?}");
                        let mut view = sized_to(tag, style, LogicalSize { width, height });
                        assert!(view.converter_prefill(answer), "{wanted}");
                        draw_at(&device, &mut view, percent);
                        let hits = converter_hits(&view);
                        for (index, (bounds, target)) in hits.iter().enumerate() {
                            if in_rail(*target) {
                                assert!(bounds.right <= rail && bounds.bottom <= height, "{wanted}: {target:?} at {bounds:?}");
                            } else if *target != ConverterTarget::Pin {
                                let inside = bounds.left >= rail + MARGIN && bounds.right <= width - MARGIN && bounds.top >= 0.0 && bounds.bottom <= height - 36.0;
                                assert!(inside, "{wanted}: {target:?} at {bounds:?}");
                            }
                            for (other, other_target) in &hits[index + 1..] {
                                assert!(apart(bounds, other) || is_scroll_bar(*target) || is_scroll_bar(*other_target), "{wanted}: {target:?} overlaps {other_target:?}");
                            }
                        }
                        if matches!(answer, Prefill::Unit { .. }) {
                            let (density, copy) = (bounds_of(&view, ConverterTarget::Dpi), bounds_of(&view, ConverterTarget::Copy));
                            assert!(density.right <= copy.left && density.left == rail + MARGIN + 32.0, "{wanted}: the density field starts the line, left of Copy");
                        } else {
                            let rows = hits.iter().filter(|(_, target)| matches!(target, ConverterTarget::Row(_))).count();
                            assert_eq!(rows, if matches!(answer, Prefill::Colour { .. }) { 6 } else { 4 }, "{wanted}");
                            let button = bounds_of(&view, ConverterTarget::RowCopy(0));
                            assert_eq!(button.right, width - MARGIN - 4.0, "{wanted}: the card runs to the page's edge");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn a_search_at_the_opening_size_lists_its_hits_inside_the_wider_column() {
    let device = RenderDevice::new().expect("a render device");
    for tag in ["en", "fr"] {
        let mut view = sized_to(tag, BarStyle::Premium, LogicalSize { width: 680.0, height: 460.0 });
        press(&mut view, StartKey::Find, CONTROL);
        type_text(&mut view, "ang");
        draw_at(&device, &mut view, 100);
        let hits: Vec<_> = converter_hits(&view).into_iter().filter(|(_, target)| matches!(target, ConverterTarget::Hit(_))).collect();
        assert!(hits.len() >= 2, "{tag}: {} hits", hits.len());
        for (bounds, target) in hits {
            let inside = bounds.left >= 0.0 && bounds.right <= 200.0 && bounds.top >= 84.0 && bounds.bottom <= 460.0;
            assert!(inside && bounds.height() <= 38.0, "{tag}: {target:?} at {bounds:?}");
        }
        let search = bounds_of(&view, ConverterTarget::Search);
        assert_eq!(search.right, 192.0, "{tag}: the search box follows the rail's width");
    }
}

#[test]
fn the_tip_of_the_focused_swap_stands_under_swap_wherever_a_resize_puts_it() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized_to("en", BarStyle::Premium, LogicalSize { width: 560.0, height: 400.0 });
    view.set_window_state(true, false);
    view.focus = Some(Target::Converter(ConverterTarget::Swap));
    view.focus_visible = true;
    draw_at(&device, &mut view, 100);
    let before = view.converter_tip().expect("a tip for Swap").anchor;
    assert_eq!(before, bounds_of(&view, ConverterTarget::Swap));
    view.set_size(LogicalSize { width: 680.0, height: 460.0 });
    draw_at(&device, &mut view, 100);
    let after = view.converter_tip().expect("a tip for Swap").anchor;
    assert_eq!(after, bounds_of(&view, ConverterTarget::Swap), "the anchor follows the control");
    assert_ne!(before, after, "and Swap moved");
}

#[test]
fn the_size_the_window_was_left_at_comes_back_with_the_next_window() {
    let large = LogicalSize { width: 1000.0, height: 700.0 };
    let view = sized_to("en", BarStyle::Premium, large);
    let mut memory = view.converter_memory().expect("a memory");
    memory.keep_window_size(LogicalSize { width: 680.0, height: 460.0 }, view.converter_size());
    let reopened = SettingsView::converter_window(test_model::model(), BarStyle::Premium, Catalog::english(), (memory, None));
    assert_eq!(reopened.size, large);
    let fresh = SettingsView::converter_window(test_model::model(), BarStyle::Premium, Catalog::english(), (ConverterMemory::default(), None));
    assert_eq!(fresh.size, LogicalSize { width: 680.0, height: 460.0 }, "a first window opens at the default");
}
