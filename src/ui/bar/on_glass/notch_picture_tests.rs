//! The notch and its card as pictures, for eyes: every look on a wallpaper,
//! the bar over it, a part of the window its region cuts away left chequered.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::notch_moves_tests::{flat, folding};
use super::notch_tests::{drawn, lent_bar, looks, notch, opened, receiving, visited};
use super::picture_tests::{composed, png, wallpaper};
use crate::config::BarStyle;
use crate::locale::Catalog;
use crate::platform::ImagePixels;
use crate::render::{DpiScale, LogicalPoint, RenderDevice, Stop};

use crate::ui::copy::{SHELF_CLEARED, SHELF_FILES_ONLY};
use crate::ui::{CardKey, CardNotice, CardPointer, FileVersion, IconOf, NotchFrame, ShelfContent, ShelfFacts, ShelfNotch, ShelfSlot, shelf_detail};

/// What a sheet shows, and how much of the window's height it needs.
const STAGES: [(&str, f32); 12] =
    [("growing", 90.0), ("folding", 90.0), ("receive", 164.0), ("dragged", 270.0), ("rest", 44.0), ("flat", 44.0), ("hover", 74.0), ("card", 270.0), ("keyboard", 270.0), ("cleared", 100.0), ("empty", 100.0), ("thumbnails", 270.0)];

/// An icon as a shell gives one: a coloured disc on nothing.
fn icon(side: u32, key: u64) -> ImagePixels {
    let (middle, radius) = (side as i32 / 2, side as i32 * 2 / 5);
    let colour = [[200, 120, 40, 255], [60, 160, 90, 255], [70, 90, 210, 255]][(key % 3) as usize];
    let pixel = |x: i32, y: i32| if (x - middle).pow(2) + (y - middle).pow(2) < radius.pow(2) { colour } else { [0; 4] };
    let bytes = (0..side as i32).flat_map(|y| (0..side as i32).flat_map(move |x| pixel(x, y)));
    ImagePixels::new(side, side, bytes.collect()).expect("an icon")
}

/// Names and states of every kind a slot has.
fn files(catalog: &Catalog) -> Vec<ShelfSlot> {
    const NOW: i64 = 1_794_560_400;
    let hour = 3600;
    let of = |name: &str, bytes: Option<u64>, ago: i64, (gone, folder, icon): (bool, bool, bool)| {
        let facts = ShelfFacts { bytes, added: Some(NOW - ago), missing: gone, drive_absent: false };
        ShelfSlot {
            name: name.to_owned(),
            detail: shelf_detail(facts, (NOW, 0), catalog),
            gone,
            away: false,
            folder,
            icon: icon.then(|| IconOf::File(name.to_owned())),
            thumbnail: None,
        }
    };
    let mut files = vec![
        of("Invoice 2026-114.pdf", Some(184 * 1024), 20, (false, false, true)),
        of("Holiday pictures", None, 5 * 60, (false, true, true)),
        of("Minutes of the general meeting of December with every annex.pdf.exe", Some(48 * 1024 * 1024), 3 * hour, (false, false, true)),
        of("Q4 budget 26.xlsx", Some(612 * 1024), 26 * hour, (true, false, false)),
        of("notes.txt", None, 3 * 24 * hour, (false, false, false)),
        of("presentation_final_v3.pptx", Some(9 * 1024 * 1024), 9 * 24 * hour, (false, false, true)),
    ];
    files.extend((1..6).map(|index| of(&format!("scan {index}.png"), Some(1024 * 700), 10 * 24 * hour, (false, false, true))));
    files
}

