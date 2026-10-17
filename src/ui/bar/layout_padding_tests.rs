//! The bar's padding rule: telemetry keeps 8 inside its element at both ends,
//! its slots, cells and Wide row parts drawn where the rule puts them;
//! the content at an island's ends stands the plate inset plus 8 from it (12
//! on premium islands, 24 from a console island's point); no content box
//! crosses a round island's corner; and a Wide bar's rows share one column,
//! glyphs centred 20 from the element's side and words from 40.

// -- Crate Imports --
use super::layout::{BarLayout, ContainerKind, IslandShape, LayoutModule, PlacedElement, TrayFit, lay_out_zones};
use super::layout_tests::{TOLERANCE, bar_size, every_spec, inside, lay_out_default};
use super::metrics::ISLAND_RADIUS;
use super::spec::{BarSpec, ModuleKind, Orientation};
use super::window_list::{OVERFLOW_KEY, WindowListInput, slot_icon_rect};
use super::window_list_tests::lay_out_with_list;
use crate::render::LogicalRect;
use crate::ui::widgets::{
    STATUS_WIDE_WORDS, bell_wide_row, chip_parts, glyph_rects, indicator_wide_row, telemetry_cells,
    telemetry_content, telemetry_slot_rects, wide_row_parts,
};

/// The content inset every element keeps along the bar.
const CONTENT_INSET: f32 = 8.0;

/// `rect`'s start and end along the bar of `spec`.
fn along(spec: &BarSpec, rect: LogicalRect) -> (f32, f32) {
    match spec.orientation() {
        Orientation::Horizontal => (rect.left, rect.right),
        Orientation::Vertical => (rect.top, rect.bottom),
    }
}

fn telemetry(layout: &BarLayout) -> &PlacedElement {
    layout.elements.iter().find(|element| element.kind == ModuleKind::Telemetry).expect("telemetry")
}

#[test]
fn telemetry_keeps_8_inside_its_element_at_both_ends_on_every_bar() {
    for spec in every_spec() {
        let layout = lay_out_default(&spec, bar_size(&spec, 1920.0, 1080.0));
        let visual = telemetry(&layout).visual;
        let content = telemetry_content(&spec, visual);
        // A Wide bar's rows fill the element along the bar and keep the inset across.
        let (start, end) = if spec.is_wide() {
            (content.left - visual.left, visual.right - content.right)
        } else {
            let (content_start, content_end) = along(&spec, content);
            let (element_start, element_end) = along(&spec, visual);
            (content_start - element_start, element_end - content_end)
        };
        assert!((start - CONTENT_INSET).abs() < TOLERANCE, "{spec:?}: {start} at the start");
        assert!((end - CONTENT_INSET).abs() < TOLERANCE, "{spec:?}: {end} at the end");
    }
}

#[test]
fn telemetry_draws_its_slots_and_cells_8_inside_its_element() {
    for spec in every_spec() {
        let layout = lay_out_default(&spec, bar_size(&spec, 1920.0, 1080.0));
        let visual = telemetry(&layout).visual;
        if spec.orientation() == Orientation::Horizontal {
            let slots = telemetry_slot_rects(&spec, visual);
            assert_eq!(slots.len(), if spec.is_console() { 3 } else { 2 }, "{spec:?}");
            let (first, last) = (slots[0], slots[slots.len() - 1]);
            assert_eq!((first.left - visual.left, visual.right - last.right), (CONTENT_INSET, CONTENT_INSET), "{spec:?}");
            continue;
        }
        let [cpu, memory] = telemetry_cells(&spec, visual);
        if !spec.is_wide() {
            assert_eq!((cpu.top - visual.top, visual.bottom - memory.bottom), (CONTENT_INSET, CONTENT_INSET), "{spec:?}");
            continue;
        }
        // A Wide row: the label 8 from the side, the meter 52..148, the value from 152 to 8 before the
        // end (216 on a 224 element; console islands stack telemetry across the island's whole inner width).
        assert_eq!((cpu.top, memory.bottom), (visual.top, visual.bottom), "{spec:?}: the rows fill the element");
        for row in [cpu, memory] {
            let parts = wide_row_parts(row);
            let from_side = |rect: LogicalRect| (rect.left - visual.left, rect.right - visual.left);
            assert_eq!(parts.label.left - visual.left, 8.0, "{spec:?}: the label");
            assert_eq!(from_side(parts.meter), (52.0, 148.0), "{spec:?}: the meter");
            assert_eq!(from_side(parts.value), (152.0, visual.width() - 8.0), "{spec:?}: the value");
        }
    }
}

/// An element's content along the bar, where the rule holds it: telemetry's
/// slots or cells, a window button's icon and title. `None` for the others.
fn content_along(spec: &BarSpec, layout: &BarLayout, element: &PlacedElement) -> Option<(f32, f32)> {
    match element.kind {
        ModuleKind::Telemetry => Some(along(spec, telemetry_content(spec, element.visual))),
        ModuleKind::WindowList if element.path.item != OVERFLOW_KEY => {
            let icon = along(spec, slot_icon_rect(element.visual, spec.edge, layout.list_labelled));
            let end = if layout.list_labelled { along(spec, element.visual).1 - CONTENT_INSET } else { icon.1 };
            Some((icon.0, end))
        }
        _ => None,
    }
}

