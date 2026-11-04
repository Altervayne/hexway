//! The colour formats against exact maths: HSV and CMYK against the textbook
//! formulas, and typed values no colour writes exactly against the nearest
//! colour.

// -- Crate Imports --
use super::colour_parse::parse_colour;
use super::{Hsl, Rgb8};

/// The textbook HSV and CMYK over exact whole-number inputs, in `f64`.
fn reference(red: u32, green: u32, blue: u32) -> (String, String) {
    let (r, g, b) = (f64::from(red) / 255.0, f64::from(green) / 255.0, f64::from(blue) / 255.0);
    let (high, low) = (r.max(g).max(b), r.min(g).min(b));
    let chroma = high - low;
    let half_up = |value: f64| (value + 0.5 + 1e-9).floor() as u32;
    let hue = if chroma == 0.0 {
        0
    } else {
        let sector = if high == r { ((g - b) / chroma).rem_euclid(6.0) } else if high == g { (b - r) / chroma + 2.0 } else { (r - g) / chroma + 4.0 };
        half_up(sector * 60.0) % 360
    };
    let saturation = if high == 0.0 { 0 } else { half_up(chroma / high * 100.0) };
    let hsv = format!("hsv({hue}, {saturation}%, {}%)", half_up(high * 100.0));
    let cmyk = if high == 0.0 {
        "cmyk(0%, 0%, 0%, 100%)".to_owned()
    } else {
        let ink = |channel: f64| half_up((high - channel) / high * 100.0);
        format!("cmyk({}%, {}%, {}%, {}%)", ink(r), ink(g), ink(b), half_up((1.0 - high) * 100.0))
    };
    (hsv, cmyk)
}

#[test]
fn every_fifth_colour_matches_the_exact_hsv_and_cmyk() {
    for red in (0..=255).step_by(5) {
        for green in (0..=255).step_by(5) {
            for blue in (0..=255).step_by(5) {
                let colour = Rgb8::new(red as u8, green as u8, blue as u8);
                let (hsv, cmyk) = reference(red, green, blue);
                assert_eq!(colour.hsv_text(), hsv, "{}", colour.hex_text());
                assert_eq!(colour.cmyk_text(), cmyk, "{}", colour.hex_text());
            }
        }
    }
}

#[test]
fn the_edges_of_the_cube_match_the_exact_hsv_and_cmyk() {
    for red in [0, 1, 2, 127, 128, 254, 255] {
        for green in [0, 1, 2, 127, 128, 254, 255] {
            for blue in [0, 1, 2, 127, 128, 254, 255] {
                let colour = Rgb8::new(red as u8, green as u8, blue as u8);
                let (hsv, cmyk) = reference(red, green, blue);
                assert_eq!(colour.hsv_text(), hsv, "{}", colour.hex_text());
                assert_eq!(colour.cmyk_text(), cmyk, "{}", colour.hex_text());
            }
        }
    }
}

#[test]
fn typed_values_no_colour_writes_exactly_read_as_the_nearest_colour() {
    // Dark colours are few: every colour under 21 a channel, written as HSL.
    let mut written = std::collections::HashSet::new();
    for red in 0..=20 {
        for green in 0..=20 {
            for blue in 0..=20 {
                written.insert(Rgb8::new(red, green, blue).hsl_parts());
            }
        }
    }
    let (mut unwritable, mut writable) = (0, 0);
    for hue in (0..360).step_by(7) {
        for saturation in (10..=100).step_by(10) {
            for lightness in 1..=3 {
                let text = format!("hsl({hue}, {saturation}%, {lightness}%)");
                let read = parse_colour(&text).expect("a colour").colour.rgb;
                if written.contains(&(hue, saturation, lightness)) {
                    writable += 1;
                    assert_eq!(read.hsl_parts(), (hue, saturation, lightness), "{text}");
                } else {
                    unwritable += 1;
                    let point = Hsl { hue: hue as f32, saturation: saturation as f32 / 100.0, lightness: lightness as f32 / 100.0 };
                    assert_eq!(read, point.to_rgb8(), "{text}");
                }
            }
        }
    }
    assert!(unwritable > 0 && writable > 0, "{unwritable} unwritable, {writable} writable");
}
