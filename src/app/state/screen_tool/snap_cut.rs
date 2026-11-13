//! What a capture reads from the frozen desktop: the pixels of a region or of
//! every screen, as an image the output worker takes, and the windows under
//! the pointer at the freeze, with their child rectangles clipped to them,
//! named by their program where a name is said. The rules are the screen
//! tools' (`crop`, `window_hits`); this only moves between the platform's
//! types and theirs.

// -- Crate Imports --
use crate::platform::{ImagePixels, ScreenRectangle, WindowHit, process_facts, window_process, windows_at_freeze};
use crate::screen_tools::{FrameSet, HitWindow, VirtualRect, crop, fit_within, stitch, uncapturable_in};

/// The apps among `windows` that refuse capture and show in `area`, by
/// the name of their program; the first one's is said.
pub(super) fn hidden_app(windows: &[HitWindow], area: VirtualRect) -> Option<String> {
    let window = uncapturable_in(windows, area).into_iter().next()?;
    program_name(window.id())
}

/// The file name, without its extension, of the program a window belongs to.
pub(super) fn program_name(window: isize) -> Option<String> {
    let image = process_facts(window_process(window)?).image_path;
    let name = std::path::Path::new(&image).file_stem()?.to_string_lossy().into_owned();
    (!name.is_empty()).then_some(name)
}

/// The pixels of `area`, or of every screen at its place when `area` is
/// `None`. `None` when the area holds no pixel of any screen.
pub(super) fn cut_image(frames: &FrameSet<ImagePixels>, area: Option<VirtualRect>) -> Option<ImagePixels> {
    let picture = match area {
        Some(area) => crop(frames, area)?,
        None => stitch(frames)?,
    };
    ImagePixels::new(picture.width, picture.height, picture.bytes)
}

/// The size of a thumbnail of `image` that fits `width` by `height`, its
/// ratio kept; a small image keeps its size.
pub(super) fn thumbnail_size(image: &ImagePixels, (width, height): (u32, u32)) -> (u32, u32) {
    let (wide, tall) = (u64::from(image.width()), u64::from(image.height()));
    if wide * u64::from(height) >= tall * u64::from(width) {
        fit_within(image.width(), image.height(), width)
    } else {
        let scaled = fit_within(image.height(), image.width(), height);
        (scaled.1, scaled.0)
    }
}

/// The windows on the desktop now, topmost first, ready to hit-test, and
/// their names in the same order: the title, or the program's name for a
/// window with none.
pub(super) fn hit_windows_now() -> (Vec<HitWindow>, Vec<String>) {
    let windows = windows_at_freeze();
    let name = |window: WindowHit| match window.title.is_empty() {
        true => program_name(window.bits).unwrap_or_default(),
        false => window.title,
    };
    (hit_windows(&windows), windows.into_iter().map(name).collect())
}

fn hit_windows(windows: &[WindowHit]) -> Vec<HitWindow> {
    let rect = |rectangle: ScreenRectangle| VirtualRect {
        left: rectangle.left,
        top: rectangle.top,
        right: rectangle.right,
        bottom: rectangle.bottom,
    };
    windows
        .iter()
        .map(|window| {
            let children: Vec<VirtualRect> = window.children.iter().map(|child| rect(*child)).collect();
            HitWindow::new(window.bits, rect(window.frame), &children, window.capturable)
        })
        .collect()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{cut_image, hit_windows, thumbnail_size};
    use crate::platform::{ImagePixels, ScreenRectangle, WindowHit};
    use crate::screen_tools::{Frame, FrameSet, VirtualPoint, VirtualRect, uncapturable_in, window_at};

    fn frame(left: i32, top: i32, width: u32, height: u32, bgra: [u8; 4]) -> Frame<ImagePixels> {
        let pixels = ImagePixels::new(width, height, bgra.repeat(width as usize * height as usize)).unwrap();
        Frame::new(VirtualPoint { x: left, y: top }, width, height, 96, pixels).expect("a whole frame")
    }

    fn rectangle(left: i32, top: i32, right: i32, bottom: i32) -> ScreenRectangle {
        ScreenRectangle { left, top, right, bottom }
    }

    #[test]
    fn a_region_and_the_whole_desktop_are_cut_from_the_same_frames() {
        let frames = FrameSet::new(vec![frame(0, 0, 4, 4, [1, 2, 3, 255]), frame(4, 0, 4, 2, [4, 5, 6, 255])]);
        let region = cut_image(&frames, Some(VirtualRect { left: 2, top: 1, right: 6, bottom: 3 })).expect("a region");
        assert_eq!((region.width(), region.height()), (4, 2));
        let all = cut_image(&frames, None).expect("every screen");
        assert_eq!((all.width(), all.height()), (8, 4));
        assert_eq!(all.bytes().chunks_exact(4).filter(|pixel| pixel[3] == 0).count(), 8, "the gap is transparent");
        assert!(cut_image(&frames, Some(VirtualRect { left: 50, top: 50, right: 60, bottom: 60 })).is_none());
        assert_eq!(thumbnail_size(&all, (4, 4)), (4, 2));
        assert_eq!(thumbnail_size(&all, (80, 56)), (8, 4), "never enlarged");
        let tall = ImagePixels::new(20, 40, [0, 0, 0, 255].repeat(800)).unwrap();
        assert_eq!(thumbnail_size(&tall, (80, 10)), (5, 10), "a tall picture fits the height");
        let wide = ImagePixels::new(400, 100, [0, 0, 0, 255].repeat(40_000)).unwrap();
        assert_eq!(thumbnail_size(&wide, (80, 56)), (80, 20), "a wide one fits the width");
    }

    #[test]
    fn the_platform_windows_become_hit_windows_with_their_children_clipped() {
        let windows = [
            WindowHit { bits: 7, frame: rectangle(0, 0, 100, 100), children: vec![rectangle(50, 50, 200, 200)], capturable: false, title: String::new() },
            WindowHit { bits: 8, frame: rectangle(0, 0, 400, 400), children: Vec::new(), capturable: true, title: String::new() },
        ];
        let hits = hit_windows(&windows);
        assert_eq!(hits.len(), 2);
        let top = window_at(&hits, VirtualPoint { x: 60, y: 60 }).expect("the front window");
        assert_eq!((top.id(), top.capturable()), (7, false));
        assert_eq!(
            top.children_at(VirtualPoint { x: 60, y: 60 }),
            [VirtualRect { left: 50, top: 50, right: 100, bottom: 100 }]
        );
        assert_eq!(window_at(&hits, VirtualPoint { x: 300, y: 300 }).map(|window| window.id()), Some(8));
        let region = VirtualRect { left: 90, top: 90, right: 300, bottom: 300 };
        assert_eq!(uncapturable_in(&hits, region).iter().map(|window| window.id()).collect::<Vec<_>>(), [7]);
    }
}
