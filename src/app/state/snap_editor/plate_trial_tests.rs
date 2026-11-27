//! A text mark painted through `paint_document` on a render device made on
//! a thread of its own comes out as it does on the thread that paints the
//! editor: the plate an export lays over its frames matches the preview.

// -- Crate Imports --
use crate::platform::ImagePixels;
use crate::render::{DocumentView, RenderDevice};
use crate::screen_tools::{Document, MarkKind, Pixel, StillRect};
use crate::ui::{BaseStill, paint_document};

/// The plate's size, in pixels.
const SIZE: (u32, u32) = (320, 96);
/// The key the transparent base is uploaded under.
const BASE_KEY: u64 = 31;

/// A text mark with its plate over a transparent base, painted on a device
/// made on the calling thread.
fn painted_plate() -> Vec<u8> {
    let device = RenderDevice::new().expect("a render device");
    let (width, height) = SIZE;
    let clear = vec![0u8; (width * height * 4) as usize];
    let base_pixels = ImagePixels::new(width, height, clear.clone()).expect("a transparent base");
    device.upload_big_image(BASE_KEY, &base_pixels).expect("uploaded");
    let mut document = Document::new(width, height).expect("a document");
    let bounds = StillRect { left: 16.0, top: 16.0, right: 304.0, bottom: 80.0 };
    let text = MarkKind::Text { bounds, text: "Plate 0123 Ag".to_owned(), plate: true, wrap: None };
    document.add(text, Pixel { red: 250, green: 250, blue: 250 }, 24.0).expect("a text mark");
    let base = BaseStill { key: BASE_KEY, size: SIZE, bgra: &clear, scale: 1.0 };
    let drawn = device.draw_pixels_sized(width, height, |context| paint_document(context, &document, base, DocumentView::IDENTITY));
    device.release_big_image(BASE_KEY);
    drawn.expect("painted").bytes().to_vec()
}

#[test]
fn a_plate_painted_on_another_thread_matches_the_one_painted_here() {
    let here = painted_plate();
    let there = std::thread::spawn(painted_plate).join().expect("the painting thread finishes");
    assert_eq!(here.len(), there.len());
    assert!(here.chunks_exact(4).any(|pixel| pixel[3] != 0), "the plate is drawn");
    let most = here.iter().zip(&there).map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0);
    println!("trial g5 plate max_channel_diff={most}");
    assert!(most <= 2, "the largest channel difference is {most}");
}
