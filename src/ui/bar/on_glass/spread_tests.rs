//! A dock spreading out in every look, on glass and solid: the glass is cut to
//! the plate each frame draws, nothing is drawn past the window's region, and
//! pictures of the way from one form to the other.

// -- Std Imports --
use std::rc::Rc;
use std::time::Instant;

// -- Crate Imports --
use super::on_glass_tests::{WIDTH, bar_on, every_glass};
use super::picture_tests::{composed, picture, png, wallpaper};
use crate::config::BarStyle;
use crate::render::theme::{GlassBar, Palette};
use crate::render::{DpiScale, GlassCorners, RenderDevice};
use crate::ui::bar::dock::spread_tests::spreading_spec;
use crate::ui::bar::layout_tests::STYLES;

/// A name, the look's style, its glass and its palette.
type Look = (String, BarStyle, Option<Rc<GlassBar>>, Palette);

/// Every look a dock has, on both grounds.
fn looks() -> Vec<Look> {
    let solid = STYLES.into_iter().flat_map(|style| {
        [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)]
            .map(|(ground, palette)| (format!("{style:?}-{ground}").to_lowercase(), style, None, palette))
    });
    let glass = every_glass().into_iter().map(|(name, glass)| {
        let palette = glass.dock;
        (name, BarStyle::Premium, Some(glass), palette)
    });
    solid.chain(glass).collect()
}

#[test]
fn the_glass_is_cut_to_the_plate_of_every_frame_of_the_way() {
    let device = RenderDevice::new().expect("a render device");
    for (name, style, glass, palette) in looks().into_iter().filter(|(_, _, glass, _)| glass.is_some()) {
        let mut bar = bar_on(spreading_spec(style), glass.as_ref());
        for progress in [0.0, 0.25, 0.5, 0.75, 1.0] {
            bar.spread_stands_at(progress);
            composed(&device, &mut bar, &palette, 144);
            let (plate, step) = bar.shown().dock_plate().expect("a plate");
            let corners = GlassCorners::rounded(step.plate_radius() * bar.shown().dock_floats());
            let glass = bar.glass_plates();
            assert_eq!((glass.len(), glass[0].bounds, glass[0].corners), (1, plate, corners), "{name} {progress}");
        }
        let glass = bar.glass_plates()[0];
        assert!(glass.corners == GlassCorners::SQUARE && glass.bounds.left < 0.0 && glass.bounds.right > WIDTH as f32, "{name}");
    }
}

#[test]
fn no_look_draws_past_the_region_floating_spread_or_between() {
    let device = RenderDevice::new().expect("a render device");
    for (name, style, glass, palette) in looks() {
        for dpi in [96, 144] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            for progress in [0.0, 0.5, 1.0] {
                let mut bar = bar_on(spreading_spec(style), glass.as_ref());
                bar.spread_stands_at(progress);
                let (pixels, size) = composed(&device, &mut bar, &palette, dpi);
                let reach: Vec<_> = bar.drawn_reach(Instant::now()).expect("a dock").into_iter().map(|part| scale.snap_rect(part)).collect();
                for (at, pixel) in pixels.chunks_exact(4).enumerate().filter(|(_, pixel)| pixel.iter().any(|value| *value > 1)) {
                    let [x, y] = [at as u32 % size[0], at as u32 / size[0]].map(|place| scale.physical_to_logical(place as i32) + 0.1);
                    let inside = reach.iter().any(|part| x >= part.left && x < part.right && y >= part.top);
                    assert!(inside, "{name} {dpi} {progress}: {pixel:?} at {x} {y}");
                }
            }
        }
    }
}

#[test]
fn an_icon_grown_off_the_plate_shows_whole_in_every_look_and_so_does_its_ring() {
    let device = RenderDevice::new().expect("a render device");
    for (name, style, glass, palette) in looks() {
        for (dpi, progress) in [96, 144].into_iter().flat_map(|dpi| [0.0, 0.5, 1.0].map(|progress| (dpi, progress))) {
            let scale = DpiScale::from_dots_per_inch(dpi);
            for app in [0, 4, 6] {
                let mut bar = bar_on(spreading_spec(style), glass.as_ref());
                bar.spread_stands_at(progress);
                composed(&device, &mut bar, &palette, dpi);
                bar.grown_over(app);
                let (pixels, size) = composed(&device, &mut bar, &palette, dpi);
                let reach: Vec<_> = bar.drawn_reach(Instant::now()).expect("a dock").into_iter().map(|part| scale.snap_rect(part)).collect();
                assert!(reach.len() > 1, "{name} {dpi} {progress} {app}: an icon stands off the plate");
                // What an icon casts above the plate is cut with the window; the icon is not.
                for (at, pixel) in pixels.chunks_exact(4).enumerate().filter(|(_, pixel)| pixel[3] > 200) {
                    let [x, y] = [at as u32 % size[0], at as u32 / size[0]].map(|place| scale.physical_to_logical(place as i32) + 0.1);
                    let inside = reach.iter().any(|part| x >= part.left && x < part.right && y >= part.top && y < part.bottom);
                    assert!(inside, "{name} {dpi} {progress} {app}: {pixel:?} at {x} {y}");
                }
            }
        }
    }
}

/// The foot of a window with lines of text, `ink` on `paper`, over the strip,
/// and the wallpaper behind the bar.
fn over_strip(x: f32, y: f32, paper: f32, ink: f32) -> [f32; 3] {
    let (across, down) = (x * WIDTH as f32, y * 128.0);
    if down >= 57.0 {
        return wallpaper(x, y);
    }
    let line = down % 16.0 > 6.0 && down % 16.0 < 10.0 && across % 420.0 > 30.0 && across % 420.0 < 330.0;
    [if line { ink } else { paper }; 3]
}

fn over_dark(x: f32, y: f32) -> [f32; 3] {
    over_strip(x, y, 32.0, 150.0)
}

fn over_light(x: f32, y: f32) -> [f32; 3] {
    over_strip(x, y, 246.0, 110.0)
}

/// Writes the dock of every look floating, a quarter, half and three quarters
/// of the way, spread, and spread and grown, one under the other, at 100 and
/// 150 percent into the folder `HEXWAY_PICTURES` names.
/// Run by hand: `cargo test --lib -- --ignored the_dock_spreading_is_written`.
#[test]
#[ignore = "writes pictures"]
fn the_dock_spreading_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for (name, style, glass, palette) in looks() {
        for dpi in [96, 144] {
            let mut sheet = Vec::new();
            let (mut width, mut total) = (0, 0);
            for (progress, grown) in [(0.0, false), (0.25, false), (0.5, false), (0.75, false), (1.0, false), (1.0, true)] {
                let mut bar = bar_on(spreading_spec(style), glass.as_ref());
                bar.spread_stands_at(progress);
                composed(&device, &mut bar, &palette, dpi);
                if grown {
                    bar.grown_over(4);
                }
                let behind: fn(f32, f32) -> [f32; 3] = match (progress > 0.0, name.ends_with("light")) {
                    (false, _) => wallpaper,
                    (true, false) => over_dark,
                    (true, true) => over_light,
                };
                let (rows, across, down) = picture(&device, &mut bar, &palette, dpi, behind);
                sheet.extend(rows);
                (width, total) = (across, total + down);
            }
            std::fs::write(folder.join(format!("spread-{name}-{}.png", dpi * 100 / 96)), png(&sheet, width, total)).expect("written");
        }
    }
}