/// Pictures of every shape, and a file with none, as PNGs written for Windows
/// to make their thumbnails of.
fn pictured(catalog: &Catalog) -> Vec<ShelfSlot> {
    let _apartment = crate::platform::ComApartment::enter_single_threaded();
    let folder = std::env::temp_dir().join(format!("hexway-thumbnail-pictures-{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a scratch folder");
    let names = ["landscape.png", "portrait.png", "transparent.png", "notes.txt", "white page.png", "dark photo.png"];
    let sizes = [(320, 180), (180, 320), (256, 256), (0, 0), (300, 220), (300, 220)];
    let mut slots = files(catalog);
    slots.truncate(names.len());
    for ((slot, name), (width, height)) in slots.iter_mut().zip(names).zip(sizes) {
        let path = folder.join(name);
        if width > 0 {
            std::fs::write(&path, crate::platform::encode_image(&painted(name, width, height)).expect("a PNG")).expect("written");
        }
        let path = path.to_string_lossy().into_owned();
        (slot.name, slot.gone, slot.folder) = (name.to_owned(), false, false);
        slot.icon = Some(IconOf::File(path.clone()));
        slot.thumbnail = (width > 0).then_some(FileVersion { path, written: 1, bytes: 1 });
    }
    slots
}

/// A sky over a field; a black ring on nothing; a plain white or dark page.
fn painted(name: &str, width: u32, height: u32) -> ImagePixels {
    let pixel = |x: u32, y: u32| match name {
        "white page.png" => [255, 255, 255, 255],
        "dark photo.png" => [36, 30, 28, 255],
        "transparent.png" => {
            let from = (x.abs_diff(width / 2).pow(2) + y.abs_diff(height / 2).pow(2)).isqrt();
            if (width / 4..width * 7 / 16).contains(&from) { [0, 0, 0, 255] } else { [0; 4] }
        }
        _ if y < height * 3 / 5 => [230, 170, 90, 255],
        _ => [60, 130, 70, 255],
    };
    let bytes = (0..height).flat_map(|y| (0..width).flat_map(move |x| pixel(x, y)));
    ImagePixels::new(width, height, bytes.collect()).expect("a picture")
}

/// The notch of `stage`, still.
fn staged(device: &RenderDevice, (style, catalog): (BarStyle, &Catalog), stage: &str) -> ShelfNotch {
    let own = |files| notch(device, style, catalog, files);
    let said = |key, undo| Some(CardNotice { text: catalog.text(key).to_owned(), undo });
    match stage {
        "rest" => own(3),
        "flat" => flat(own(3), None),
        "hover" => visited(own(3), Duration::from_millis(2000)),
        "growing" => visited(own(3), Duration::from_millis(200)),
        "folding" => folding(own(3), Duration::from_millis(60)),
        "receive" => receiving(device, own(3), catalog),
        "dragged" => {
            let mut slots = files(catalog);
            slots[1].away = true;
            opened(device, own(3), catalog, &ShelfContent { slots, notice: None })
        }
        "cleared" => opened(device, own(0), catalog, &ShelfContent { slots: Vec::new(), notice: said(SHELF_CLEARED, true) }),
        "empty" => opened(device, own(0), catalog, &ShelfContent::default()),
        "thumbnails" => opened(device, own(3), catalog, &ShelfContent { slots: pictured(catalog), notice: None }),
        "keyboard" => {
            let mut notch = opened(device, own(3), catalog, &ShelfContent { slots: files(catalog), notice: said(SHELF_FILES_ONLY, false) });
            for _ in 0..8 {
                notch.card_key(CardKey::Right);
            }
            notch
        }
        _ => {
            let mut notch = opened(device, own(3), catalog, &ShelfContent { slots: files(catalog), notice: None });
            notch.card_pointer(CardPointer::Moved(LogicalPoint { x: super::on_glass_tests::WIDTH as f32 / 2.0 - 280.0, y: 150.0 }));
            notch
        }
    }
}

/// Every stage in both languages at two scales, each sheet Premium and Console
/// on both grounds and then each glass: `HEXWAY_PICTURES` names the folder.
#[test]
#[ignore = "writes pictures"]
fn the_notch_is_written_as_pictures() {
    let folder = std::path::PathBuf::from(std::env::var("HEXWAY_PICTURES").expect("a folder"));
    let device = RenderDevice::new().expect("a render device");
    for (code, catalog) in [("en", Catalog::english()), ("fr", Catalog::bundled("fr").expect("bundled"))] {
        for (dpi, (stage, foot)) in [96, 144].into_iter().flat_map(|dpi| STAGES.map(|stage| (dpi, stage))) {
            let scale = DpiScale::from_dots_per_inch(dpi);
            let (mut rows, mut size) = (Vec::new(), [0, 0]);
            for (_, style, palette, glass) in looks() {
                let notch = staged(&device, (style, catalog), stage);
                for request in notch.icon_requests(scale) {
                    let made = match &request.of {
                        IconOf::Thumbnail { file, height } => match crate::platform::file_thumbnail(file.path.as_ref(), (request.pixels, *height)) {
                            crate::platform::IconResult::Pixels(pixels) => pixels,
                            none => panic!("no thumbnail: {none:?}"),
                        },
                        _ => icon(request.pixels, request.key),
                    };
                    device.upload_image(request.key, &made).expect("an uploaded picture");
                }
                let mut bar = lent_bar(style, glass.as_ref());
                let look = glass.as_ref().map_or(palette, |glass| glass.bar);
                let (over, _) = composed(&device, &mut bar, &look, dpi);
                let tint: Vec<Stop> = glass.as_deref().map(|glass| bar.glass_tint(glass)).unwrap_or_default();
                let frame = NotchFrame { palette: &palette, glass: glass.as_deref(), tint: &tint };
                let (pixels, [width, _]) = drawn(&device, &notch, &frame, dpi);
                let height = scale.logical_to_physical(foot) as u32;
                let reach = notch.reach(scale, &frame);
                size = [width, size[1] + height];
                for (at, pixel) in pixels.chunks_exact(4).take((width * height) as usize).enumerate() {
                    let (x, y) = (at as u32 % width, at as u32 / width);
                    let (left, top) = (scale.physical_to_logical(x as i32) + 0.01, scale.physical_to_logical(y as i32) + 0.01);
                    let shows = reach.iter().any(|part| part.contains(LogicalPoint { x: left, y: top }));
                    let behind = wallpaper(x as f32 / width as f32, 0.4);
                    let sharp = if !shows && (x / 6 + y / 6) % 2 == 0 { 0.8 } else { 1.0 };
                    let bar = over.get(at * 4..at * 4 + 4).unwrap_or(&[0; 4]);
                    rows.extend([2, 1, 0].map(|channel: usize| {
                        let blend = |under: f32, over: &[u8]| f32::from(over[channel]) + under * (1.0 - f32::from(over[3]) / 255.0);
                        let ground = behind[2 - channel] * sharp;
                        blend(if shows { blend(ground, pixel) } else { ground }, bar).round().min(255.0) as u8
                    }));
                }
            }
            let file = format!("notch-{stage}-{code}-{}.png", dpi * 100 / 96);
            std::fs::write(folder.join(file), png(&rows, size[0], size[1])).expect("written");
        }
    }
}