#[test]
fn the_content_at_an_island_s_ends_stands_the_plate_inset_and_8_from_them() {
    // A Wide bar's rows are plates along the bar; their column is pinned below.
    for spec in every_spec().into_iter().filter(|spec| spec.is_islands() && !spec.is_wide()) {
        let layout = lay_out_with_list(&spec, bar_size(&spec, 1920.0, 1080.0), 3);
        let least = if spec.is_console() { 24.0 } else { 12.0 };
        for (index, container) in layout.containers.iter().enumerate() {
            let held: Vec<&PlacedElement> = layout.elements.iter().filter(|element| element.container == index).collect();
            let (Some(first), Some(last)) = (held.first(), held.last()) else {
                continue;
            };
            let (island_start, island_end) = along(&spec, container.bounds);
            if let Some((start, _)) = content_along(&spec, &layout, first) {
                assert!(start - island_start >= least - TOLERANCE, "{spec:?}: {:?} at {}", first.kind, start - island_start);
            }
            if let Some((_, end)) = content_along(&spec, &layout, last) {
                assert!(island_end - end >= least - TOLERANCE, "{spec:?}: {:?} at {}", last.kind, island_end - end);
            }
        }
    }
}

/// Whether every corner of `inner` lies inside `outer`, its corners rounded
/// by `radius`.
fn inside_rounded(inner: LogicalRect, outer: LogicalRect, radius: f32) -> bool {
    let corners = [
        (inner.left, inner.top, outer.left + radius, outer.top + radius),
        (inner.right, inner.top, outer.right - radius, outer.top + radius),
        (inner.left, inner.bottom, outer.left + radius, outer.bottom - radius),
        (inner.right, inner.bottom, outer.right - radius, outer.bottom - radius),
    ];
    inside(inner, outer)
        && corners.iter().all(|&(x, y, centre_x, centre_y)| {
            let toward_x = (x - centre_x) * (centre_x - (outer.left + outer.right) / 2.0).signum();
            let toward_y = (y - centre_y) * (centre_y - (outer.top + outer.bottom) / 2.0).signum();
            toward_x <= 0.0 || toward_y <= 0.0 || toward_x.hypot(toward_y) <= radius + TOLERANCE
        })
}

#[test]
fn no_content_box_crosses_a_round_island_s_corner() {
    let module = |kind| LayoutModule { kind, interactive: kind != ModuleKind::Telemetry };
    let start = [module(ModuleKind::StartButton)];
    let center = [module(ModuleKind::Media)];
    let end = [module(ModuleKind::Telemetry), module(ModuleKind::Clock)];
    for spec in every_spec().into_iter().filter(|spec| spec.is_islands() && !spec.is_console()) {
        let size = bar_size(&spec, 1920.0, 1080.0);
        let layout = lay_out_zones(&spec, size, [&start, &center, &end], &WindowListInput::default(), TrayFit::default());
        let mut checked = 0;
        for element in &layout.elements {
            let container = layout.containers[element.container];
            if !matches!(container.kind, ContainerKind::Island { shape: IslandShape::Round, .. }) {
                continue;
            }
            let content = match element.kind {
                ModuleKind::Telemetry => telemetry_content(&spec, element.visual),
                ModuleKind::Media => chip_parts(&spec, element.visual, layout.media_fit).art,
                _ => continue,
            };
            assert!(inside_rounded(content, container.bounds, ISLAND_RADIUS), "{spec:?}: {:?} {content:?}", element.kind);
            checked += 1;
        }
        assert_eq!(checked, 2, "{spec:?}: telemetry and the media art");
    }
}

#[test]
fn a_wide_bar_s_glyphs_share_one_column_and_their_words_start_at_40() {
    for spec in every_spec().into_iter().filter(BarSpec::is_wide) {
        let row = LogicalRect { left: 8.0, top: 300.0, right: 232.0, bottom: 392.0 };
        let centre = |glyph: LogicalRect| (glyph.left + glyph.right) / 2.0 - row.left;
        for (_, glyph) in glyph_rects(row, &spec) {
            assert_eq!(centre(glyph), 20.0, "the status cluster");
        }
        assert_eq!((STATUS_WIDE_WORDS.0, row.width() - STATUS_WIDE_WORDS.1), (40.0, 8.0), "the status words");
        for (name, (glyph, words)) in [("the bell", bell_wide_row(row)), ("an indicator", indicator_wide_row(row))] {
            assert_eq!(centre(glyph), 20.0, "{name}");
            assert_eq!((words.left - row.left, row.right - words.right), (40.0, 8.0), "{name}'s words");
        }
        let layout = lay_out_with_list(&spec, bar_size(&spec, 1920.0, 1080.0), 3);
        let buttons: Vec<&PlacedElement> =
            layout.elements.iter().filter(|element| element.kind == ModuleKind::WindowList).collect();
        assert!(!buttons.is_empty(), "{spec:?}");
        for button in buttons {
            let icon = slot_icon_rect(button.visual, spec.edge, layout.list_labelled);
            assert_eq!((icon.left + icon.right) / 2.0 - button.visual.left, 20.0, "{spec:?}: a window's icon");
            // The title starts 8 past the icon.
            assert_eq!(icon.right + CONTENT_INSET - button.visual.left, 40.0, "{spec:?}: a window's title");
        }
    }
}
