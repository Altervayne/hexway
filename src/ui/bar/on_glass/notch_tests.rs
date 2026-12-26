//! The notch and the bar over it as one: what both windows show, laid one on
//! the other. Nothing marks where one ends, nothing is drawn outside the
//! notch's window's region at any size of it, and the bar keeps its places.

// -- Std Imports --
use std::rc::Rc;
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::on_glass_tests::{bar_on, every_glass, top_bar};
use super::on_glass_tests::WIDTH;
use super::picture_tests::composed;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::{GlassBar, Palette, Rgb8, contrast_ratio};
use crate::render::{Color, DpiScale, LogicalRect, LogicalSize, MotionScale, RenderDevice};
use crate::ui::bar::BarSpec;
use crate::ui::{NotchFrame, ShelfContent, ShelfNotch, ShelfSlot, ShelfSummary};

const BAND: LogicalSize = LogicalSize { width: WIDTH as f32, height: 32.0 };

/// A look of the bar: its name, its style, its solid palette, and its glass.
pub(super) type Look = (String, BarStyle, Palette, Option<Rc<GlassBar>>);

pub(super) fn looks() -> Vec<Look> {
    let solid = [("premium", BarStyle::Premium), ("console", BarStyle::Console)].into_iter().flat_map(|(name, style)| {
        [("dark", Palette::CORRIDOR), ("light", Palette::CORRIDOR_LIGHT)].map(|(ground, palette)| (format!("{name}-{ground}"), style, palette, None))
    });
    let glass = every_glass().into_iter().map(|(name, glass)| (name, BarStyle::Premium, Palette::CORRIDOR, Some(glass)));
    solid.chain(glass).collect()
}

pub(super) fn notch(device: &RenderDevice, style: BarStyle, catalog: &Catalog, files: usize) -> ShelfNotch {
    let mut notch = ShelfNotch::new(style == BarStyle::Console, BAND);
    notch.follow_motion(MotionScale::Full);
    let latest = if files > 0 { "Invoice 2026-114.pdf".to_owned() } else { String::new() };
    notch.say(&ShelfSummary { files, latest, unread: false }, catalog, &device.text_core().measure_context());
    notch
}

/// `notch` after `visit` of a pointer resting on it, or at rest.
pub(super) fn visited(mut notch: ShelfNotch, visit: Duration) -> ShelfNotch {
    if visit.is_zero() {
        return notch;
    }
    let now = Instant::now();
    notch.point(true, now);
    let mut at = Duration::from_millis(120);
    while at <= visit {
        notch.step(now + at);
        at += Duration::from_millis(8);
    }
    notch
}

/// `notch` opened on `content`, once it is still.
pub(super) fn opened(device: &RenderDevice, mut notch: ShelfNotch, catalog: &Catalog, content: &ShelfContent) -> ShelfNotch {
    let mut now = Instant::now();
    notch.open(content, (catalog, &device.text_core().measure_context()), now);
    while let Some(wait) = notch.wait(now, false) {
        now += wait;
        notch.step(now);
    }
    notch
}

/// `notch` once files dragged over it have rested there, still.
pub(super) fn receiving(device: &RenderDevice, mut notch: ShelfNotch, catalog: &Catalog) -> ShelfNotch {
    let mut now = Instant::now();
    notch.drag(true, (catalog, &device.text_core().measure_context()), now);
    while let Some(wait) = notch.wait(now, false) {
        now += wait;
        notch.step(now);
    }
    notch
}

/// Four files, one of them gone.
fn four() -> ShelfContent {
    let slot = |index| ShelfSlot { name: format!("file {index}.txt"), detail: vec!["12 KB".to_owned()], gone: index == 2, away: false, folder: false, icon: None };
    ShelfContent { slots: (0..4).map(slot).collect(), notice: None }
}

/// The notch's window on its own, as premultiplied rows.
pub(super) fn drawn(device: &RenderDevice, notch: &ShelfNotch, frame: &NotchFrame<'_>, dpi: u32) -> (Vec<u8>, [u32; 2]) {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let size = [BAND.width, ShelfNotch::window_height()].map(|length| scale.logical_to_physical(length) as u32);
    let pixels = device.draw_pixels_at((size[0], size[1]), dpi, |context| notch.draw(context, frame)).expect("a frame");
    (pixels.bytes().to_vec(), size)
}

pub(super) fn lent_bar(style: BarStyle, glass: Option<&Rc<GlassBar>>) -> crate::ui::bar::Bar {
    let mut bar = bar_on(BarSpec { aesthetic: style, ..top_bar() }, glass);
    bar.set_ground_lent(true);
    bar
}

