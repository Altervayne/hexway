//! The images the open card asks for: of which files, at what size, and how
//! much they can come to hold on the device.

// -- Crate Imports --
use super::card_tests::{card, holding, opened, opened_on};
use super::open::{CardKey, CardPointer, ShelfContent};
use crate::render::{DpiScale, MotionScale};
use crate::ui::{FileVersion, IconOf, IconRequest};

/// `files` pictures on the shelf.
fn pictures(files: usize) -> ShelfContent {
    let mut content = holding(files);
    for (index, slot) in content.slots.iter_mut().enumerate() {
        slot.thumbnail = Some(FileVersion { path: format!("C:\\{index}.png"), written: 1, bytes: 2 });
    }
    content
}

/// The bytes `requests` hold at most.
fn bytes(requests: &[IconRequest]) -> u32 {
    let height = |request: &IconRequest| if let IconOf::Thumbnail { height, .. } = request.of { height } else { request.pixels };
    requests.iter().map(|request| request.pixels * height(request) * 4).sum()
}

#[test]
fn only_files_that_answer_have_their_icons_asked_for() {
    let mut content = holding(3);
    content.slots[1].icon = None;
    let (mut notch, now) = opened(&content, 1024.0, MotionScale::Off);
    let scale = DpiScale::from_dots_per_inch(144);
    let asked = notch.icon_requests(scale);
    assert_eq!((asked.len(), asked[0].pixels), (2, 96));
    assert!(notch.draws_any(&[asked[1].key], scale) && !notch.draws_any(&[7], scale));
    notch.fold(now);
    assert!(notch.icon_requests(scale).is_empty() && notch.near(scale).is_none(), "none while it is closed");
}

#[test]
fn a_file_asks_for_its_icon_and_its_thumbnail_and_a_changed_file_for_another() {
    let requests = |written, bytes| {
        let mut content = holding(1);
        content.slots[0].thumbnail = Some(FileVersion { path: "C:\\a.png".to_owned(), written, bytes });
        let (notch, _) = opened(&content, 1920.0, MotionScale::Off);
        notch.icon_requests(DpiScale::from_dots_per_inch(144))
    };
    let first = requests(1, 2);
    assert_ne!(first[0].key, first[1].key);
    assert_eq!(requests(1, 2)[1].key, first[1].key);
    assert_ne!(requests(3, 2)[1].key, first[1].key, "written again");
    assert_ne!(requests(1, 4)[1].key, first[1].key, "another size");
}

#[test]
fn an_icon_and_a_thumbnail_are_asked_at_the_pixels_they_are_drawn_at() {
    let (notch, _) = opened(&pictures(1), 1280.0, MotionScale::Off);
    for (dpi, icon, thumbnail) in [(96, 64, (160, 112)), (120, 80, (200, 140)), (144, 96, (240, 168)), (192, 128, (320, 224)), (288, 192, (480, 336))] {
        let asked = notch.icon_requests(DpiScale::from_dots_per_inch(dpi));
        let IconOf::Thumbnail { height, .. } = asked[1].of else { panic!("a thumbnail") };
        assert_eq!((asked[0].pixels, (asked[1].pixels, height)), (icon, thumbnail), "{dpi}");
    }
}

#[test]
fn only_the_files_in_sight_and_a_row_on_either_side_have_images_wherever_the_rows_are() {
    let scale = DpiScale::from_dots_per_inch(96);
    let (mut notch, _) = opened(&pictures(50), 1920.0, MotionScale::Off);
    assert_eq!((card(&notch).in_sight(), notch.near(scale)), (0..24, Some(0..30)));
    notch.card_pointer(CardPointer::Wheel(-2.0));
    assert_eq!((card(&notch).in_sight(), notch.near(scale)), (6..36, Some(0..42)));
    notch.card_key(CardKey::First);
    notch.card_key(CardKey::Last);
    assert_eq!(notch.near(scale).expect("open").end, 50);
}

/// The device keeps 24 MiB for every window.
#[test]
fn a_full_shelf_s_images_stay_within_what_the_device_keeps_at_any_scale() {
    const MOST: u32 = 24 * 1024 * 1024;
    for (screen, dpi) in [((1920.0, 1080.0), 96), ((2560.0, 1440.0), 144), ((1920.0, 1080.0), 192), ((1280.0, 720.0), 288), ((2560.0, 1440.0), 288)] {
        for files in [6, 18, 40, 50] {
            let (mut notch, _) = opened_on(&pictures(files), screen, MotionScale::Off);
            let most = (0..50).map(|_| {
                notch.card_pointer(CardPointer::Wheel(-0.5));
                bytes(&notch.icon_requests(DpiScale::from_dots_per_inch(dpi)))
            });
            let most = most.max().expect("steps");
            assert!(most <= MOST, "{files} on {screen:?} at {dpi}: {most}");
        }
    }
}
