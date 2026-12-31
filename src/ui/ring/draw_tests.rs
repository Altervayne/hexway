use super::draw::{draw_ring, state_of};
use super::layout::{Content, cell_bounds, content, dashes, hexagon_corners, outline_points, plate_corners};
use super::plate::PlateState;
use super::tip::tip_box;
use super::words::{choose_items, tip_line};
use super::*;
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::render::theme::Palette;
use crate::render::{Color, LogicalRect, RenderDevice, TextStyle};
use crate::ring::{CELL_RADIUS, Cell};
use crate::ui::glyphs::glyph_set::{LOCK, SEQUENCE};

pub(super) const SIZES: [f32; 3] = [0.85, 1.0, 1.2];
pub(super) const STYLES: [BarStyle; 2] = [BarStyle::Premium, BarStyle::Console];
pub(super) const LONG: [&str; 8] = [
    "Open the quarterly client deliverables folder",
    "Morning setup for the client review calls",
    "Microsoft Teams (work) - Contoso tenant",
    "Restart the local development database",
    "Ouvrir le dossier des livrables trimestriels",
    "Disposition de conception \u{e0} trois \u{e9}crans",
    "Pr\u{e9}lever une couleur \u{e0} l'\u{e9}cran",
    "Supercalifragilisticexpialidocious",
];

pub(super) fn face(name: &str, why: Option<&str>) -> RingFace {
    RingFace { name: name.to_owned(), icon: RingIcon::Glyph(&LOCK), why: why.map(str::to_owned), tip_why: None, opens: false }
}

pub(super) fn stage(x: f32, y: f32, size: f32) -> RingStage {
    RingStage { centre: LogicalPoint { x, y }, size, screen: LogicalSize { width: 1280.0, height: 800.0 } }
}

/// Whether `point` is inside the sharp cell, to a tenth of a DIP.
pub(super) fn inside(cell: &Cell, stage: &RingStage, x: f32, y: f32) -> bool {
    let centre = stage.point(cell.centre);
    let radius = CELL_RADIUS as f32 * stage.size;
    let (across, down) = ((x - centre.x).abs(), (y - centre.y).abs());
    across <= radius * 0.866_026 + 0.1 && down <= radius - across / 1.732_050_8 + 0.1
}

fn rows(boxes: &Content) -> Vec<LogicalRect> {
    let names = boxes.names.iter().map(|(_, bounds)| *bounds);
    std::iter::once(boxes.icon).chain(names).chain(boxes.why.iter().map(|(_, bounds)| *bounds)).collect()
}

