//! Where a bar whose window reaches past its band draws, which is where that
//! window must stay whole: a window's region cuts what shows as well as what
//! takes the pointer. At rest that is the dock's plate and its shadow; while
//! something runs along the band past the plate (the row gliding, a button
//! dragged or flying home, the startup reveal's line, the plate on its way to
//! the screen's sides) it is all of it but the headroom. The headroom is never
//! in it at rest; what icons grown under the pointer have there is, and nothing
//! beside them. A spread plate casts nothing, and none of the window above it
//! is held from what stands on it.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::Bar;
use crate::render::{LogicalRect, LogicalSize};
use crate::ui::NOTCH_REST_WIDTH;

/// How far the plate's shadow falls to its sides, and at most above it.
const SHADOW_REACH: f32 = 12.0;

impl Bar {
    /// Where the last frame draws at `now`, in the window's DIPs: empty while
    /// it has no plate, `None` on a bar that fills its window. One on another
    /// window's ground leaves its free middle to that window.
    pub fn drawn_reach(&self, now: Instant) -> Option<Vec<LogicalRect>> {
        if self.ground_lent {
            let LogicalSize { width, height } = self.bar_size;
            let [left, right] = [-0.5, 0.5].map(|side| width / 2.0 + side * NOTCH_REST_WIDTH);
            return Some([(0.0, left), (right, width)].map(|(left, right)| LogicalRect { left, top: 0.0, right, bottom: height }).to_vec());
        }
        if self.spec.overhang() <= 0.0 {
            return None;
        }
        let size = self.bar_size;
        let band = LogicalRect { left: 0.0, top: self.spec.headroom(), right: size.width, bottom: size.height };
        if self.glides() || self.drag.lifted || self.spread_runs() || self.reveal_left(now).is_some() {
            return Some(std::iter::once(band).chain(self.risen_above(band.top)).collect());
        }
        let shadow = SHADOW_REACH * self.shown().dock_floats();
        let plate = self.shown().dock_plate().map(|(plate, _)| LogicalRect {
            left: (plate.left - shadow).max(band.left),
            top: (plate.top - shadow).max(band.top),
            right: (plate.right + shadow).min(band.right),
            bottom: band.bottom,
        });
        let risen = self.risen_above(plate.map_or(band.top, |plate| plate.top));
        Some(plate.into_iter().chain(risen).collect())
    }

