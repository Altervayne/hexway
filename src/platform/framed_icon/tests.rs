//! The framed answer told apart from real icons, on hand-built pixels.

// -- Crate Imports --
use super::{is_framed, looks_framed};
use crate::platform::ImagePixels;

/// A `side` square image coloured by `at`.
fn image(side: u32, at: impl Fn(u32, u32) -> [u8; 4]) -> ImagePixels {
    let bytes = (0..side).flat_map(|y| (0..side).map(move |x| (x, y))).flat_map(|(x, y)| at(x, y)).collect();
    ImagePixels::new(side, side, bytes).expect("an image")
}

const CLEAR: [u8; 4] = [0, 0, 0, 0];
const INK: [u8; 4] = [200, 100, 50, 255];

/// An icon with detail: a block with a gradient, off centre.
fn art(x: u32, y: u32) -> [u8; 4] {
    if (4..40).contains(&x) && (8..44).contains(&y) { [x as u8 * 4, y as u8 * 4, 90, 255] } else { CLEAR }
}

/// `small`'s art as the shell frames it at `side`.
fn framed(side: u32) -> ImagePixels {
    let offset = (side - 48) / 2;
    image(side, |x, y| {
        if x == 0 || y == 0 || x == side - 1 || y == side - 1 {
            [30, 30, 30, 45]
        } else if (offset..offset + 48).contains(&x) && (offset..offset + 48).contains(&y) {
            art(x - offset, y - offset)
        } else {
            CLEAR
        }
    })
}

#[test]
fn the_framed_answer_is_told_at_every_size_above_48() {
    let small = image(48, art);
    for side in [49, 50, 64, 72, 96, 108, 256, 512] {
        assert!(looks_framed(&framed(side)), "{side}");
        assert!(is_framed(&framed(side), &small), "{side}");
    }
}

#[test]
fn a_real_icon_is_never_taken_for_a_framed_one() {
    // Each drawn at its own scale, as a file holding both sizes gives them.
    let outline = |side: u32, alpha: u8| {
        image(side, move |x, y| {
            let edge = x.min(y).min(side - 1 - x).min(side - 1 - y);
            if edge < side / 48 { [0, 0, 0, alpha] } else { CLEAR }
        })
    };
    let plate = |side: u32| image(side, |_, _| INK);
    let round = |side: u32| {
        image(side, move |x, y| {
            let centre = |value: u32| value as f32 + 0.5 - side as f32 / 2.0;
            if centre(x).hypot(centre(y)) < side as f32 / 2.0 { INK } else { CLEAR }
        })
    };
    let dot = |side: u32| {
        image(side, move |x, y| {
            let near = |value: u32| (side * 7 / 16..side * 9 / 16).contains(&value);
            if near(x) && near(y) { INK } else { CLEAR }
        })
    };
    let blank = |side: u32| image(side, |_, _| CLEAR);
    for side in [64, 256] {
        for (name, large, small) in [
            ("an opaque outline", outline(side, 255), outline(48, 255)),
            ("a faint outline", outline(side, 60), outline(48, 60)),
            ("a full plate", plate(side), plate(48)),
            ("a round one", round(side), round(48)),
            ("a mostly empty one", dot(side), dot(48)),
            ("an empty one", blank(side), blank(48)),
        ] {
            assert!(!is_framed(&large, &small), "{name} at {side}");
        }
    }
}

#[test]
fn a_frame_around_another_picture_is_not_the_48_px_answer() {
    let other = image(48, |x, y| if art(x, y) == CLEAR { CLEAR } else { INK });
    assert!(!is_framed(&framed(64), &other));
    assert!(!is_framed(&framed(64), &image(32, art)), "not a 48 px answer");
    assert!(!looks_framed(&image(48, art)), "48 px is never asked again");
}
