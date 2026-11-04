//! The frozen frames of one session, one per screen, each at its screen's
//! physical origin on the virtual desktop. Screens sit edge to edge in that
//! one physical space, so a point moves between the desktop and a frame's own
//! pixels by one offset, and a pixel read past one frame's edge comes from the
//! neighbour that holds it. A gap between screens of different sizes holds no
//! pixel. A frame's pixels are top-down BGRA rows, four bytes a pixel, as the
//! grab hands them over, whatever owns the bytes.

// ##########
// # Points #
// ##########

/// A point on the virtual desktop, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtualPoint {
    pub x: i32,
    pub y: i32,
}

/// A rectangle on the virtual desktop, in physical pixels, right and bottom
/// exclusive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtualRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl VirtualRect {
    pub fn contains(self, point: VirtualPoint) -> bool {
        point.x >= self.left && point.x < self.right && point.y >= self.top && point.y < self.bottom
    }

    /// `point` moved onto the nearest pixel inside, and whether it had to move.
    pub fn clamp(self, point: VirtualPoint) -> (VirtualPoint, bool) {
        let clamped = VirtualPoint {
            x: point.x.clamp(self.left, self.right - 1),
            y: point.y.clamp(self.top, self.bottom - 1),
        };
        (clamped, clamped != point)
    }
}

/// A point in one frame's own pixels, from its top-left.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FramePoint {
    pub x: u32,
    pub y: u32,
}

/// A pixel's colour as the screen showed it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pixel {
    pub red: u8,
    pub green: u8,
    pub blue: u8,
}

/// What reads pixels by desktop point: a whole frame set, across the seams
/// between screens, or one frame alone, which ends at its screen's edges.
pub trait PixelSource {
    /// The pixel at `point`, or `None` where the source holds none.
    fn pixel(&self, point: VirtualPoint) -> Option<Pixel>;
}

// #########
// # Frame #
// #########

/// One screen's frozen pixels, where that screen sits, and its DPI.
#[derive(Debug)]
pub struct Frame<Pixels> {
    origin: VirtualPoint,
    width: u32,
    height: u32,
    dpi: u32,
    pixels: Pixels,
}

impl<Pixels: AsRef<[u8]>> Frame<Pixels> {
    /// A frame of `width` by `height` pixels with its top-left at `origin`,
    /// or `None` when `pixels` is not four bytes for every pixel.
    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool freezes a screen yet"))]
    pub fn new(origin: VirtualPoint, width: u32, height: u32, dpi: u32, pixels: Pixels) -> Option<Frame<Pixels>> {
        let whole = pixels.as_ref().len() == width as usize * height as usize * 4;
        (whole && width > 0 && height > 0 && dpi > 0).then_some(Frame {
            origin,
            width,
            height,
            dpi,
            pixels,
        })
    }

    /// Where the frame sits on the desktop: its screen's bounds.
    pub fn bounds(&self) -> VirtualRect {
        VirtualRect {
            left: self.origin.x,
            top: self.origin.y,
            right: self.origin.x + self.width as i32,
            bottom: self.origin.y + self.height as i32,
        }
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool reads a frame's scale yet"))]
    pub fn dpi(&self) -> u32 {
        self.dpi
    }

    /// The frame's bytes, for the device to upload.
    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool uploads a frame yet"))]
    pub fn pixels(&self) -> &Pixels {
        &self.pixels
    }

    /// `point` in this frame's own pixels, or `None` outside it.
    pub fn to_frame(&self, point: VirtualPoint) -> Option<FramePoint> {
        self.bounds().contains(point).then(|| FramePoint {
            x: (point.x - self.origin.x) as u32,
            y: (point.y - self.origin.y) as u32,
        })
    }

    /// A pixel of this frame on the desktop.
    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool places a frame pixel yet"))]
    pub fn to_virtual(&self, point: FramePoint) -> VirtualPoint {
        VirtualPoint {
            x: self.origin.x + point.x as i32,
            y: self.origin.y + point.y as i32,
        }
    }

    /// The pixel at `point` in the frame's own pixels.
    fn pixel_at(&self, point: FramePoint) -> Option<Pixel> {
        if point.x >= self.width || point.y >= self.height {
            return None;
        }
        let start = (point.y as usize * self.width as usize + point.x as usize) * 4;
        let bytes = self.pixels.as_ref().get(start..start + 3)?;
        Some(Pixel {
            red: bytes[2],
            green: bytes[1],
            blue: bytes[0],
        })
    }
}

impl<Pixels: AsRef<[u8]>> PixelSource for Frame<Pixels> {
    fn pixel(&self, point: VirtualPoint) -> Option<Pixel> {
        self.pixel_at(self.to_frame(point)?)
    }
}

// #############
// # Frame set #
// #############

/// Every screen's frame of one session.
#[derive(Debug)]
pub struct FrameSet<Pixels> {
    frames: Vec<Frame<Pixels>>,
}

impl<Pixels: AsRef<[u8]>> FrameSet<Pixels> {
    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool freezes a screen yet"))]
    pub fn new(frames: Vec<Frame<Pixels>>) -> FrameSet<Pixels> {
        FrameSet { frames }
    }

    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool draws its frames yet"))]
    pub fn frames(&self) -> &[Frame<Pixels>] {
        &self.frames
    }

