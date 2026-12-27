//! The dock's row at every width and scale: its cells alike and on whole
//! device pixels, the plate centred and clear of the screen's sides, each
//! size step and what folds after them, in order, with the app in front never
//! folded, and a pointer landing in the cell it is over.

// -- Crate Imports --
use super::lay::DockSlot;
use super::metrics::{IconStep, back_plate_rect, tile_rect};
use crate::config::{BarAlignment, BarForm, BarPart, BarStyle, BarWidth, DockEdge, StartButtonSearch, WindowButtons};
use crate::render::{DpiScale, LogicalPoint, LogicalRect};
use crate::ui::bar::{Bar, BarSpec};
use crate::ui::bar::layout::{BarLayout, LayoutModule, TrayFit, lay_out_zones};
use crate::ui::bar::layout_tests::{STYLES, bar_size, inside, spec};
use crate::ui::bar::pointer::PointerEvent;
use crate::ui::bar::spec::ModuleKind;
use crate::ui::bar::window_list::{FitMode, OVERFLOW_KEY, WindowListInput, WindowSlot};
use crate::ui::bar::window_list_pointer_tests::{centre, slot, view};

const LENGTHS: [f32; 3] = [1366.0, 1920.0, 2560.0];
const SCALES: [u32; 4] = [96, 120, 144, 192];
/// An app is kept on the dock.
const KEPT: bool = true;

pub(in crate::ui::bar) fn dock_spec(style: BarStyle) -> BarSpec {
    BarSpec {
        part: BarPart::Dock,
        alignment: BarAlignment::Centred,
        start_search: StartButtonSearch::Off,
        show_desktop: false,
        ..spec(DockEdge::Bottom, BarForm::Islands, style, 88.0, BarWidth::Slim)
    }
}

/// An app with `windows` windows, kept on the dock or not.
fn app(key: u64, pinned: bool, windows: usize) -> WindowSlot {
    WindowSlot { pinned, windows, ..slot(key, "App") }
}

fn input(slots: &[WindowSlot]) -> WindowListInput {
    WindowListInput {
        keys: slots.iter().map(|slot| slot.key).collect(),
        children: vec![Vec::new(); slots.len()],
        mode: Some(FitMode::Icons),
        hives: 0,
        dock: slots.iter().map(DockSlot::of).collect(),
    }
}

fn lay(slots: &[WindowSlot], length: f32) -> BarLayout {
    let look = dock_spec(BarStyle::Premium);
    let module = |kind| LayoutModule { kind, interactive: true };
    let start = [module(ModuleKind::StartButton), module(ModuleKind::WindowList)];
    lay_out_zones(&look, bar_size(&look, length, 1080.0), [&start, &[], &[]], &input(slots), TrayFit::default())
}

/// The slots' keys along the row; Start's is zero.
fn row(layout: &BarLayout) -> Vec<u64> {
    layout.elements.iter().map(|element| element.path.item).collect()
}

fn step_of(layout: &BarLayout) -> IconStep {
    layout.dock_plate().expect("a plate").1
}

/// `count` apps kept on the dock, all closed.
fn closed(count: u64) -> Vec<WindowSlot> {
    (1..=count).map(|key| app(key, KEPT, 0)).collect()
}

/// How many cells a row with Start and one separator holds at `step`.
fn holds(length: f32, step: IconStep) -> u64 {
    ((length - 32.0 - 10.0 - 17.0) / (step.icon() + 8.0)).floor() as u64 - 1
}

#[test]
fn the_plate_follows_the_icon_and_the_band_does_not() {
    for (count, step, height, radius) in [(5, IconStep::Large, 71.0, 21.0), (23, IconStep::Medium, 67.0, 20.0), (25, IconStep::Small, 63.0, 19.0)] {
        let layout = lay(&closed(count), 1366.0);
        let (plate, shown) = layout.dock_plate().expect("a plate");
        assert_eq!((shown, plate.height(), step.plate_radius()), (step, height, radius));
        assert_eq!(plate.bottom, 120.0, "8 off the screen's edge under an overhang of 40 on a band of 88");
    }
}