#[test]
fn nothing_is_drawn_outside_the_window_s_region_at_rest_and_on_the_way() {
    let device = RenderDevice::new().expect("a render device");
    const OPEN: u64 = u64::MAX;
    for (name, style, palette, glass) in looks() {
        for (dpi, visit) in [(96, 0), (144, 0), (96, 160), (120, 220), (144, 2000), (96, OPEN), (144, OPEN)] {
            let notch = match visit {
                OPEN => opened(&device, notch(&device, style, Catalog::english(), 4), Catalog::english(), &four()),
                visit => visited(notch(&device, style, Catalog::english(), 3), Duration::from_millis(visit)),
            };
            let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &[] };
            let (pixels, [width, _]) = drawn(&device, &notch, &frame, dpi);
            let scale = DpiScale::from_dots_per_inch(dpi);
            let reach: Vec<[u32; 4]> = notch
                .reach(scale, &frame)
                .iter()
                .map(|part| [part.left, part.top, part.right, part.bottom].map(|length| scale.logical_to_physical(length).max(0) as u32))
                .collect();
            // The light beside a smoked line fades out past it: the region cuts it there.
            let faint = if glass.as_ref().is_some_and(|glass| glass.finish.beam.is_some()) { 110 } else { 26 };
            for (at, pixel) in pixels.chunks_exact(4).enumerate() {
                let (x, y) = (at as u32 % width, at as u32 / width);
                let inside = reach.iter().any(|[left, top, right, bottom]| x >= *left && x < *right && y >= *top && y < *bottom);
                assert!(inside || pixel[3] <= faint, "{name} {dpi} after {visit}: {pixel:?} at {x} {y}");
            }
        }
    }
}

/// The line goes round the notch, so where the bar ends over it no row
/// differs from the ones beside it by more than the ground's own shading.
#[test]
fn no_seam_shows_between_the_bar_and_what_hangs_from_it() {
    let device = RenderDevice::new().expect("a render device");
    for (name, style, palette, glass) in looks() {
        let notch = notch(&device, style, Catalog::english(), 0);
        let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &[] };
        let (mut pixels, [width, _]) = drawn(&device, &notch, &frame, 96);
        let mut bar = lent_bar(style, glass.as_ref());
        let look = glass.as_ref().map_or(palette, |glass| glass.bar);
        let (over, _) = composed(&device, &mut bar, &look, 96);
        for (pixel, over) in pixels.chunks_exact_mut(4).zip(over.chunks_exact(4)) {
            let left = 255 - u32::from(over[3]);
            for (under, over) in pixel.iter_mut().zip(over) {
                *under = (u32::from(*over) + u32::from(*under) * left / 255) as u8;
            }
        }
        // Between two of the console's dots, right of the cell.
        let column = (width / 2 + 34) as usize;
        let at = |row: usize| &pixels[(row * width as usize + column) * 4..][..4];
        for row in 29..34 {
            let apart = at(row).iter().zip(at(row + 1)).map(|(one, other)| one.abs_diff(*other)).max().unwrap_or(255);
            assert!(apart <= 14, "{name}, from row {row}: {:?} {:?}", at(row), at(row + 1));
        }
    }
}

#[test]
fn one_piece_of_glass_lies_under_both_cut_to_the_shape_that_is_drawn() {
    let device = RenderDevice::new().expect("a render device");
    for (name, glass) in every_glass() {
        let mut bar = lent_bar(BarStyle::Premium, Some(&glass));
        let (bar_pixels, _) = composed(&device, &mut bar, &glass.bar, 96);
        assert!(bar.glass_plates().is_empty(), "{name}: the bar asks for none of its own");
        assert_eq!(&bar_pixels[(WIDTH as usize / 2 + 30) * 4..][..4], [0; 4], "{name}: and draws no ground");
        let notch = visited(notch(&device, BarStyle::Premium, Catalog::english(), 2), Duration::from_millis(200));
        let frame = NotchFrame { palette: &Palette::CORRIDOR, glass: Some(&glass), tint: &[] };
        let plate = notch.glass_plate(&frame);
        assert_eq!((plate.bounds.left, plate.bounds.top, plate.bounds.right), (0.0, 0.0, BAND.width));
        let outline = plate.hanging.expect("cut to an outline");
        let (pixels, [width, height]) = drawn(&device, &notch, &frame, 96);
        for row in 34..height {
            let filled = |x: f32| pixels[(row as usize * width as usize + x as usize) * 4 + 3] > 120;
            if let Some((left, right)) = outline.across(row as f32 + 0.5).filter(|_| (row as f32) < outline.left[7].y - 3.0) {
                assert!(filled(left + 3.0) && filled(right - 4.0), "{name}: row {row} is filled where glass is");
            }
        }
    }
}

#[test]
fn the_words_under_the_line_read_on_their_ground_over_white_and_black() {
    let device = RenderDevice::new().expect("a render device");
    for (name, style, palette, glass) in looks() {
        let notch = visited(notch(&device, style, Catalog::english(), 3), Duration::from_millis(2000));
        let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &[] };
        let (pixels, [width, _]) = drawn(&device, &notch, &frame, 96);
        let look = glass.as_ref().map_or(palette, |glass| glass.bar);
        // Under the cell and over the words, then under them.
        for row in [38_usize, 59] {
            let pixel = &pixels[(row * width as usize + width as usize / 2 + 40) * 4..][..4];
            for over in [0.0_f32, 1.0] {
                let left = 1.0 - f32::from(pixel[3]) / 255.0;
                let part = |channel: usize| (f32::from(pixel[channel]) + over * left * 255.0).round().min(255.0) as u8;
                let ground = Rgb8::new(part(2), part(1), part(0));
                let shown = |ink: Color| {
                    let [red, green, blue] = [ink.red, ink.green, ink.blue].map(|part| (part * 255.0).round() as u8);
                    contrast_ratio(Rgb8::new(red, green, blue), ground)
                };
                let [main, quiet] = [look.text_primary, look.text_secondary].map(shown);
                assert!(main >= 4.5 && quiet >= 4.5, "{name}, row {row} over {over}: {main:.2} {quiet:.2}");
            }
        }
    }
}

