//! The notch on its way between its sizes, as pixels: what it draws past its
//! outline, the light on its line, and where its cell stands.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::notch_tests::{BAND, drawn, four, lent_bar, looks, notch, opened, visited};
use super::picture_tests::composed;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{DpiScale, Hanging, LogicalPoint, RenderDevice};
use crate::ui::{NotchFrame, ShelfNotch};

/// `notch` `after` it set out on its way back from what a pointer had it say.
pub(super) fn folding(notch: ShelfNotch, after: Duration) -> ShelfNotch {
    let mut notch = visited(notch, Duration::from_millis(2000));
    let now = Instant::now();
    notch.point(false, now);
    let mut at = Duration::from_millis(220);
    while at <= Duration::from_millis(220) + after {
        notch.step(now + at);
        at += Duration::from_millis(8);
    }
    notch
}

/// `notch` over a maximized window, `after` that came, or still.
pub(super) fn flat(mut notch: ShelfNotch, after: Option<Duration>) -> ShelfNotch {
    let now = Instant::now();
    notch.lie_flat(true, now);
    let mut at = Duration::ZERO;
    while notch.moves() && after.is_none_or(|after| at < after) {
        at += Duration::from_millis(8);
        notch.step(now + at);
    }
    notch
}

/// The left side of `outline`, from the line to its foot, as near points.
fn side_of(outline: &Hanging) -> Vec<LogicalPoint> {
    let [first, second, third, fourth, fifth, sixth, seventh, eighth] = outline.left;
    let along = |[one, two, three, four]: [LogicalPoint; 4]| {
        (0..=300).map(move |step| {
            let (on, back) = (step as f32 / 300.0, 1.0 - step as f32 / 300.0);
            let share = [back * back * back, 3.0 * back * back * on, 3.0 * back * on * on, on * on * on];
            let sum = |part: fn(LogicalPoint) -> f32| [one, two, three, four].iter().zip(share).map(|(point, share)| part(*point) * share).sum();
            LogicalPoint { x: sum(|point| point.x), y: sum(|point| point.y) }
        })
    };
    let wall = [fourth, fourth, fifth, fifth];
    along([first, second, third, fourth]).chain(along(wall)).chain(along([fifth, sixth, seventh, eighth])).collect()
}

/// While it moves, the window's region is that of the larger of two sizes:
/// what is drawn past the outline would show there, and be cut off at rest.
#[test]
fn nothing_shows_past_the_line_and_its_light_stays_the_same_at_rest_and_both_ways() {
    let device = RenderDevice::new().expect("a render device");
    for (name, style, palette, glass) in looks() {
        let own = || notch(&device, style, Catalog::english(), 3);
        let line = glass.as_ref().map_or(1.0, |glass| glass.finish.line_width.max(1.0));
        let ms = Duration::from_millis;
        let open = || opened(&device, own(), Catalog::english(), &four());
        let stages = [("rest", own()), ("growing", visited(own(), ms(168))), ("further", visited(own(), ms(216))), ("folding", folding(own(), ms(40))), ("almost", folding(own(), ms(120))), ("flat", flat(own(), None)), ("card", open())];
        for dpi in [96, 144] {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let pixel = scale.device_pixel();
            let mut beside = Vec::new();
            for (stage, notch) in &stages {
                let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &[] };
                let outline = notch.glass_plate(&frame).hanging.expect("an outline");
                let (pixels, [width, _]) = drawn(&device, notch, &frame, dpi);
                let foot = outline.left[7].y;
                let side = side_of(&outline);
                for (at, drawn) in pixels.chunks_exact(4).enumerate().filter(|(_, drawn)| drawn[3] > 1) {
                    let (x, y) = (((at as u32 % width) as f32 + 0.5) * pixel, ((at as u32 / width) as f32 + 0.5) * pixel);
                    let x = if x > outline.middle { 2.0 * outline.middle - x } else { x };
                    if y <= outline.line || outline.across(y).is_some_and(|(left, _)| x >= left) {
                        continue;
                    }
                    let to_line = if x < outline.left[0].x { y - outline.line } else { f32::MAX };
                    let to_foot = if x > outline.left[7].x { (y - foot).max(0.0) } else { f32::MAX };
                    let away = side.iter().map(|point| (point.x - x).hypot(point.y - y)).fold(to_line.min(to_foot), f32::min);
                    // Half the line, and the pixel its soft edge ends in.
                    assert!(away <= line / 2.0 + pixel, "{name} {dpi} {stage}: {drawn:?} {away} past the line at {x} {y}");
                }
                if *stage == "card" {
                    continue;
                }
                // Down through the light, beside all of these.
                let column = scale.logical_to_physical(outline.middle - 150.0) as usize;
                beside.push((0..scale.logical_to_physical(BAND.height) as usize).flat_map(|row| pixels[(row * width as usize + column) * 4..][..4].to_vec()).collect::<Vec<u8>>());
            }
            assert!(beside.iter().all(|column| *column == beside[0]), "{name} {dpi}: the light is no other while it moves");
        }
    }
}

/// Level with what the bar shows once it lies flat, and with the notch on the
/// way there.
#[test]
fn the_cell_glides_to_the_middle_of_the_bar_as_the_notch_lies_flat_and_back() {
    let device = RenderDevice::new().expect("a render device");
    const DPI: u32 = 192;
    for style in [BarStyle::Premium, BarStyle::Console] {
        let middle = |notch: &ShelfNotch| {
            let frame = NotchFrame { palette: &Palette::CORRIDOR, glass: None, tint: &[] };
            let (pixels, [width, height]) = drawn(&device, notch, &frame, DPI);
            let accent = Palette::CORRIDOR.accent;
            let rim = [accent.blue, accent.green, accent.red].map(|part| (part * 255.0).round() as u8);
            // Down beside its count, where the accent draws nothing else over
            // the line.
            let line = (31.0 * DPI as f32 / 96.0) as u32;
            let rows: Vec<u32> = (0..height.min(line)).filter(|row| pixels[((row * width + width / 2 + 10) * 4) as usize..][..3].iter().zip(rim).all(|(one, other)| one.abs_diff(other) < 24)).collect();
            (rows[0] + rows[rows.len() - 1] + 1) as f32 / 2.0 * 96.0 / DPI as f32
        };
        let own = || notch(&device, style, Catalog::english(), 0);
        let way: Vec<f32> = (0..30).map(|frame| middle(&flat(own(), Some(Duration::from_millis(frame * 8))))).collect();
        let near = |one: f32, other: f32| (one - other).abs() <= 0.25;
        assert!(near(way[0], 19.0) && near(middle(&flat(own(), None)), BAND.height / 2.0), "{style:?}: {way:?}");
        assert!(way.windows(2).all(|two| two[1] <= two[0] && two[0] - two[1] <= 1.0), "{style:?}: no jump in {way:?}");
        let mut bar = lent_bar(style, None);
        composed(&device, &mut bar, &Palette::CORRIDOR, DPI);
        let level = bar.layout.elements.iter().filter(|element| ((element.visual.top + element.visual.bottom) / 2.0 - BAND.height / 2.0).abs() <= 0.5).count();
        assert!(level * 2 > bar.layout.elements.len(), "{style:?}: what the bar shows stands on that line");
        for held in [visited(own(), Duration::from_millis(168)), visited(own(), Duration::from_millis(2000))] {
            assert_eq!(middle(&held), way[0], "{style:?}: as deep as it goes");
        }
    }
}