    /// The frame of the screen `point` is on, or `None` in a gap between
    /// screens: the one a measurement starting there stays on.
    #[cfg_attr(not(test), expect(dead_code, reason = "no screen tool measures yet"))]
    pub fn frame_holding(&self, point: VirtualPoint) -> Option<&Frame<Pixels>> {
        self.frames.iter().find(|frame| frame.bounds().contains(point))
    }
}

impl<Pixels: AsRef<[u8]>> PixelSource for FrameSet<Pixels> {
    fn pixel(&self, point: VirtualPoint) -> Option<Pixel> {
        self.frames.iter().find_map(|frame| frame.pixel(point))
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Frame, FramePoint, FrameSet, Pixel, PixelSource, VirtualRect};
    use crate::screen_tools::test_support::{GREY, TEAL, point, solid};

    /// A 150 percent laptop panel at the origin and a 100 percent screen to
    /// its right, shorter, so a gap lies under the second.
    fn desk() -> FrameSet<Vec<u8>> {
        FrameSet::new(vec![solid((0, 0), (1920, 1080), 144, GREY), solid((1920, 0), (1920, 1000), 96, TEAL)])
    }

    #[test]
    fn a_frame_needs_four_bytes_for_every_pixel() {
        let origin = point(0, 0);
        assert!(Frame::new(origin, 2, 2, 96, vec![0u8; 16]).is_some());
        assert!(Frame::new(origin, 2, 2, 96, vec![0u8; 15]).is_none());
        assert!(Frame::new(origin, 0, 0, 96, Vec::<u8>::new()).is_none());
        assert!(Frame::new(origin, 1, 1, 0, vec![0u8; 4]).is_none(), "a frame knows its scale");
    }

    #[test]
    fn a_desktop_point_maps_to_the_frame_of_its_screen_and_back() {
        let desk = desk();
        let (first, second) = (&desk.frames()[0], &desk.frames()[1]);
        assert_eq!(first.dpi(), 144);
        assert_eq!(second.dpi(), 96);
        assert_eq!(first.to_frame(point(1919, 10)), Some(FramePoint { x: 1919, y: 10 }));
        assert_eq!(first.to_frame(point(1920, 10)), None, "the first pixel of the next screen");
        assert_eq!(second.to_frame(point(1920, 10)), Some(FramePoint { x: 0, y: 10 }));
        assert_eq!(second.to_virtual(FramePoint { x: 0, y: 10 }), point(1920, 10));
        for (x, y) in [(0, 0), (1919, 1079), (1920, 0), (3839, 999), (2500, 400)] {
            let frame = desk.frame_holding(point(x, y)).expect("on a screen");
            let local = frame.to_frame(point(x, y)).expect("inside its own frame");
            assert_eq!(frame.to_virtual(local), point(x, y), "a round trip from ({x}, {y})");
        }
        assert!(desk.frame_holding(point(2000, 1050)).is_none(), "the gap under the shorter screen");
        assert!(desk.frame_holding(point(-1, 0)).is_none());
    }

    #[test]
    fn a_screen_left_of_the_main_one_has_a_negative_origin() {
        let left = solid((-1280, 200), (1280, 720), 120, TEAL);
        assert_eq!(left.bounds(), VirtualRect { left: -1280, top: 200, right: 0, bottom: 920 });
        assert_eq!(left.to_frame(point(-1280, 200)), Some(FramePoint { x: 0, y: 0 }));
        assert_eq!(left.to_frame(point(-1, 919)), Some(FramePoint { x: 1279, y: 719 }));
        assert_eq!(left.to_frame(point(0, 919)), None);
    }

    #[test]
    fn pixels_read_across_the_seam_and_one_frame_stops_at_its_edge() {
        let desk = desk();
        assert_eq!(desk.pixel(point(1919, 500)), Some(GREY));
        assert_eq!(desk.pixel(point(1920, 500)), Some(TEAL), "the neighbour's first column");
        assert_eq!(desk.pixel(point(2000, 1050)), None, "no pixel in the gap");
        assert_eq!(desk.frames()[0].pixel(point(1920, 500)), None, "one screen ends at its edge");
    }

    #[test]
    fn a_pixel_reads_its_channels_from_bgra_bytes() {
        let bytes = vec![1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255];
        let frame = Frame::new(point(100, 50), 2, 2, 96, bytes).expect("a whole frame");
        assert_eq!(frame.pixel(point(101, 51)), Some(Pixel { red: 12, green: 11, blue: 10 }));
        assert_eq!(frame.pixel(point(100, 50)), Some(Pixel { red: 3, green: 2, blue: 1 }));
        assert_eq!(frame.pixels().len(), 16);
    }

    #[test]
    fn a_point_outside_a_screen_clamps_to_its_last_pixel() {
        let screen = VirtualRect { left: 0, top: 0, right: 1920, bottom: 1080 };
        assert_eq!(screen.clamp(point(2100, 500)), (point(1919, 500), true));
        assert_eq!(screen.clamp(point(-5, -5)), (point(0, 0), true));
        assert_eq!(screen.clamp(point(10, 20)), (point(10, 20), false));
    }
}
