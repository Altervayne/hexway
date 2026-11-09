//! The scroll thumbs of the converter window as the settings view drives them:
//! a drag keeping where the thumb was taken, following the pointer out of the
//! window, clamped at both ends and ended by the release; a press on the track
//! paging one viewport each way; neither selecting a row nor moving the
//! keyboard selection; the picker's thumb behaving the same.

// -- Crate Imports --
use crate::ui::settings::SettingsView;
use crate::ui::settings::converter_picker_tests::{PLAIN, bounds_of, draw_at, open_picker, pointer, sized, unit_of};
use crate::ui::settings::converter_window_tests::converter_hits;
use crate::config::BarStyle;
use crate::render::{LogicalPoint, LogicalRect, RenderDevice};
use crate::ui::converter::{ConverterTarget, ScrollList, Side};
use crate::ui::start::converter_core::CategoryRef;
use crate::ui::start::{StartButton, StartPointerEvent};

fn at(x: f32, y: f32) -> LogicalPoint {
    LogicalPoint { x, y }
}

fn press_at(view: &mut SettingsView, position: LogicalPoint) {
    pointer(view, StartPointerEvent::Moved { position });
    pointer(view, StartPointerEvent::Pressed { position, button: StartButton::Primary, modifiers: PLAIN, touch: false });
}

fn release_at(view: &mut SettingsView, position: LogicalPoint) {
    pointer(view, StartPointerEvent::Released { position, button: StartButton::Primary, modifiers: PLAIN });
}

fn scroll_of(view: &SettingsView, list: ScrollList) -> f32 {
    view.converter.as_ref().and_then(|state| state.list_extent(list)).expect("a list").0
}

fn category(view: &SettingsView) -> CategoryRef {
    view.converter.as_ref().expect("a converter").model.category()
}

/// The thumb and the track of `list`, as drawn.
fn bar(view: &SettingsView, list: ScrollList) -> (LogicalRect, LogicalRect) {
    (bounds_of(view, ConverterTarget::Thumb(list)), bounds_of(view, ConverterTarget::Track(list)))
}

fn near(left: f32, right: f32) -> bool {
    (left - right).abs() <= 1.5
}

#[test]
fn a_drag_keeps_the_thumb_under_the_pointer_where_it_was_grabbed() {
    let device = RenderDevice::new().expect("a render device");
    for style in [BarStyle::Premium, BarStyle::Console] {
        for grab in [0.02, 0.5, 0.98] {
            let mut view = sized("en", style, 400.0);
            draw_at(&device, &mut view, 100);
            let (thumb, _) = bar(&view, ScrollList::Rail);
            let x = (thumb.left + thumb.right) / 2.0;
            let y = thumb.top + thumb.height() * grab;
            let kind = category(&view);
            press_at(&mut view, at(x, y));
            pointer(&mut view, StartPointerEvent::Moved { position: at(x, y + 60.0) });
            draw_at(&device, &mut view, 100);
            let (moved, _) = bar(&view, ScrollList::Rail);
            assert!(near(moved.top + moved.height() * grab, y + 60.0), "{style:?} grab {grab}: the thumb is under the pointer");
            assert_eq!(category(&view), kind, "scrolling by drag selects nothing");
        }
    }
}

#[test]
fn a_drag_follows_the_pointer_out_of_the_window_clamps_at_both_ends_and_ends_on_release() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 400.0);
    draw_at(&device, &mut view, 100);
    let (thumb, _) = bar(&view, ScrollList::Rail);
    let (x, y) = ((thumb.left + thumb.right) / 2.0, (thumb.top + thumb.bottom) / 2.0);
    let limit = view.converter.as_ref().and_then(|state| state.list_extent(ScrollList::Rail)).expect("a list").1;
    assert!(limit > 0.0, "the rail overflows the minimum height");
    press_at(&mut view, at(x, y));
    pointer(&mut view, StartPointerEvent::Moved { position: at(-400.0, 9000.0) });
    assert_eq!(scroll_of(&view, ScrollList::Rail), limit, "far below the window, the foot");
    pointer(&mut view, StartPointerEvent::Moved { position: at(900.0, -9000.0) });
    assert_eq!(scroll_of(&view, ScrollList::Rail), 0.0, "far above it, the top");
    pointer(&mut view, StartPointerEvent::Moved { position: at(x, y + 40.0) });
    let held = scroll_of(&view, ScrollList::Rail);
    assert!(held > 0.0 && held < limit);
    release_at(&mut view, at(-50.0, 9000.0));
    assert_eq!(view.pressed, None, "the release anywhere lets go");
    pointer(&mut view, StartPointerEvent::Moved { position: at(x, y + 200.0) });
    assert_eq!(scroll_of(&view, ScrollList::Rail), held, "a later move drags nothing");
}

