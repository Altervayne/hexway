//! What a bar draws while its window has glass: where the glass is wanted,
//! that it shows through where nothing stands, that nothing falls outside
//! the window's region, and that glass moves nothing.

// -- Std Imports --
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use super::strip::{clear_runs, thinned};
use crate::config::{
    BarAlignment, BarForm, BarPart, BarStyle, BarWidth, Detail, Details, DockEdge, StartButtonSearch, WindowButtons,
};
use crate::locale::Catalog;
use crate::render::theme::{AccentChoice, AccentPreset, GlassBar, GlassMaterial, Ground, Palette, Rgb8, glass_bar};
use crate::render::{DpiScale, GlassCorners, LogicalRect, RenderDevice};
use crate::ui::bar::dock::lay_tests::dock_spec;
use crate::ui::bar::layout_tests::spec;
use crate::ui::bar::spec::ModuleKind;
use crate::ui::bar::window_list::{CallKind, CallShown};
use crate::ui::bar::window_list_pointer_tests::{slot, view};
use crate::ui::bar::{Bar, BarSpec};
use crate::ui::status::{BatteryShown, LinkShown, NetworkShown};
use crate::ui::widgets::ClockReading;

pub(super) const WIDTH: u32 = 1366;
pub(super) const COBALT: GlassMaterial = GlassMaterial::Lens(Rgb8::new(0x15, 0x46, 0xFF));
pub(super) const AMBER: GlassMaterial = GlassMaterial::Lens(Rgb8::new(0xF2, 0x8C, 0x28));

fn glass(material: GlassMaterial, ground: Ground) -> Rc<GlassBar> {
    Rc::new(glass_bar(material, ground, AccentChoice::Preset(AccentPreset::Corridor)))
}

pub(super) fn every_glass() -> Vec<(String, Rc<GlassBar>)> {
    let on = |ground: Ground| {
        [("frosted", GlassMaterial::Frosted), ("smoked", GlassMaterial::Smoked), ("amber", AMBER), ("cobalt", COBALT)]
            .map(|(name, material)| (format!("{name}-{ground:?}").to_lowercase(), glass(material, ground)))
    };
    Ground::ALL.into_iter().flat_map(on).collect()
}

pub(super) fn top_bar() -> BarSpec {
    BarSpec { part: BarPart::TopBar, reserved_middle: true, start_search: StartButtonSearch::Off, ..spec(DockEdge::Top, BarForm::Docked, BarStyle::Premium, 32.0, BarWidth::Slim) }
}

pub(super) fn islands(details: Details) -> BarSpec {
    BarSpec { details, alignment: BarAlignment::Centred, ..spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Premium, 48.0, BarWidth::Slim) }
}

/// A bar of `spec` with something on it, drawing on `glass`.
pub(super) fn bar_on(spec: BarSpec, glass: Option<&Rc<GlassBar>>) -> Bar {
    let mut bar = Bar::new(spec, Catalog::english());
    let mut slots: Vec<_> = (1..=7).map(|key| slot(key, "Window")).collect();
    slots[1].active = true;
    slots[2].windows = 3;
    slots[4].badge.call = Some(CallShown { kind: CallKind::Error, breath: None });
    slots[5].badge.call = Some(CallShown { kind: CallKind::Paused, breath: None });
    slots[6].attention = true;
    slots[6].badge.call = Some(CallShown { kind: CallKind::Attention, breath: None });
    bar.set_window_list(view(slots, WindowButtons::Icons));
    bar.on_clock_tick(ClockReading { hour: 14, minute: 36, second: 0, day: 21, month: 12, day_of_week: 1 });
    bar.set_cpu_load(23);
    bar.set_memory_load(91);
    let battery = BatteryShown { percent: Some(82), charging: false, full: false, minutes_left: None };
    bar.set_connection(NetworkShown::Connected { link: LinkShown::Wireless, internet: true, name: None }, false, Some(battery));
    bar.set_glass(glass.cloned());
    bar
}

pub(super) fn palette_of(glass: &GlassBar, spec: &BarSpec) -> Palette {
    if spec.is_dock() { glass.dock } else { glass.bar }
}

pub(super) fn height(spec: &BarSpec) -> f32 {
    crate::ui::bar::layout_tests::bar_size(spec, WIDTH as f32, 768.0).height
}

/// The base of the bar's next frame at `dpi`, as premultiplied BGRA rows.
fn painted(device: &RenderDevice, bar: &mut Bar, palette: &Palette, dpi: u32) -> (Vec<u8>, u32) {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let size = [WIDTH as f32, height(&bar.spec)].map(|length| scale.logical_to_physical(length) as u32);
    let drawn = device.draw_pixels_at((size[0], size[1]), dpi, |context| bar.draw(context, palette)).expect("a frame");
    (drawn.bytes().to_vec(), size[0])
}

#[test]
fn the_glass_lies_under_the_dock_s_plate_the_strip_and_every_round_island() {
    let device = RenderDevice::new().expect("a render device");
    let smoked = glass(GlassMaterial::Smoked, Ground::Dark);
    let plates = |spec: BarSpec| {
        let mut bar = bar_on(spec, Some(&smoked));
        painted(&device, &mut bar, &palette_of(&smoked, &spec), 96);
        let islands = bar.layout.containers.len();
        (bar.glass_plates(), bar.shown().dock_plate(), islands)
    };
    let (dock, plate, _) = plates(dock_spec(BarStyle::Premium));
    let (bounds, step) = plate.expect("a plate");
    assert_eq!((dock.len(), dock[0].bounds, dock[0].corners), (1, bounds, GlassCorners::rounded(step.plate_radius())));
    let (strip, _, _) = plates(top_bar());
    assert_eq!(strip.len(), 1);
    assert_eq!((strip[0].bounds, strip[0].corners), (LogicalRect { left: 0.0, top: 0.0, right: 1366.0, bottom: 32.0 }, GlassCorners::SQUARE));
    let (round, _, count) = plates(islands(Details::NONE));
    assert!(count > 1 && round.len() == count, "{count} islands, {} plates", round.len());
    let (pointed, _, count) = plates(islands(Details::NONE.with(Detail::HexagonIsland)));
    assert_eq!(pointed.len() + 1, count, "the hexagon keeps its opaque colours");
}