#[test]
fn cells_are_alike_on_whole_pixels_and_never_overlap_at_every_scale() {
    for dots in SCALES {
        let scale = DpiScale::from_dots_per_inch(dots);
        for length in LENGTHS {
            for count in [3, 21, 23, 40] {
                let mut slots = closed(count);
                slots.extend([app(90, false, 1), app(91, false, 2)]);
                let layout = lay(&slots, length);
                let (plate, step) = layout.dock_plate().expect("a plate");
                let label = format!("{dots} {length} n{count}");
                assert!(plate.left >= 16.0 && plate.right <= length - 16.0, "{label}: clear of the sides");
                assert!(((plate.left + plate.right) / 2.0 - length / 2.0).abs() <= 2.0, "{label}: centred");
                let whole = |side: f32| (side * dots as f32 / 96.0).fract() == 0.0;
                assert!(whole(step.icon()) && whole(step.standing_icon()), "{label}: an icon is never resampled");
                let pixels = |rect: LogicalRect| {
                    let snapped = scale.snap_rect(rect);
                    (scale.logical_to_physical(snapped.width()), scale.logical_to_physical(snapped.height()))
                };
                let first = layout.elements[0].visual;
                for element in &layout.elements {
                    let (column, tile) = (element.visual, tile_rect(element.visual, step));
                    assert!(inside(column, plate) && inside(tile, column) && inside(back_plate_rect(column, step), column), "{label}");
                    assert_eq!(pixels(column).0, pixels(first).0, "{label}: cells alike");
                    assert_eq!(pixels(tile), pixels(tile_rect(first, step)), "{label}: icons alike");
                }
                let apart = layout.elements.windows(2).all(|pair| pair[0].visual.right <= pair[1].visual.left);
                assert!(apart, "{label}: nothing overlaps");
            }
        }
    }
}

#[test]
fn icons_step_down_before_anything_folds_at_every_width() {
    for length in LENGTHS {
        let most = IconStep::ALL.map(|step| holds(length, step));
        for (at, step) in IconStep::ALL.into_iter().enumerate() {
            let layout = lay(&closed(most[at]), length);
            assert_eq!((step_of(&layout), row(&layout).len() as u64), (step, most[at] + 1), "{length} {step:?}: full, whole");
        }
        for (at, next) in [(0, IconStep::Medium), (1, IconStep::Small)] {
            let layout = lay(&closed(most[at] + 1), length);
            assert_eq!(step_of(&layout), next, "{length}: one more steps down");
            assert!(!row(&layout).contains(&OVERFLOW_KEY), "{length}");
        }
        let folded = lay(&closed(most[2] + 1), length);
        let shown = row(&folded);
        assert_eq!((step_of(&folded), shown.last()), (IconStep::Small, Some(&OVERFLOW_KEY)), "{length}: then it folds");
        assert_eq!(shown.len() as u64, most[2] + 1, "{length}: the tile takes a cell of its own");
    }
}

#[test]
fn closed_apps_fold_first_then_kept_ones_then_the_rest_each_from_the_end() {
    for length in LENGTHS {
        let most = holds(length, IconStep::Small);
        // Enough of each that every pass is needed.
        let mut slots: Vec<WindowSlot> = (0..most).map(|at| app(100 + at, KEPT, usize::from(at % 2 == 0))).collect();
        slots.extend((0..most).map(|at| app(500 + at, false, 1)));
        let shown = row(&lay(&slots, length));
        assert!(shown.iter().all(|key| !(100..500).contains(key)), "{length}: closed and kept ones are gone before the rest: {shown:?}");
        let rest: Vec<u64> = shown.iter().copied().filter(|key| (500..900).contains(key)).collect();
        let first: Vec<u64> = (500..500 + rest.len() as u64).collect();
        assert_eq!(rest, first, "{length}: the last of the rest go first");

        // Room for the open ones once the closed ones went.
        let mut some: Vec<WindowSlot> = (0..most).map(|at| app(100 + at, KEPT, usize::from(at % 2 == 0))).collect();
        some.extend((0..4).map(|at| app(500 + at, false, 1)));
        let shown = row(&lay(&some, length));
        let opened = |key: &u64| !(100..500).contains(key) || (key - 100).is_multiple_of(2);
        let closed_left: Vec<u64> = shown.iter().copied().filter(|key| !opened(key) && *key != OVERFLOW_KEY).collect();
        assert!(closed_left.iter().enumerate().all(|(at, key)| *key == 101 + 2 * at as u64), "{length}: from the end: {closed_left:?}");
        let open_kept = some.iter().filter(|slot| slot.pinned && slot.windows > 0).all(|slot| shown.contains(&slot.key));
        assert!(open_kept && (500..504).all(|key| shown.contains(&key)), "{length}: every open app stays");
    }
}