#[test]
fn a_press_on_the_track_pages_one_viewport_each_way_and_a_press_on_the_thumb_selects_no_row() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 400.0);
    draw_at(&device, &mut view, 100);
    let (thumb, track) = bar(&view, ScrollList::Rail);
    let x = (thumb.left + thumb.right) / 2.0;
    let (kind, focus) = (category(&view), view.focus);
    let limit = view.converter.as_ref().and_then(|state| state.list_extent(ScrollList::Rail)).expect("a list").1;
    let page = track.height();
    assert!(limit > 0.0 && page > 0.0);

    press_at(&mut view, at(x, track.bottom - 2.0));
    release_at(&mut view, at(x, track.bottom - 2.0));
    draw_at(&device, &mut view, 100);
    assert!(near(scroll_of(&view, ScrollList::Rail), page.min(limit)), "one viewport on");
    let (thumb, _) = bar(&view, ScrollList::Rail);
    assert!(thumb.top > track.top + 2.0, "the thumb moved down");

    press_at(&mut view, at(x, track.top + 1.0));
    release_at(&mut view, at(x, track.top + 1.0));
    draw_at(&device, &mut view, 100);
    assert_eq!(scroll_of(&view, ScrollList::Rail), 0.0, "and one back, to the top");

    let (thumb, _) = bar(&view, ScrollList::Rail);
    let middle = at(x, (thumb.top + thumb.bottom) / 2.0);
    press_at(&mut view, middle);
    release_at(&mut view, middle);
    assert_eq!((category(&view), view.focus), (kind, focus), "no row was chosen and the focus stayed");
    assert_eq!(scroll_of(&view, ScrollList::Rail), 0.0, "a press on the thumb alone scrolls nothing");
}

#[test]
fn a_list_that_does_not_overflow_has_no_thumb_and_no_track() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 4000.0);
    draw_at(&device, &mut view, 100);
    let thumbs = converter_hits(&view).into_iter().filter(|(_, hit)| matches!(hit, ConverterTarget::Thumb(_) | ConverterTarget::Track(_)));
    assert_eq!(thumbs.count(), 0);
}

#[test]
fn the_pickers_thumb_drags_and_pages_like_the_rails_without_picking_a_unit() {
    let device = RenderDevice::new().expect("a render device");
    let mut view = sized("en", BarStyle::Premium, 400.0);
    open_picker(&device, &mut view, Side::From, 100);
    let unit = unit_of(&view, Side::From);
    let (thumb, track) = bar(&view, ScrollList::Picker);
    let limit = view.converter.as_ref().and_then(|state| state.list_extent(ScrollList::Picker)).expect("a list").1;
    assert!(limit > 0.0, "the length units overflow the sheet");
    let x = (thumb.left + thumb.right) / 2.0;
    let y = (thumb.top + thumb.bottom) / 2.0;

    press_at(&mut view, at(x, y));
    pointer(&mut view, StartPointerEvent::Moved { position: at(x, y + 30.0) });
    draw_at(&device, &mut view, 100);
    let (moved, _) = bar(&view, ScrollList::Picker);
    assert!(near(moved.top + moved.height() / 2.0, y + 30.0), "the thumb stays under the pointer");
    pointer(&mut view, StartPointerEvent::Moved { position: at(-300.0, -9000.0) });
    assert_eq!(scroll_of(&view, ScrollList::Picker), 0.0, "clamped at the top, outside the window");
    release_at(&mut view, at(x, y));
    assert_eq!(view.pressed, None);
    assert!(view.converter.as_ref().is_some_and(|state| state.picker_side().is_some()), "the sheet stays open");
    assert_eq!(unit_of(&view, Side::From), unit, "no unit was picked");

    draw_at(&device, &mut view, 100);
    press_at(&mut view, at(x, track.bottom - 2.0));
    release_at(&mut view, at(x, track.bottom - 2.0));
    draw_at(&device, &mut view, 100);
    let paged = scroll_of(&view, ScrollList::Picker);
    assert!(near(paged, track.height().min(limit)), "one viewport on from the top");
    assert_eq!(unit_of(&view, Side::From), unit, "paging picks nothing");
}
