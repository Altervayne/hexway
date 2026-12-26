//! Where a window's glass is, in the content's own DIPs, and the arithmetic
//! that turns it into the sprite and the clip the compositor takes, in whole
//! device pixels of the window. A plate lands on the same pixels as a shape
//! drawn with the same bounds.

// -- Crate Imports --
use crate::platform::PhysicalSize;
use crate::render::geometry::{DpiScale, LogicalPoint, LogicalRect};
use crate::render::hanging::Hanging;

/// How far past the plate the sprite reaches, in deviations of its blur, so
/// the blur near an edge draws on what is really beside it.
const REACH_DEVIATIONS: f32 = 3.0;

/// The largest deviation the blur effect takes, in pixels.
const LARGEST_DEVIATION: f32 = 250.0;

/// The most saturation the effect takes: twice the colours' own.
const MOST_SATURATION: f32 = 2.0;

/// The radius of each corner, in DIPs; zero is square.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlassCorners {
    pub top_left: f32,
    pub top_right: f32,
    pub bottom_right: f32,
    pub bottom_left: f32,
}

impl GlassCorners {
    /// Four square corners.
    pub const SQUARE: GlassCorners = GlassCorners::rounded(0.0);

    /// Four corners of one `radius`.
    pub const fn rounded(radius: f32) -> GlassCorners {
        GlassCorners { top_left: radius, top_right: radius, bottom_right: radius, bottom_left: radius }
    }
}

/// The part of a window that is glass, in the coordinates its content draws
/// in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassPlate {
    pub bounds: LogicalRect,
    pub corners: GlassCorners,
    /// A circle over the top edge that is no glass, by its bounds.
    pub bite: Option<LogicalRect>,
    /// The outline the glass is cut to instead, on a plate from its window's
    /// top left corner.
    pub hanging: Option<Hanging>,
}

impl GlassPlate {
    /// Glass over `bounds`, with `corners` and nothing out of it.
    pub const fn over(bounds: LogicalRect, corners: GlassCorners) -> GlassPlate {
        GlassPlate { bounds, corners, bite: None, hanging: None }
    }
}

/// How the backdrop is blurred: the deviation in DIPs, and the saturation, 1
/// leaving the colours as they are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassBlur {
    pub deviation: f32,
    pub saturation: f32,
}

/// A blur in physical pixels, as the effect is compiled for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PixelBlur {
    pub(super) deviation: f32,
    pub(super) saturation: f32,
}

/// The sprite in its window and the clip in the sprite, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlateFrame {
    /// The sprite's top left in the window.
    pub(super) offset: (i32, i32),
    pub(super) size: (i32, i32),
    /// Left, top, right, bottom, from the sprite's top left.
    pub(super) clip: [i32; 4],
    /// The radii in pixels.
    pub(super) radii: GlassCorners,
    /// The bounds of the circle taken out of it, as the clip's are given.
    pub(super) bite: Option<[i32; 4]>,
    /// The outline it is cut to instead, from the sprite's top left.
    pub(super) hanging: Option<Hanging>,
    /// Whether anything of the plate is on the window.
    pub(super) shows: bool,
}

impl GlassBlur {
    /// The blur at `dpi`.
    pub(super) fn at(self, dpi: u32) -> PixelBlur {
        let pixels = self.deviation / DpiScale::from_dots_per_inch(dpi).device_pixel();
        PixelBlur {
            deviation: pixels.clamp(0.0, LARGEST_DEVIATION),
            saturation: self.saturation.clamp(0.0, MOST_SATURATION),
        }
    }
}