#[test]
fn the_app_in_front_hives_and_hexway_s_own_windows_stay_on_the_row() {
    let face = crate::ui::bar::hives::HiveFace { monogram: "WG".to_owned(), glyph: None, color: None, segments: Vec::new(), count: None, changed: false };
    for length in LENGTHS {
        for (pinned, windows) in [(true, 1), (true, 0), (false, 1)] {
            let mut slots = vec![
                WindowSlot { hive: Some(face.clone()), windows: 0, ..slot(2, "Hive") },
            ];
            slots.extend((10..200).map(|key| app(key, key < 100, 1)));
            slots.push(WindowSlot { front: true, ..app(300, pinned, windows) });
            slots.push(WindowSlot { own: true, ..slot(1, "Settings") });
            let layout = lay(&slots, length);
            let shown = row(&layout);
            assert!([0, 1, 2, 300, OVERFLOW_KEY].iter().all(|key| shown.contains(key)), "{length} {pinned} {windows}: {shown:?}");
            assert_eq!(shown[..2], [0, 2], "{length}: Start, then the hives");
            assert_eq!(shown.last(), Some(&1), "{length}: Hexway's own windows last");
        }
    }
    // A screen with no room for any of it still gets a row that fits.
    let hives: Vec<WindowSlot> = (1..60).map(|key| WindowSlot { hive: Some(face.clone()), ..slot(key, "Hive") }).collect();
    let layout = lay(&hives, 800.0);
    let (plate, _) = layout.dock_plate().expect("a plate");
    assert!(plate.left >= 16.0 && plate.right <= 784.0 && row(&layout).contains(&OVERFLOW_KEY));
}

#[test]
fn a_line_parts_start_the_hives_the_kept_apps_and_the_others() {
    let kept = [app(1, KEPT, 0), app(2, KEPT, 1)];
    let line_count = |slots: &[WindowSlot]| lay(slots, 1920.0).separators.len();
    assert_eq!(line_count(&[]), 0, "Start alone");
    assert_eq!(line_count(&kept), 1);
    let mixed = [kept[0].clone(), app(3, false, 1), kept[1].clone(), app(4, false, 1)];
    let layout = lay(&mixed, 1920.0);
    assert_eq!(layout.separators.len(), 2);
    let after = layout.elements.iter().find(|element| element.path.item == 2).expect("the last kept app").visual.right;
    let line = layout.separators[1];
    assert_eq!((line.center.x, line.length), (after + 8.5, 40.0), "after the last kept app, wherever a drag left it");
    assert_eq!(line.center.y, 120.0 - 14.0 - 24.0, "level with the icons' middle");
}

#[test]
fn a_pointer_lands_in_the_cell_it_is_over_down_to_the_screen_s_edge() {
    for style in STYLES {
        for length in LENGTHS {
            let look = dock_spec(style);
            let mut bar = Bar::new(look, crate::locale::Catalog::english());
            let slots: Vec<WindowSlot> = (1..60).map(|key| app(key, key < 30, 1)).collect();
            bar.set_window_list(view(slots, WindowButtons::Icons));
            bar.bar_size = bar_size(&look, length, 1080.0);
            lay_again(&mut bar);
            for element in bar.layout.elements.clone() {
                let visual = element.visual;
                for x in [visual.left + 0.5, (visual.left + visual.right) / 2.0, visual.right - 0.5] {
                    for y in [visual.top + 0.5, visual.bottom - 0.5, 127.5] {
                        bar.on_mouse(PointerEvent::Moved { position: LogicalPoint { x, y } });
                        assert_eq!(bar.interaction.hovered, Some(element.path), "{style:?} {length} at {x} {y}");
                    }
                }
            }
            let (plate, _) = bar.layout.dock_plate().expect("a plate");
            let middle = (plate.left + plate.right) / 2.0;
            for (x, y) in [(middle, plate.top - 1.0), (plate.left - 1.0, 80.0), (plate.right + 1.0, 80.0), (middle, 20.0)] {
                bar.on_mouse(PointerEvent::Moved { position: LogicalPoint { x, y } });
                assert_eq!(bar.interaction.hovered, None, "{style:?} {length}: off the plate");
            }
        }
    }
}

