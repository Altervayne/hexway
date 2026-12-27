//! A hand dragging the dock's icons one place along, frame by frame: an app
//! that is only open, or one of Hexway's own windows, lifts, rides and drops
//! as a kept one does, beside a hive or not, grown under the pointer or not.
//! And one of Hexway's own windows is never offered to a hive.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::lay_tests::dock_spec;
use super::magnifier::Magnify;
use super::magnifier_tests::{dock_of, middle, painted_at, plate, tile_of};
use crate::config::{BarStyle, WindowButtons};
use crate::render::{LayerPainter, LogicalPoint, RenderDevice};
use crate::render::theme::Palette;
use crate::ui::bar::hives::HiveFace;
use crate::ui::bar::pointer::{InputOutcome, PointerEvent};
use crate::ui::bar::veil::BarPainter;
use crate::ui::bar::window_list::WindowSlot;
use crate::ui::bar::window_list_pointer_tests::{slot, view};
use crate::ui::bar::{Bar, MergeTarget};

const LENGTH: (f32, u32) = (1920.0, 96);
const HIVE: u64 = 80;
const SETTINGS: u64 = 90;
/// What a drag moves, in order: a kept app closed, one open, one closed, then
/// two that are only open, and Hexway's own window.
const MOVED: [u64; 6] = [1, 2, 3, 11, 12, SETTINGS];

/// The row of `MOVED`, after a hive when `hive`.
fn mixed(hive: bool) -> Vec<WindowSlot> {
    let app = |key: u64, pinned: bool, windows: usize| WindowSlot { pinned, windows, ..slot(key, "App") };
    let face = HiveFace { monogram: "WG".to_owned(), glyph: None, color: None, segments: Vec::new(), count: None, changed: false };
    let hive = hive.then(|| WindowSlot { hive: Some(face), ..slot(HIVE, "Hive") });
    let apps = [app(1, true, 0), app(2, true, 1), app(3, true, 0), app(11, false, 1), app(12, false, 2)];
    hive.into_iter().chain(apps).chain([WindowSlot { own: true, ..slot(SETTINGS, "Settings") }]).collect()
}

fn dock(device: &RenderDevice, mode: Magnify, hive: bool) -> Bar {
    let mut bar = dock_of(dock_spec(BarStyle::Premium), 0);
    bar.set_window_list(view(mixed(hive), WindowButtons::Icons));
    bar.set_magnify(mode);
    painted_at(device, &mut bar, LENGTH);
    bar
}

/// `event`, then the frame that follows it.
fn sent(device: &RenderDevice, bar: &mut Bar, event: PointerEvent) -> InputOutcome {
    let outcome = bar.on_mouse(event);
    painted_at(device, bar, LENGTH);
    outcome
}

/// Press `key`'s icon and move it `by`, three at a time, as a hand does.
fn carried(device: &RenderDevice, bar: &mut Bar, key: u64, by: f32) -> LogicalPoint {
    let y = plate(bar).top + 30.0;
    let at = |x: f32| LogicalPoint { x, y };
    let from = middle(tile_of(bar, key));
    sent(device, bar, PointerEvent::Moved { position: at(from) });
    bar.magnifier_stands_at(1.0);
    bar.frame_at(Instant::now());
    let from = middle(tile_of(bar, key));
    sent(device, bar, PointerEvent::Pressed { position: at(from) });
    let steps = (by.abs() / 3.0).ceil() as usize;
    for step in 1..=steps {
        sent(device, bar, PointerEvent::Moved { position: at(from + by.signum() * 3.0 * step as f32) });
    }
    at(from + by.signum() * 3.0 * steps as f32)
}

#[test]
fn every_app_lifts_rides_and_drops_one_place_along_kept_open_or_hexway_s_own() {
    let device = RenderDevice::new().expect("a render device");
    let palette = Palette::CORRIDOR;
    for (mode, hive) in [Magnify::Off, Magnify::On].into_iter().flat_map(|mode| [false, true].map(|hive| (mode, hive))) {
        for (from, key) in MOVED.into_iter().enumerate() {
            for (toward, to) in [(-1.0, from.checked_sub(1)), (1.0, (from + 1 < MOVED.len()).then_some(from + 1))] {
                let label = format!("{mode:?}, hive {hive}, {key} by {toward}");
                let mut bar = dock(&device, mode, hive);
                let cell = bar.layout.dock_plate().expect("a plate").1.cell();
                // Past the line after the last kept app too.
                let end = carried(&device, &mut bar, key, toward * (cell + 24.0));
                assert_eq!((bar.is_dragging(), bar.dragged_slot()), (true, Some(key)), "{label}: lifted");
                let ridden = bar.ridden_rect(&bar.slot_elements()).expect("it rides");
                let scale = crate::render::DpiScale::from_dots_per_inch(96);
                let scene = BarPainter { bar: &mut bar, palette: &palette, scale }.scene();
                assert!(scene.layers.iter().any(|layer| layer.bounds == ridden), "{label}: drawn under the pointer");
                let dropped = sent(&device, &mut bar, PointerEvent::Released { position: end });
                assert_eq!(dropped.reorder, Some((key, to.unwrap_or(from))), "{label}");
                assert!(dropped.merge.is_none() && dropped.window_click.is_none(), "{label}");
            }
        }
    }
}

#[test]
fn hexway_s_own_window_is_never_offered_to_a_hive_and_another_open_app_still_is() {
    let device = RenderDevice::new().expect("a render device");
    for (key, by, aim) in [
        (SETTINGS, -51.0, None),
        (12, 51.0, None),
        (12, -51.0, Some((MergeTarget::Button(11), false))),
    ] {
        let mut bar = dock(&device, Magnify::On, false);
        carried(&device, &mut bar, key, by);
        assert_eq!(bar.merge_aim(), aim, "{key} by {by}");
    }
}