impl GlassPlate {
    /// The plate on a window of `size` at `dpi`, whose content's (0, 0) sits
    /// at `origin`, under a blur of `blur`.
    pub(super) fn frame(&self, blur: PixelBlur, origin: LogicalPoint, dpi: u32, size: PhysicalSize) -> PlateFrame {
        let scale = DpiScale::from_dots_per_inch(dpi);
        // The origin sits on a whole pixel, and the bounds are snapped as a
        // drawn shape's are: the corner, then the size.
        let left = scale.logical_to_physical(origin.x) + scale.logical_to_physical(self.bounds.left);
        let top = scale.logical_to_physical(origin.y) + scale.logical_to_physical(self.bounds.top);
        let width = scale.logical_to_physical(self.bounds.width()).max(0);
        let height = scale.logical_to_physical(self.bounds.height()).max(0);
        let (right, bottom) = (left + width, top + height);
        let (window_width, window_height) = (size.width as i32, size.height as i32);

        let reach = (blur.deviation * REACH_DEVIATIONS).ceil() as i32;
        let offset = ((left - reach).max(0), (top - reach).max(0));
        let sprite = (
            ((right + reach).min(window_width) - offset.0).max(0),
            ((bottom + reach).min(window_height) - offset.1).max(0),
        );
        let largest = width.min(height) as f32 / 2.0;
        let corners = self.corners;
        let round = |radius: f32| (radius / scale.device_pixel()).clamp(0.0, largest);
        let radii = GlassCorners {
            top_left: round(corners.top_left),
            top_right: round(corners.top_right),
            bottom_right: round(corners.bottom_right),
            bottom_left: round(corners.bottom_left),
        };
        let bite = self.bite.map(|bite| {
            let side = scale.logical_to_physical(bite.width());
            let left = scale.logical_to_physical(origin.x) + scale.logical_to_physical(bite.left) - offset.0;
            let top = scale.logical_to_physical(origin.y) + scale.logical_to_physical(bite.top) - offset.1;
            [left, top, left + side, top + side]
        });
        let from = (scale.logical_to_physical(origin.x) - offset.0, scale.logical_to_physical(origin.y) - offset.1);
        let hanging = self.hanging.map(|hanging| hanging.placed(1.0 / scale.device_pixel(), (from.0 as f32, from.1 as f32)));
        PlateFrame {
            offset,
            size: sprite,
            clip: [left - offset.0, top - offset.1, right - offset.0, bottom - offset.1],
            radii,
            bite,
            hanging,
            shows: width > 0 && height > 0 && left < window_width && top < window_height && right > 0 && bottom > 0,
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{GlassBlur, GlassCorners, GlassPlate, PixelBlur, PlateFrame};
    use crate::platform::PhysicalSize;
    use crate::render::{DpiScale, LogicalPoint, LogicalRect};

    const BLUR: GlassBlur = GlassBlur { deviation: 30.0, saturation: 1.0 };
    const DPIS: [u32; 8] = [96, 120, 144, 168, 192, 216, 240, 288];
    const HOME: LogicalPoint = LogicalPoint { x: 0.0, y: 0.0 };

    fn plate(left: f32, top: f32, right: f32, bottom: f32, radius: f32) -> GlassPlate {
        GlassPlate::over(LogicalRect { left, top, right, bottom }, GlassCorners::rounded(radius))
    }

    /// The plate's edges in the window's own pixels.
    fn on_window(frame: &PlateFrame) -> [i32; 4] {
        let [left, top, right, bottom] = frame.clip;
        [left + frame.offset.0, top + frame.offset.1, right + frame.offset.0, bottom + frame.offset.1]
    }

    #[test]
    fn a_dock_in_a_roomy_window_is_cut_to_its_plate_and_its_sprite_reaches_past_it() {
        let size = PhysicalSize { width: 1000, height: 400 };
        let frame = plate(200.0, 150.0, 786.0, 222.0, 20.0).frame(BLUR.at(96), HOME, 96, size);
        assert_eq!(on_window(&frame), [200, 150, 786, 222]);
        assert_eq!(frame.offset, (110, 60), "three deviations of 30 beside it");
        assert_eq!(frame.size, (766, 252));
        assert_eq!(frame.radii, GlassCorners::rounded(20.0));
        assert!(frame.shows);
    }

    #[test]
    fn a_bar_that_fills_its_window_has_a_sprite_no_larger_than_it() {
        let size = PhysicalSize { width: 1920, height: 48 };
        let frame = plate(0.0, 0.0, 1280.0, 32.0, 0.0).frame(BLUR.at(144), HOME, 144, size);
        assert_eq!((frame.offset, frame.size, frame.clip), ((0, 0), (1920, 48), [0, 0, 1920, 48]));
        assert_eq!(frame.radii, GlassCorners::SQUARE);
    }

    #[test]
    fn at_every_scale_the_plate_lands_where_a_shape_of_its_bounds_is_drawn() {
        for dpi in DPIS {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let size = PhysicalSize { width: 4000, height: 2000 };
            for start in [0.0, 7.3, 40.5, 101.9] {
                for (width, height) in [(586.0, 72.0), (586.4, 71.7), (33.35, 33.35)] {
                    let bounds = LogicalRect { left: start, top: start, right: start + width, bottom: start + height };
                    let origin = LogicalPoint { x: scale.snap(12.0), y: scale.snap(28.0) };
                    let glass = GlassPlate::over(bounds, GlassCorners::SQUARE);
                    let frame = glass.frame(BLUR.at(dpi), origin, dpi, size);
                    let drawn = scale.snap_rect(bounds);
                    let pixel = |logical: f32| scale.logical_to_physical(logical);
                    let expected = [
                        pixel(drawn.left + origin.x),
                        pixel(drawn.top + origin.y),
                        pixel(drawn.right + origin.x),
                        pixel(drawn.bottom + origin.y),
                    ];
                    assert_eq!(on_window(&frame), expected, "{dpi} {start} {width}");
                }
            }
        }
    }

    #[test]
    fn a_plate_that_grows_keeps_its_middle_and_its_sprite_covers_it() {
        let size = PhysicalSize { width: 1200, height: 400 };
        for step in 0..=20 {
            let half = step as f32 * 2.0;
            let frame = plate(300.0 - half, 200.0, 900.0 + half, 272.0, 20.0).frame(BLUR.at(96), HOME, 96, size);
            let [left, top, right, bottom] = on_window(&frame);
            assert_eq!(left + right, 1200);
            let (x, y) = frame.offset;
            assert!(x <= left && y <= top && x + frame.size.0 >= right && y + frame.size.1 >= bottom);
            assert!(x >= 0 && y >= 0 && x + frame.size.0 <= 1200 && y + frame.size.1 <= 400);
        }
    }

    #[test]
    fn corners_scale_with_the_screen_and_never_pass_half_the_plate() {
        let size = PhysicalSize { width: 2000, height: 800 };
        let corners = GlassCorners { bottom_right: 12.0, bottom_left: 12.0, ..GlassCorners::SQUARE };
        let bounds = LogicalRect { left: 0.0, top: 0.0, right: 400.0, bottom: 200.0 };
        let drawer = GlassPlate::over(bounds, corners).frame(BLUR.at(144), HOME, 144, size);
        let hanging = GlassCorners { bottom_right: 18.0, bottom_left: 18.0, ..GlassCorners::SQUARE };
        assert_eq!(drawer.radii, hanging, "square where it hangs from the bar");
        let thin = plate(0.0, 0.0, 400.0, 10.0, 20.0).frame(BLUR.at(96), HOME, 96, size);
        assert_eq!(thin.radii, GlassCorners::rounded(5.0));
    }

    #[test]
    fn a_plate_with_nothing_on_the_window_does_not_show() {
        let size = PhysicalSize { width: 400, height: 100 };
        let shows = |plate: GlassPlate| plate.frame(BLUR.at(96), HOME, 96, size).shows;
        assert!(shows(plate(-20.0, 0.0, 10.0, 50.0, 8.0)), "part of it is on the window");
        for empty in [
            plate(10.0, 10.0, 10.0, 50.0, 8.0),
            plate(50.0, 10.0, 20.0, 50.0, 8.0),
            plate(500.0, 0.0, 600.0, 50.0, 8.0),
            plate(0.0, -90.0, 100.0, -10.0, 8.0),
        ] {
            let frame = empty.frame(BLUR.at(96), HOME, 96, size);
            assert!(!frame.shows && frame.size.0 >= 0 && frame.size.1 >= 0, "{empty:?}");
        }
    }

    #[test]
    fn a_blur_scales_with_the_screen_within_what_the_effect_takes() {
        assert_eq!(BLUR.at(96), PixelBlur { deviation: 30.0, saturation: 1.0 });
        assert_eq!(BLUR.at(192).deviation, 60.0);
        assert_eq!(GlassBlur { deviation: 400.0, ..BLUR }.at(96).deviation, 250.0);
        assert_eq!(GlassBlur { deviation: -1.0, ..BLUR }.at(96).deviation, 0.0);
        assert_eq!(GlassBlur { saturation: 9.0, ..BLUR }.at(96).saturation, 2.0);
        assert_eq!(GlassBlur { saturation: -1.0, ..BLUR }.at(96).saturation, 0.0);
    }
}
