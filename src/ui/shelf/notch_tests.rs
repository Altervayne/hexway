//! The notch through a pointer's visit, on a clock of the test's own: what it
//! says, when it moves, and that at rest it asks for nothing.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::notch::{NotchFrame, ShelfNotch};
use super::words::ShelfSummary;
use crate::locale::{Catalog, offered_languages};
use crate::render::theme::Palette;
use crate::render::{DpiScale, LogicalSize, MotionScale, RenderDevice};

const BAND: LogicalSize = LogicalSize { width: 1024.0, height: 32.0 };
const FRAME: NotchFrame<'static> = NotchFrame { palette: &Palette::CORRIDOR, glass: None, tint: &[] };

fn ms(count: u64) -> Duration {
    Duration::from_millis(count)
}

fn holding(files: usize, latest: &str, motion: MotionScale) -> ShelfNotch {
    let device = RenderDevice::new().expect("a render device");
    let mut notch = ShelfNotch::new(false, BAND);
    notch.follow_motion(motion);
    notch.say(&ShelfSummary { files, latest: latest.to_owned(), unread: false }, Catalog::english(), &device.text_core().measure_context());
    notch
}

/// Step `notch` from `now` whenever it asks to be seen to. Returns when it
/// rests, and how many frames it took.
fn run(notch: &mut ShelfNotch, mut now: Instant) -> (Instant, usize) {
    let mut frames = 0;
    while let Some(wait) = notch.wait(now, false) {
        now += wait;
        frames += usize::from(notch.step(now));
        assert!(frames < 400, "it never rests");
    }
    (now, frames)
}

/// How wide and how deep the notch is.
fn size(notch: &ShelfNotch) -> (f32, f32) {
    let hanging = notch.glass_plate(&FRAME).hanging.expect("an outline");
    (2.0 * (hanging.middle - hanging.left[4].x), hanging.left[7].y)
}

#[test]
fn a_pointer_that_rests_on_it_has_it_said_and_one_that_leaves_has_it_fold_with_no_wait_left() {
    let mut notch = holding(3, "Invoice.pdf", MotionScale::Full);
    let now = Instant::now();
    assert_eq!((notch.wait(now, false), notch.moves(), size(&notch).1), (None, false, 39.0), "at rest");
    assert!(notch.point(true, now) && !notch.point(true, now), "moving on asks for no frame");
    assert_eq!(notch.wait(now, true), Some(ms(120)), "it waits for the pointer to rest");
    let (after, frames) = run(&mut notch, now);
    assert!(frames > 10 && after - now < ms(900), "{frames} frames in {:?}", after - now);
    assert_eq!((size(&notch).1, notch.moves(), notch.wait(after, false)), (69.0, false, None));
    assert!(notch.point(false, after));
    assert_eq!(notch.wait(after, true), Some(ms(220)));
    let (end, _) = run(&mut notch, after);
    assert_eq!((size(&notch).1, notch.moves(), notch.wait(end, false)), (39.0, false, None));
}

#[test]
fn folded_under_a_pointer_it_stays_at_rest_until_that_moves_on_it_again() {
    let now = Instant::now();
    let mut notch = holding(2, "a.txt", MotionScale::Full);
    let rest = size(&notch);
    assert!(!notch.fold(now), "at rest already");
    notch.point(true, now);
    assert!(notch.fold(now + ms(10)), "before it had said a word too");
    let (now, _) = run(&mut notch, now + ms(10));
    assert_eq!((size(&notch), notch.wait(now, false)), (rest, None));
    assert!(notch.point(true, now));
}

#[test]
fn a_pointer_that_only_crosses_it_moves_nothing() {
    let mut notch = holding(0, "", MotionScale::Full);
    let now = Instant::now();
    notch.point(true, now);
    notch.point(false, now + ms(60));
    assert_eq!(notch.wait(now + ms(60), false), None);
    assert!(!notch.step(now + ms(500)) && !notch.moves());
}

#[test]
fn with_reduced_motion_its_size_lands_at_once_and_words_fade_and_with_none_nothing_takes_time() {
    let now = Instant::now();
    for (motion, fades) in [(MotionScale::Reduced, true), (MotionScale::Off, false)] {
        let mut notch = holding(2, "a.txt", motion);
        notch.point(true, now);
        notch.step(now + ms(120));
        assert_eq!((size(&notch).1, notch.moves()), (69.0, fades), "{motion:?}");
        let (end, _) = run(&mut notch, now + ms(120));
        assert!(end - now <= ms(120 + 200), "{motion:?}: {:?}", end - now);
        notch.point(false, end);
        notch.step(end + ms(220));
        assert_eq!((size(&notch).1, notch.moves()), (39.0, fades), "{motion:?}");
    }
}

#[test]
fn a_composed_frame_or_its_own_timer_moves_it_on_and_never_both() {
    let mut notch = holding(1, "a.txt", MotionScale::Full);
    let now = Instant::now();
    notch.point(true, now);
    notch.step(now + ms(120));
    assert!(notch.moves());
    assert_eq!(notch.wait(now + ms(120), true), None);
    assert!(notch.wait(now + ms(120), false).is_some());
    notch.fold(now + ms(140));
    run(&mut notch, now + ms(140));
    assert_eq!(size(&notch).1, 39.0, "folded from halfway");
}

#[test]
fn what_it_says_fits_any_screen_in_every_language_and_never_grows_past_its_widest() {
    let device = RenderDevice::new().expect("a render device");
    let long = "Minutes of the general meeting with every annex and a very long name indeed, final version 3.docx";
    for language in offered_languages() {
        let catalog = Catalog::bundled(language).expect("bundled");
        for width in [1024.0_f32, 1365.0, 2560.0] {
            for (files, latest) in [(0, ""), (1, "a.txt"), (24, "Invoice.pdf"), (99, long)] {
                let mut notch = ShelfNotch::new(true, LogicalSize { width, height: 32.0 });
                notch.follow_motion(MotionScale::Off);
                notch.say(&ShelfSummary { files, latest: latest.to_owned(), unread: files == 0 }, catalog, &device.text_core().measure_context());
                let now = Instant::now();
                notch.point(true, now);
                notch.step(now + ms(120));
                let (wide, _) = size(&notch);
                // Its side leans, so halfway down it is narrower than asked.
                assert!((150.0..=460.5).contains(&wide), "{language:?} {width} {files}: {wide}");
            }
        }
    }
}

#[test]
fn its_window_shows_and_takes_clicks_on_its_shape_alone_at_every_scale() {
    for dpi in [96, 120, 144, 168, 192] {
        let scale = DpiScale::from_dots_per_inch(dpi);
        let notch = holding(1, "a.txt", MotionScale::Full);
        let reach = notch.reach(scale, &FRAME);
        let (band, under) = reach.split_first().expect("the band");
        assert_eq!((band.left, band.right, band.bottom), (0.0, 1024.0, 32.0), "{dpi}");
        assert!(!under.is_empty() && under.iter().all(|part| part.top >= 32.0 && part.right - part.left < 190.0), "{dpi}: {under:?}");
        let foot = under.last().expect("a row").bottom;
        assert!((39.0..=40.5).contains(&foot), "{dpi}: {foot}");
        let inside = |x: f32, y: f32| reach.iter().any(|part| x >= part.left && x < part.right && y >= part.top && y < part.bottom);
        assert!(inside(512.0, 36.0) && !inside(400.0, 34.0) && !inside(512.0, 42.0), "{dpi}: beside and under it clicks go through");
    }
}