#[test]
fn every_two_line_name_and_reason_stays_in_its_cell() {
    let device = RenderDevice::new().expect("a render device");
    let measurer = device.text_core().measure_context();
    let measure = |text: &str| measurer.measure_text(text, TextStyle::Caption).width;
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        let mut faces: Vec<RingFace> = LONG.iter().map(|name| face(name, None)).collect();
        faces.push(face(LONG[0], Some("Not installed")));
        faces.push(choose_items(catalog));
        for size in SIZES {
            let stage = stage(640.0, 400.0, size);
            for count in 1..=8 {
                for cell in &Layout::comb(count, 0.0).cells {
                    for item in &faces {
                        let boxes = content(&measure, item, &stage, cell);
                        assert!(boxes.names.len() <= if item.why.is_some() { 1 } else { 2 });
                        // Every line but the last fits as wrapped; the last is cut in its box.
                        for (line, bounds) in &boxes.names[..boxes.names.len() - 1] {
                            assert!(measure(line) * boxes.name_size / 12.0 <= bounds.width() + 0.01, "{tag} {line}");
                        }
                        for bounds in rows(&boxes) {
                            for (x, y) in [(bounds.left, bounds.top), (bounds.right, bounds.top), (bounds.left, bounds.bottom), (bounds.right, bounds.bottom)] {
                                // The icon's corners and the text's: at the small size a
                                // line's far corner may graze the slanted edge.
                                assert!(inside(cell, &stage, x, y), "{tag} {size} {}: {x} {y}", item.name);
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn no_two_plates_overlap_for_1_to_8_items() {
    for size in SIZES {
        let stage = stage(640.0, 400.0, size);
        for count in 1..=8 {
            let cells = Layout::comb(count, 0.0).cells;
            let boxes: Vec<LogicalRect> = cells.iter().map(|cell| cell_bounds(&stage, cell)).collect();
            for (index, a) in boxes.iter().enumerate() {
                for b in &boxes[index + 1..] {
                    // Two upright hexagons are apart when some pair of sides is.
                    let between = ((b.left - a.left), (b.top - a.top));
                    let apart = [0.0, 60.0, 120.0_f32].iter().any(|side| {
                        let (sine, cosine) = side.to_radians().sin_cos();
                        (between.0 * cosine + between.1 * sine).abs() > a.width()
                    });
                    assert!(apart, "{size}: {count} items");
                }
            }
        }
    }
}

#[test]
fn every_tip_stays_on_screen_and_clear_of_the_ring() {
    let device = RenderDevice::new().expect("a render device");
    let measurer = device.text_core().measure_context();
    let layout = Layout::comb(8, 0.0);
    for tag in ["en", "fr"] {
        let catalog = Catalog::bundled(tag).expect("bundled");
        for name in LONG {
            let line = tip_line(&face(name, Some("Not installed")), catalog);
            assert!(line.starts_with(name) && line.ends_with("Not installed"));
            let width = measurer.measure_text(&line, TextStyle::Body).width;
            for (x, y) in [(200.0, 200.0), (1080.0, 200.0), (640.0, 600.0)] {
                for size in SIZES {
                    let stage = stage(x, y, size);
                    let tip = tip_box(&stage, &layout, None, width);
                    let ring = stage.rect(layout.extent());
                    assert!(tip.left >= 8.0 && tip.right <= 1272.0 && tip.top >= 8.0 && tip.bottom <= 800.0, "{tag} {tip:?}");
                    assert!(tip.top >= ring.bottom || tip.bottom <= ring.top, "{tag} {name} {size} {x} {y}");
                    assert!(width.ceil() + 20.0 <= tip.width() + 0.5, "{tag} {name}");
                }
            }
        }
    }
    assert!(tip_box(&stage(640.0, 600.0, 1.0), &layout, None, 80.0).bottom < 600.0);
    assert!(tip_box(&stage(640.0, 300.0, 1.0), &layout, None, 80.0).top > 300.0);
    // The way back stays in sight where there is room above.
    let under = Some(Point::new(0.0, 210.0));
    assert!(tip_box(&stage(640.0, 300.0, 1.0), &layout, under, 80.0).bottom < 300.0);
    assert!(tip_box(&stage(640.0, 190.0, 1.0), &layout, under, 80.0).top > 190.0);
    assert!(tip_box(&stage(640.0, 300.0, 1.0), &layout, Some(Point::new(0.0, -210.0)), 80.0).top > 300.0);
}

#[test]
fn a_slot_s_plate_follows_the_aim_and_the_item() {
    let faces = [Some(face("Lock", None)), None, Some(face("Blender", Some("Not installed")))];
    let layout = Layout::comb(3, 0.0);
    let state = |aim, index| {
        state_of(&RingView { aim, ..view(&faces, &layout) }, index)
    };
    assert_eq!(state(None, 0), PlateState::Rest);
    assert_eq!(state(Some(Aim::Slot(0)), 0), PlateState::Lit);
    assert_eq!(state(Some(Aim::Slot(1)), 1), PlateState::Empty);
    assert_eq!(state(None, 2), PlateState::Off { aimed: false });
    assert_eq!(state(Some(Aim::Slot(2)), 2), PlateState::Off { aimed: true });
}

#[test]
fn an_empty_cell_s_outline_is_dashed_all_round() {
    let bounds = LogicalRect { left: 0.0, top: 0.0, right: 84.0, bottom: 98.0 };
    let shapes = [(hexagon_corners(bounds), 0.0), (hexagon_corners(bounds), 10.0), (plate_corners(bounds, 6.0), 0.0), (plate_corners(bounds, 0.0), 10.0)];
    for (corners, corner) in shapes {
        let points = outline_points(&corners, corner);
        assert!(points.iter().all(|point| (-0.01..=84.01).contains(&point.x) && (-0.01..=98.01).contains(&point.y)));
        let around: f32 = (0..points.len())
            .map(|index| {
                let next = points[(index + 1) % points.len()];
                (next.x - points[index].x).hypot(next.y - points[index].y)
            })
            .sum();
        let inked: f32 = dashes(&points, 4.0).iter().map(|(a, b)| (b.x - a.x).hypot(b.y - a.y)).sum();
        assert!((inked - around / 2.0).abs() <= 4.0, "{inked} of {around}");
    }
}

#[test]
fn only_pictures_are_asked_for() {
    let mut picture = face("Firefox", None);
    picture.icon = RingIcon::Picture(IconOf::App("Firefox".to_owned()));
    let faces = [Some(face("Lock", None)), None, Some(picture)];
    let requests = icon_requests(&faces, DpiScale::from_dots_per_inch(144));
    assert_eq!(requests.iter().map(|request| request.pixels).collect::<Vec<_>>(), [30]);
}

/// `faces` at rest.
pub(super) fn view<'a>(faces: &'a [Option<RingFace>], layout: &'a Layout) -> RingView<'a> {
    RingView { faces, layout, aim: None, focus: None, numbers: false, first: None, centre_words: None, only: None }
}

const SIDE: u32 = 400;

/// The ring of `faces` drawn alone in a square, centred in it.
fn drawn(
    device: &RenderDevice,
    palette: &Palette,
    style: BarStyle,
    faces: &[Option<RingFace>],
    aim: Option<Aim>,
    only: Option<usize>,
) -> Vec<u8> {
    let layout = Layout::comb(faces.len(), 0.0);
    drawn_view(device, palette, style, &RingView { aim, centre_words: Some("Capture"), only, ..view(faces, &layout) })
}

pub(super) fn drawn_view(device: &RenderDevice, palette: &Palette, style: BarStyle, view: &RingView<'_>) -> Vec<u8> {
    let stage = RingStage {
        centre: LogicalPoint { x: 200.0, y: 200.0 },
        size: 1.0,
        screen: LogicalSize { width: 400.0, height: 800.0 },
    };
    device
        .draw_pixels(SIDE, 96, |context| draw_ring(context, palette, style, Catalog::english(), view, stage))
        .expect("drawn")
        .bytes()
        .to_vec()
}

/// The pixel at a point, as blue, green, red, alpha.
pub(super) fn pixel(bytes: &[u8], x: u32, y: u32) -> [u8; 4] {
    let at = ((y * SIDE + x) * 4) as usize;
    [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
}

pub(super) fn solid(color: Color) -> [u8; 4] {
    let byte = |channel: f32| (channel * 255.0).round() as u8;
    [byte(color.blue), byte(color.green), byte(color.red), 255]
}

#[test]
fn plates_draw_in_their_state_on_both_grounds_and_styles() {
    let device = RenderDevice::new().expect("a render device");
    let mut opening = face("Capture", None);
    opening.opens = true;
    opening.icon = RingIcon::Glyph(&SEQUENCE);
    let mut app = face("Firefox", None);
    app.icon = RingIcon::Picture(IconOf::App("Firefox".to_owned()));
    let faces = [Some(opening), Some(app), None, Some(face("Blender", Some("Not installed")))];
    // Inside the top cell and the bottom one, clear of their content.
    let (top, bottom) = ((200, 200 - 94 - 38), (200, 200 + 94 + 38));
    for palette in [Palette::CORRIDOR, Palette::CORRIDOR_LIGHT] {
        for style in STYLES {
            let rest = drawn(&device, &palette, style, &faces, None, None);
            assert_eq!(pixel(&rest, top.0, top.1)[3], 255);
            assert_eq!(pixel(&rest, bottom.0, bottom.1), solid(palette.surface_base));
            assert_eq!(pixel(&rest, 2, 2)[3], 0, "nothing round the ring");
            let lit = drawn(&device, &palette, style, &faces, Some(Aim::Slot(0)), None);
            assert_eq!(pixel(&lit, top.0, top.1), solid(palette.accent));
            let off = drawn(&device, &palette, style, &faces, Some(Aim::Slot(3)), None);
            assert_eq!(pixel(&off, bottom.0, bottom.1), solid(palette.surface_base));
            let hub = drawn(&device, &palette, style, &faces, Some(Aim::Hub), None);
            assert!(hub != rest);
            let running = drawn(&device, &palette, style, &faces, Some(Aim::Slot(0)), Some(0));
            assert!(pixel(&running, bottom.0, bottom.1)[3] < 80, "the others fade");
            assert_eq!(pixel(&running, top.0, top.1), solid(palette.accent));
        }
    }
}

#[test]
fn a_premium_corner_is_rounded_and_a_console_one_sharp() {
    let device = RenderDevice::new().expect("a render device");
    let faces = [Some(face("Lock", None))];
    // Just under the top cell's point.
    let tip_of_point = (200, 200 - 94 - 48);
    let palette = Palette::CORRIDOR;
    let premium = drawn(&device, &palette, BarStyle::Premium, &faces, Some(Aim::Slot(0)), Some(1));
    let console = drawn(&device, &palette, BarStyle::Console, &faces, Some(Aim::Slot(0)), Some(1));
    assert!(pixel(&console, tip_of_point.0, tip_of_point.1)[3] > 0);
    assert_eq!(pixel(&premium, tip_of_point.0, tip_of_point.1)[3], 0);
}

#[test]
fn an_item_shows_what_it_opens_and_a_second_ring_says_it_opens() {
    use crate::config::{RingTarget, TileTarget};
    let face = |target: Option<RingTarget>| super::ring_face("Item".to_owned(), target.as_ref(), None);
    let app = face(Some(RingTarget::Tile(TileTarget::App("Contoso.Notes".to_owned()))));
    assert!(matches!(app.icon, RingIcon::Picture(IconOf::App(name)) if name == "Contoso.Notes"));
    let folder = face(Some(RingTarget::Tile(TileTarget::Path(r"C:\Work".to_owned()))));
    assert!(matches!(folder.icon, RingIcon::Picture(IconOf::Path(_))));
    for target in [Some(RingTarget::Hive("work".to_owned())), Some(RingTarget::Tile(TileTarget::Url("https://a.b".to_owned()))), None] {
        let face = face(target);
        assert!(matches!(face.icon, RingIcon::Glyph(_)) && !face.opens && face.why.is_none());
    }
    assert!(super::second_ring_face("More".to_owned()).opens);
}