#[test]
fn where_nothing_stands_only_the_tint_covers_the_glass_and_no_shadow_shows_through() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        let spec = dock_spec(BarStyle::Premium);
        let mut bar = bar_on(spec, Some(&glass));
        let (pixels, width) = painted(&device, &mut bar, &glass.dock, 96);
        let plate = bar.glass_plates()[0].bounds;
        // Left of the first icon, under the wash of light and above the marks.
        let (x, y) = (plate.left as u32 + 3, plate.bottom as u32 - 24);
        let alpha = pixels[((y * width + x) * 4 + 3) as usize];
        // The first tile's own soft shadow may reach there, the plate's not.
        assert!(alpha.abs_diff((glass.dock_tint.alpha * 255.0).round() as u8) <= 4, "{name}: {alpha}");
        let edge = ((y * width + plate.left as u32 - 3) * 4 + 3) as usize;
        assert!(pixels[edge] > 0, "{name}: the shadow falls beside the plate");
    }
}

#[test]
fn a_dock_on_glass_draws_nothing_outside_its_window_s_region() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        for dpi in [96, 144] {
            let mut bar = bar_on(dock_spec(BarStyle::Premium), Some(&glass));
            let (pixels, width) = painted(&device, &mut bar, &glass.dock, dpi);
            let reach = bar.drawn_reach(Instant::now()).expect("a dock's window is taller than its band");
            let scale = DpiScale::from_dots_per_inch(dpi);
            for (at, pixel) in pixels.chunks_exact(4).enumerate() {
                let (x, y) = (at as u32 % width, at as u32 / width);
                let inside = reach.iter().any(|part| {
                    let [left, top, right] = [part.left, part.top, part.right].map(|length| scale.logical_to_physical(length) as u32);
                    x >= left && x < right && y >= top
                });
                assert!(inside || pixel.iter().all(|value| *value <= 1), "{name} {dpi}: {pixel:?} at {x} {y}");
            }
        }
    }
}

#[test]
fn glass_coming_or_going_moves_nothing() {
    let device = RenderDevice::new().expect("a render device");
    let smoked = glass(GlassMaterial::Smoked, Ground::Light);
    for spec in [dock_spec(BarStyle::Premium), top_bar(), islands(Details::NONE)] {
        let mut bar = bar_on(spec, None);
        painted(&device, &mut bar, &Palette::CORRIDOR, 96);
        let opaque = bar.layout.clone();
        bar.set_glass(Some(Rc::clone(&smoked)));
        painted(&device, &mut bar, &palette_of(&smoked, &spec), 96);
        assert_eq!(bar.layout, opaque, "on glass");
        bar.set_glass(None);
        painted(&device, &mut bar, &Palette::CORRIDOR, 96);
        assert_eq!(bar.layout, opaque, "and off it again");
        assert!(!bar.steps_run() && !bar.magnify_lags(), "nothing is left to draw");
    }
}

#[test]
fn the_lens_thins_only_between_what_is_written_and_never_under_it() {
    let device = RenderDevice::new().expect("a render device");
    let lens = glass(COBALT, Ground::Dark);
    let mut bar = bar_on(top_bar(), Some(&lens));
    painted(&device, &mut bar, &lens.bar, 96);
    let bounds = bar.glass_plates()[0].bounds;
    let runs = clear_runs(&bar.layout, bounds, true);
    assert!(!runs.is_empty(), "there is room between the window buttons and the middle, or after it");
    let written = bar.layout.elements.iter().map(|element| (element.visual.left, element.visual.right));
    for (left, right) in written.chain([(683.0 - 66.0, 683.0 + 66.0)]) {
        assert!(runs.iter().all(|run| run.0 >= right || run.1 <= left), "{left} to {right} in {runs:?}");
    }
    let (full, thin) = (lens.tint, lens.thin.expect("a lens thins"));
    let stops = thinned(&runs, bounds, full, thin);
    assert!(stops.windows(2).all(|pair| pair[0].0 <= pair[1].0), "in order along the bar: {stops:?}");
    assert_eq!((stops[0], stops[stops.len() - 1]), ((0.0, full), (1.0, full)));
    assert!(stops.iter().any(|(_, color)| *color == thin));
}

#[test]
fn the_pointer_s_veil_is_the_glass_s_own_and_stays_off_what_is_open_or_calls() {
    let device = RenderDevice::new().expect("a render device");
    let lens = glass(COBALT, Ground::Dark);
    let mut bar = bar_on(BarSpec { reserved_middle: false, part: BarPart::Whole, ..top_bar() }, Some(&lens));
    painted(&device, &mut bar, &lens.bar, 96);
    let of = |bar: &Bar, key: u64| {
        let element = bar.layout.elements.iter().find(|element| element.kind == ModuleKind::WindowList && element.path.item == key).expect("a button");
        bar.veil_strength(element, false)
    };
    assert_eq!(of(&bar, 1), lens.hovered.alpha, "a button at rest");
    assert_eq!([2, 5, 6, 7].map(|key| of(&bar, key)), [0.0; 4], "the open one, and three that call");
    bar.set_glass(None);
    assert_eq!(of(&bar, 2), crate::render::theme::HOVER_VEIL_ON_SURFACE, "without glass as ever");
}