    /// How long until something that runs along the bar ends, so the bar draws
    /// again then: a group's glide, whose parts come to rest in the base, or on
    /// a dock the reveal's line, whose room goes with it.
    pub fn rest_left(&self, now: Instant) -> Option<Duration> {
        let reveal = self.reveal_left(now).filter(|_| self.spec.overhang() > 0.0);
        [self.glide_left(now), reveal].into_iter().flatten().min()
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::config::{BarForm, BarLineup, BarModule, BarModules, BarPart, BarStyle, BarWidth, DockEdge, WindowButtons};
    use crate::locale::Catalog;
    use crate::render::theme::{AccentChoice, AccentPreset, Palette, SurfaceChoice, SurfaceFamily, ThemeChoice};
    use crate::render::{DpiScale, LogicalPoint, LogicalRect, MotionScale, RenderDevice};
    use crate::ui::bar::layout_tests::{STYLES, spec};
    use crate::ui::bar::pointer::PointerEvent;
    use crate::ui::bar::window_list_pointer_tests::{centre, slot, view};
    use crate::ui::bar::{Bar, BarSpec, dock::lay_tests::dock_spec};
    use std::time::{Duration, Instant};

    const WIDTH: u32 = 1366;
    const BAND: LogicalRect = LogicalRect { left: 0.0, top: 40.0, right: 1366.0, bottom: 128.0 };

    fn dock(look: BarSpec, apps: u64) -> Bar {
        let mut bar = Bar::new(look, Catalog::english());
        bar.set_window_list(view((1..=apps).map(|key| slot(key, "App")).collect(), WindowButtons::Icons));
        bar
    }

    /// The bar's next frame in a window `height` high, as premultiplied BGRA.
    fn painted(device: &RenderDevice, bar: &mut Bar, height: u32) -> Vec<u8> {
        let drawn = device.draw_pixels_sized(WIDTH, height, |context| bar.draw(context, &Palette::CORRIDOR));
        drawn.expect("a drawn dock").bytes().to_vec()
    }

    /// Every style on the brand's two grounds and every surface family, at 100
    /// and 150 percent.
    fn looks() -> Vec<(BarStyle, Palette, u32)> {
        let families = [SurfaceFamily::Graphite, SurfaceFamily::Void].into_iter().chain(SurfaceFamily::LIGHT);
        let resolved = families.map(|family| {
            let accent = AccentChoice::Preset(AccentPreset::Corridor);
            Palette::resolve(&ThemeChoice { accent, ground: family.ground(), surfaces: SurfaceChoice::Family(family), text: None }).0
        });
        let palettes: Vec<Palette> = [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT].into_iter().chain(resolved).collect();
        let on = |style| palettes.iter().flat_map(move |palette| [96, 144].map(|dpi| (style, *palette, dpi)));
        STYLES.into_iter().flat_map(on).collect()
    }

    #[test]
    fn at_rest_nothing_shows_outside_the_reach_and_the_overhang_and_the_band_beside_stay_out_of_it() {
        let device = RenderDevice::new().expect("a render device");
        for (style, palette, dpi) in looks() {
            let mut bar = dock(dock_spec(style), 6);
            let scale = DpiScale::from_dots_per_inch(dpi);
            let size = [WIDTH as f32, 128.0].map(|length| scale.logical_to_physical(length) as u32);
            let drawn = device.draw_pixels_at((size[0], size[1]), dpi, |context| bar.draw(context, &palette));
            let pixels = drawn.expect("a drawn dock").bytes().to_vec();
            let reach = bar.drawn_reach(Instant::now()).expect("a dock's window is taller than its band");
            let [part] = reach[..] else { panic!("{style:?}: {reach:?}") };
            let (plate, _) = bar.layout.dock_plate().expect("a plate");
            assert_eq!((part.top, part.bottom), (40.0, 128.0), "{style:?}: from the band's top to the screen's edge");
            assert_eq!((part.left, part.right), (plate.left - 12.0, plate.right + 12.0), "{style:?}");
            let [left, top, right] = [part.left, part.top, part.right].map(|length| scale.logical_to_physical(length) as u32);
            for (at, pixel) in pixels.chunks_exact(4).enumerate() {
                let (x, y) = (at as u32 % size[0], at as u32 / size[0]);
                let inside = x >= left && x < right && y >= top;
                assert!(inside || pixel.iter().all(|value| *value <= 1), "{style:?} {dpi}: {pixel:?} shows at {x} {y}");
            }
        }
    }

    #[test]
    fn the_taller_window_draws_the_band_s_pixels_as_a_window_of_the_band_did() {
        let device = RenderDevice::new().expect("a render device");
        for style in STYLES {
            let (mut short, mut tall) = (dock(dock_spec(style), 6), dock(dock_spec(style), 6));
            let (band, window) = (painted(&device, &mut short, 88), painted(&device, &mut tall, 128));
            let under = &window[(WIDTH * 4 * 40) as usize..];
            let apart = under.iter().zip(&band).map(|(tall, short)| tall.abs_diff(*short)).max();
            assert!(apart.is_some_and(|apart| apart <= 1), "{style:?}: {apart:?}");
            assert!(band.iter().any(|value| *value > 100), "{style:?}: a dock was drawn");
            let down = |rect: LogicalRect| LogicalRect { top: rect.top + 40.0, bottom: rect.bottom + 40.0, ..rect };
            let places = |bar: &Bar| bar.layout.elements.iter().map(|element| (element.visual, element.hit)).collect::<Vec<_>>();
            let moved: Vec<_> = places(&short).into_iter().map(|(visual, hit)| (down(visual), hit.map(down))).collect();
            assert_eq!(places(&tall), moved, "{style:?}: the pointer finds every button where it shows");
        }
    }

    #[test]
    fn whatever_runs_along_the_band_has_all_of_it_until_it_ends() {
        let device = RenderDevice::new().expect("a render device");
        let mut bar = dock(dock_spec(BarStyle::Premium), 6);
        bar.follow_motion(MotionScale::Full);
        painted(&device, &mut bar, 128);
        let whole = |bar: &Bar, now: Instant| bar.drawn_reach(now) == Some(vec![BAND]);
        assert!(!whole(&bar, Instant::now()), "at rest");

        bar.start_reveal();
        let begun = Instant::now();
        assert!(whole(&bar, begun) && !whole(&bar, begun + Duration::from_secs(2)), "the reveal's line, then the plate");
        assert!(bar.rest_left(begun).is_some() && bar.rest_left(begun + Duration::from_secs(2)).is_none(), "a frame is asked for at its end");
        bar.reveal_from = None;

        let from = centre(&bar, 2);
        bar.on_mouse(PointerEvent::Pressed { position: from });
        bar.on_mouse(PointerEvent::Moved { position: LogicalPoint { x: from.x + 90.0, y: from.y } });
        assert!(whole(&bar, Instant::now()), "a dragged icon");
        bar.drag_cancel();
        bar.end_flight();
        assert!(!whole(&bar, Instant::now()), "the drag is over");

        bar.set_window_list(view((1..=3).map(|key| slot(key, "App")).collect(), WindowButtons::Icons));
        painted(&device, &mut bar, 128);
        assert!(whole(&bar, Instant::now()), "the row glides to its new places");
        assert!(bar.rest_left(Instant::now()).is_some());
    }

    #[test]
    fn what_reads_the_band_in_the_taller_window_skips_the_overhang() {
        let device = RenderDevice::new().expect("a render device");
        let mut bar = dock(dock_spec(BarStyle::Premium), 6);
        painted(&device, &mut bar, 128);
        let drops = |y: f32| bar.drops_on_bar(LogicalPoint { x: 600.0, y });
        assert!(drops(16.5) && !drops(15.5), "24 off the band, not off the window");
        assert!(drops(151.5) && !drops(152.5));
        let view = bar.start_slice().expect("a Start button").view();
        assert_eq!((view.top, view.bottom), (40.0, 128.0), "the band alone in a view of the button");
        bar.start_reveal();
        let line = bar.reveal_scene(&Palette::CORRIDOR, DpiScale::from_dots_per_inch(96)).expect("the line");
        assert_eq!((line.bounds.top, line.bounds.bottom), (40.0, 41.0), "along the band's inner edge");
    }

    #[test]
    fn a_bar_filling_its_window_has_no_reach_and_an_empty_dock_reaches_its_plate_once_something_comes() {
        let islands = spec(DockEdge::Bottom, BarForm::Islands, BarStyle::Premium, 48.0, BarWidth::Slim);
        assert_eq!(BarSpec { part: BarPart::TopBar, ..islands }.overhang(), 0.0, "a dock alone reaches past its band");
        assert_eq!(Bar::new(islands, Catalog::english()).drawn_reach(Instant::now()), None);

        // Start stands in the top bar's corner: nothing is left on the dock.
        let device = RenderDevice::new().expect("a render device");
        let mut bar = dock(BarSpec { lineup: BarLineup::home(BarModules::of(&[BarModule::Windows])), ..dock_spec(BarStyle::Premium) }, 0);
        painted(&device, &mut bar, 128);
        assert_eq!(bar.drawn_reach(Instant::now()), Some(Vec::new()), "no plate");
        bar.set_window_list(view(vec![slot(1, "App")], WindowButtons::Icons));
        painted(&device, &mut bar, 128);
        let filled = bar.drawn_reach(Instant::now()).expect("a dock");
        assert!(filled.iter().any(|part| part.right - part.left > 24.0), "{filled:?}");
    }
}
