//! The thumbnail's rules, and Windows' own maker on small PNGs written to a
//! scratch folder.

// -- Std Imports --
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::time::Duration;

// -- Windows Imports --
use windows::Win32::UI::Shell::{SIIGBF_INCACHEONLY, SIIGBF_THUMBNAILONLY};

// -- Crate Imports --
use super::{file_thumbnail, fitted, flags_for, flags_of, within};
use crate::config::scratch::ScratchDirectory;
use crate::platform::com::ComApartment;
use crate::platform::{IconResult, ImagePixels, encode_image};

/// `width` by `height`, opaque on the left half and clear on the right.
fn half_clear(width: u32, height: u32) -> ImagePixels {
    let pixel = |x: u32| if x < width / 2 { [40, 160, 220, 255] } else { [0; 4] };
    let bytes = (0..height).flat_map(|_| (0..width).flat_map(pixel)).collect();
    ImagePixels::new(width, height, bytes).expect("pixels")
}

#[test]
fn windows_makes_a_picture_s_thumbnail_in_its_proportions_with_its_clear_parts() {
    let _apartment = ComApartment::enter_single_threaded();
    let scratch = ScratchDirectory::new("thumbnail_png");
    for (name, size, made) in [("wide.png", (200, 100), (48, 24)), ("tall.png", (100, 200), (24, 48))] {
        let path = scratch.write(name, &encode_image(&half_clear(size.0, size.1)).expect("a PNG"));
        let IconResult::Pixels(pixels) = file_thumbnail(&path, 48) else {
            panic!("no thumbnail for {name}");
        };
        assert_eq!((pixels.width(), pixels.height()), made, "{name}");
        let alpha = |x: u32| pixels.bytes()[((pixels.height() / 2 * pixels.width() + x) * 4 + 3) as usize];
        assert_eq!((alpha(2), alpha(pixels.width() - 3)), (255, 0), "{name}: its clear half stays clear");
    }
}

#[test]
fn a_type_with_no_handler_a_folder_and_a_missing_file_have_no_thumbnail() {
    let _apartment = ComApartment::enter_single_threaded();
    let scratch = ScratchDirectory::new("thumbnail_none");
    let odd = scratch.write("notes.hexway-no-such-type", b"words");
    for path in [odd, scratch.path.clone(), scratch.path.join("gone.png")] {
        assert_eq!(file_thumbnail(&path, 48), IconResult::Unavailable, "{path:?}");
    }
}

#[test]
fn a_network_path_and_a_shortcut_are_never_asked_and_a_cloud_file_only_the_cache() {
    let scratch = ScratchDirectory::new("thumbnail_refused");
    assert_eq!(flags_for(r"\\server\share\photo.png".as_ref()), None);
    for name in ["a.lnk", "b.URL", "c.library-ms"] {
        assert_eq!(flags_for(&scratch.write(name, b"x")), None, "{name}");
    }
    assert_eq!(flags_for(&scratch.write("here.png", b"x")), Some(SIIGBF_THUMBNAILONLY));
    for attribute in [0x1000, 0x0004_0000, 0x0040_0000] {
        assert_eq!(flags_of(0x20 | attribute), SIIGBF_THUMBNAILONLY | SIIGBF_INCACHEONLY, "{attribute:#x}");
    }
    assert_eq!(flags_of(0x20), SIIGBF_THUMBNAILONLY);
}

#[test]
fn a_thumbnail_larger_than_asked_is_shrunk_in_proportion() {
    let _apartment = ComApartment::enter_single_threaded();
    let shrunk = fitted(half_clear(96, 54), 48).expect("shrunk");
    assert_eq!((shrunk.width(), shrunk.height()), (48, 27));
    let kept = fitted(half_clear(16, 8), 48).expect("kept");
    assert_eq!((kept.width(), kept.height()), (16, 8));
}

#[test]
fn a_handler_that_hangs_or_fails_costs_its_own_call_and_no_thread_is_added_past_the_most() {
    static OUT: AtomicUsize = AtomicUsize::new(0);
    let short = Duration::from_millis(50);
    let (release, held) = channel::<()>();
    assert_eq!(within(short, &OUT, 2, move || held.recv().is_ok()), None, "it hangs");
    assert_eq!(within(Duration::from_secs(5), &OUT, 2, || 7), Some(7), "the next is served");
    assert_eq!(within(Duration::from_secs(5), &OUT, 2, || panic!("a handler fails")), None::<u32>);
    while OUT.load(Ordering::SeqCst) > 1 {
        std::thread::yield_now();
    }
    assert_eq!(within(Duration::from_secs(5), &OUT, 1, || 7), None, "the one left behind fills the most");
    release.send(()).expect("still held");
    while OUT.load(Ordering::SeqCst) > 0 {
        std::thread::yield_now();
    }
}