#[test]
fn every_word_of_the_card_reads_on_its_ground_over_white_and_black() {
    let device = RenderDevice::new().expect("a render device");
    for (name, style, palette, glass) in looks() {
        let notch = opened(&device, notch(&device, style, Catalog::english(), 4), Catalog::english(), &four());
        let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &[] };
        let (pixels, [width, _]) = drawn(&device, &notch, &frame, 96);
        let look = glass.as_ref().map_or(palette, |glass| glass.bar);
        // In the head row's middle, then between two slots down to their foot.
        for row in [47_usize, 90, 160, 205] {
            let pixel = &pixels[(row * width as usize + width as usize / 2) * 4..][..4];
            for over in [0.0_f32, 1.0] {
                let left = 1.0 - f32::from(pixel[3]) / 255.0;
                let part = |channel: usize| (f32::from(pixel[channel]) + over * left * 255.0).round().min(255.0) as u8;
                let ground = Rgb8::new(part(2), part(1), part(0));
                for ink in [look.text_primary, look.text_secondary] {
                    let [red, green, blue] = [ink.red, ink.green, ink.blue].map(|part| (part * 255.0).round() as u8);
                    let contrast = contrast_ratio(Rgb8::new(red, green, blue), ground);
                    assert!(contrast >= 4.5, "{name}, row {row} over {over}: {contrast:.2}");
                }
            }
        }
    }
}

#[test]
fn a_bar_on_the_notch_s_ground_keeps_every_place_and_leaves_the_notch_its_middle_at_1024() {
    let device = RenderDevice::new().expect("a render device");
    for style in [BarStyle::Premium, BarStyle::Console] {
        let (mut own, mut lent) = (bar_on(BarSpec { aesthetic: style, ..top_bar() }, None), lent_bar(style, None));
        for bar in [&mut own, &mut lent] {
            // 1024 wide at 150 percent.
            device.draw_pixels_at((1536, 48), 144, |context| bar.draw(context, &Palette::CORRIDOR)).expect("a frame");
        }
        let places = |bar: &crate::ui::bar::Bar| bar.layout.elements.iter().map(|element| (element.kind, element.visual, element.hit)).collect::<Vec<_>>();
        assert_eq!(places(&own), places(&lent), "{style:?}");
        assert_eq!(own.drawn_reach(Instant::now()), None);
        let reach = lent.drawn_reach(Instant::now()).expect("cut");
        let part = |left: f32, right: f32| LogicalRect { left, top: 0.0, right, bottom: 32.0 };
        assert_eq!(reach, [part(0.0, 446.0), part(578.0, 1024.0)]);
        for (kind, visual, _) in places(&lent) {
            assert!(visual.right <= 446.0 || visual.left >= 578.0, "{style:?}: {kind:?} stands under the notch's clicks");
        }
    }
}

#[test]
fn the_tile_under_a_drag_reads_and_stays_in_the_window_s_region_in_every_look() {
    let device = RenderDevice::new().expect("a render device");
    for (name, style, palette, glass) in looks() {
        let notch = receiving(&device, notch(&device, style, Catalog::english(), 4), Catalog::english());
        let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &[] };
        let (pixels, [width, _]) = drawn(&device, &notch, &frame, 96);
        let look = glass.as_ref().map_or(palette, |glass| glass.bar);
        // In the tile, clear of its glyph and its words.
        let pixel = &pixels[(50 * width as usize + width as usize / 2 + 30) * 4..][..4];
        assert_eq!(pixel[3], 255, "{name}: the tile is whole");
        let shown = |ink: Color| {
            let [red, green, blue] = [ink.red, ink.green, ink.blue].map(|part| (part * 255.0).round() as u8);
            contrast_ratio(Rgb8::new(red, green, blue), Rgb8::new(pixel[2], pixel[1], pixel[0]))
        };
        assert!(shown(look.on_accent) >= 4.5, "{name}: {:.2}", shown(look.on_accent));
        let foot = notch.reach(DpiScale::from_dots_per_inch(96), &frame).iter().map(|part| part.bottom).fold(0.0, f32::max);
        let below = pixels[(foot.ceil() as usize * width as usize) * 4..].chunks_exact(4).map(|pixel| pixel[3]).max();
        let faint = if glass.as_ref().is_some_and(|glass| glass.finish.beam.is_some()) { 110 } else { 26 };
        assert!(below.is_some_and(|alpha| alpha <= faint), "{name}: {below:?} under {foot}");
    }
}