/// A dock 1366 long whose closed apps, among the open ones, are folded.
fn crowded() -> Bar {
    let look = dock_spec(BarStyle::Premium);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    let slots: Vec<WindowSlot> = (1..=40).map(|key| app(key, KEPT, usize::from(key % 2 == 1))).collect();
    bar.set_window_list(view(slots, WindowButtons::Icons));
    bar.bar_size = bar_size(&look, 1366.0, 1080.0);
    lay_again(&mut bar);
    bar
}

fn lay_again(bar: &mut Bar) {
    let start = bar.modules_for(crate::ui::bar::layout::Zone::Start);
    bar.layout = lay_out_zones(&bar.spec, bar.bar_size, [&start, &[], &[]], &bar.window_list_input(), TrayFit::default());
}

#[test]
fn a_drag_keeps_what_is_folded_and_drops_among_the_whole_list() {
    let mut bar = crowded();
    let folded = bar.overflow_slots();
    assert!(folded.contains(&40) && !folded.contains(&39), "closed apps fold from between the open ones");
    let places: Vec<LogicalRect> = bar.layout.elements.iter().map(|element| element.visual).collect();
    let (from, to) = (centre(&bar, 39), centre(&bar, 37));
    bar.on_mouse(PointerEvent::Pressed { position: from });
    let onto = LogicalPoint { x: to.x - 6.0, y: to.y };
    bar.on_mouse(PointerEvent::Moved { position: onto });
    lay_again(&mut bar);
    assert_eq!(bar.overflow_slots(), folded, "nothing folds or comes back under a drag");
    let held: Vec<LogicalRect> = bar.layout.elements.iter().map(|element| element.visual).collect();
    assert_eq!(held, places, "the places hold still");
    let ridden = bar.ridden_rect(&bar.slot_elements()).expect("the icon rides");
    assert!((ridden.left - (places.iter().find(|place| place.contains(from)).expect("its place").left + onto.x - from.x)).abs() < 0.01);
    let dropped = bar.on_mouse(PointerEvent::Released { position: onto }).reorder;
    assert_eq!(dropped, Some((39, 35)), "just after 35, before the folded 36 and the open 37");
}

#[test]
fn the_icons_the_next_frame_draws_are_asked_for_before_it() {
    let look = dock_spec(BarStyle::Premium);
    let mut bar = Bar::new(look, crate::locale::Catalog::english());
    let icon = |key: u64| Some(crate::ui::IconOf::Path(format!("app{key}")));
    let with_icons = |count: u64| view((1..=count).map(|key| WindowSlot { icon: icon(key), ..app(key, KEPT, 1) }).collect(), WindowButtons::Icons);
    let sides = |bar: &Bar| {
        let mut sides: Vec<u32> = bar.wanted_window_icons(DpiScale::from_dots_per_inch(96)).iter().map(|request| request.pixels).collect();
        sides.sort_unstable();
        sides.dedup();
        sides
    };
    bar.set_window_list(with_icons(3));
    assert_eq!(sides(&bar), [28, 32, 36, 40, 44, 48], "every step before the first frame");
    bar.bar_size = bar_size(&look, 1366.0, 1080.0);
    assert_eq!(sides(&bar), [36, 48]);
    bar.set_window_list(with_icons(25));
    assert_eq!(sides(&bar), [28, 40], "the step it goes down to, before it is drawn");
}

#[test]
fn start_and_its_menu_stand_on_the_plate_s_start_and_top() {
    let bar = crowded();
    let (plate, _) = bar.layout.dock_plate().expect("a plate");
    let anchor = bar.start_button_anchor().expect("a Start button");
    assert_eq!((anchor.rect.left, anchor.rect.top, anchor.seam_center), (plate.left, plate.top - 8.0, None));
    assert_eq!(bar.start_menu_anchor(), Some(plate));
    assert_eq!(bar.ground_inset(), plate.top);
    let app = bar.layout.elements.iter().find(|element| element.path.item == 1).expect("an app");
    let over = bar.start_anchor(app.path).expect("an anchor").rect;
    assert_eq!((over.left, over.right, over.top), (app.visual.left, app.visual.right, plate.top - 8.0), "over its own button");
    assert_eq!(Bar::new(spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Premium, 48.0, BarWidth::Slim), crate::locale::Catalog::english()).ground_inset(), 0.0);
}
