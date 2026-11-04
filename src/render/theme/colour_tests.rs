//! The colour formats: every one parsed and written, the edge cases, the
//! round trips, and HSV and CMYK against the textbook formulas.

// -- Crate Imports --
use super::colour_formats::{Colour, ColourFormat, OPAQUE, alpha_text};
use super::colour_parse::{Parsed, parse_colour};
use super::Rgb8;

fn parsed(text: &str) -> Parsed {
    parse_colour(text).unwrap_or_else(|| panic!("{text:?} should parse"))
}

fn colour(text: &str) -> Colour {
    parsed(text).colour
}

fn orange() -> Colour {
    Colour { rgb: Rgb8::new(242, 140, 40), alpha: OPAQUE }
}

#[test]
fn every_format_writes_the_colour() {
    let orange = orange();
    assert_eq!(orange.hex_text(), "#F28C28");
    assert_eq!(orange.rgb_text(), "rgb(242, 140, 40)");
    assert_eq!(orange.rgba_text(), "rgba(242, 140, 40, 1)");
    assert_eq!(orange.hsl_text(), "hsl(30, 89%, 55%)");
    assert_eq!(orange.hsv_text(), "hsv(30, 83%, 95%)");
    assert_eq!(orange.cmyk_text(), "cmyk(0%, 42%, 83%, 5%)");
    let half = Colour { alpha: 128, ..orange };
    assert_eq!(half.hex_text(), "#F28C2880");
    assert_eq!(half.rgba_text(), "rgba(242, 140, 40, 0.5)");
    assert_eq!(half.hsl_text(), "hsla(30, 89%, 55%, 0.5)");
}

#[test]
fn every_format_parses_to_the_same_colour() {
    for text in [
        "#F28C28",
        "#f28c28",
        "#F28C28FF",
        "rgb(242, 140, 40)",
        "rgb(242 140 40)",
        "RGB( 242 ,140,40 )",
        "rgba(242, 140, 40, 1)",
        "rgb(242 140 40 / 100%)",
        "rgb(94.9%, 54.9%, 15.7%)",
    ] {
        assert_eq!(colour(text).rgb, orange().rgb, "{text}");
    }
    // HSL, HSV and CMYK in whole numbers name a nearby colour, which writes
    // back as the same text.
    for text in ["hsl(30, 89%, 55%)", "hsl(30deg 89% 55%)", "hsla(30, 89%, 55%, 1)"] {
        assert_eq!(colour(text).rgb.hsl_text(), "hsl(30, 89%, 55%)", "{text}");
    }
    assert_eq!(colour("hsv(30, 83%, 95%)").rgb.hsv_text(), "hsv(30, 83%, 95%)");
    for text in ["cmyk(0%, 42%, 83%, 5%)", "cmyk(0 42 83 5)"] {
        assert_eq!(colour(text).rgb.cmyk_text(), "cmyk(0%, 42%, 83%, 5%)", "{text}");
    }
    assert_eq!(colour("hsl(0, 100%, 50%)").rgb, Rgb8::new(255, 0, 0));
    assert_eq!(colour("hsv(240, 100%, 100%)").rgb, Rgb8::new(0, 0, 255));
    assert_eq!(colour("cmyk(100%, 0%, 100%, 0%)").rgb, Rgb8::new(0, 255, 0));
}

#[test]
fn short_hex_expands_each_digit() {
    assert_eq!(colour("#fa3").rgb, Rgb8::new(0xFF, 0xAA, 0x33));
    let short = colour("#fa38");
    assert_eq!((short.rgb, short.alpha), (Rgb8::new(0xFF, 0xAA, 0x33), 0x88));
    assert!(parsed("#fa38").had_alpha && !parsed("#fa3").had_alpha);
}

#[test]
fn the_format_and_the_alpha_are_reported() {
    assert_eq!(parsed("#fff").format, ColourFormat::Hex);
    assert_eq!(parsed("rgba(1, 2, 3, 1)").format, ColourFormat::Rgb);
    assert_eq!(parsed("hsla(1, 2%, 3%, 1)").format, ColourFormat::Hsl);
    assert_eq!(parsed("hsv(1, 2%, 3%)").format, ColourFormat::Hsv);
    assert_eq!(parsed("cmyk(1%, 2%, 3%, 4%)").format, ColourFormat::Cmyk);
    assert!(parsed("rgba(1, 2, 3, 1)").had_alpha, "an opaque alpha was still typed");
    assert!(!parsed("rgb(1, 2, 3)").had_alpha);
}

#[test]
fn alpha_reads_as_a_fraction_or_a_percentage() {
    assert_eq!(colour("rgba(0, 0, 0, 0)").alpha, 0);
    assert_eq!(colour("rgba(0, 0, 0, 1)").alpha, OPAQUE);
    assert_eq!(colour("rgba(0, 0, 0, 0.5)").alpha, 128);
    assert_eq!(colour("rgb(0 0 0 / 50%)").alpha, 128);
    assert_eq!(colour("hsla(0, 0%, 0%, .2)").alpha, 51);
    assert_eq!(colour("#00000000").alpha, 0);
    assert_eq!(colour("rgba(0, 0, 0, 0)").rgba_text(), "rgba(0, 0, 0, 0)");
}

#[test]
fn a_grey_has_hue_zero_and_black_is_all_key() {
    let grey = Rgb8::new(128, 128, 128);
    assert_eq!(grey.hsl_text(), "hsl(0, 0%, 50%)");
    assert_eq!(grey.hsv_text(), "hsv(0, 0%, 50%)");
    assert_eq!(grey.cmyk_text(), "cmyk(0%, 0%, 0%, 50%)");
    assert_eq!(Rgb8::new(0, 0, 0).hsv_text(), "hsv(0, 0%, 0%)");
    assert_eq!(Rgb8::new(0, 0, 0).cmyk_text(), "cmyk(0%, 0%, 0%, 100%)");
    assert_eq!(Rgb8::new(255, 255, 255).cmyk_text(), "cmyk(0%, 0%, 0%, 0%)");
    assert_eq!(colour("cmyk(0%, 0%, 0%, 100%)").rgb, Rgb8::new(0, 0, 0));
    assert_eq!(colour("hsl(200, 100%, 0%)").rgb, Rgb8::new(0, 0, 0));
}

#[test]
fn a_hue_wraps_and_a_tie_rounds_up() {
    assert_eq!(colour("hsl(390, 100%, 50%)").rgb, colour("hsl(30, 100%, 50%)").rgb);
    assert_eq!(colour("hsl(-30, 100%, 50%)").rgb, colour("hsl(330, 100%, 50%)").rgb);
    assert_eq!(colour("hsl(360, 100%, 50%)").rgb, Rgb8::new(255, 0, 0));
    assert_eq!(colour("rgb(50%, 50%, 50%)").rgb, Rgb8::new(128, 128, 128));
    assert_eq!(colour("rgb(127.5, 0, 0)").rgb, Rgb8::new(128, 0, 0));
    assert_eq!(colour("hsl(-30deg, 100%, 50%)").rgb, colour("hsl(330, 100%, 50%)").rgb);
    assert_eq!(parse_colour(&format!("hsl({}, 50%, 50%)", "9".repeat(310))), None, "no hue past a float's range");
}

#[test]
fn an_undefined_hue_never_tints_the_typed_colour() {
    for hue in [0, 1, 90, 240, 359] {
        assert_eq!(colour(&format!("hsl({hue}, 0%, 50%)")).rgb, Rgb8::new(128, 128, 128), "hue {hue}");
        assert_eq!(colour(&format!("hsl({hue}, 100%, 100%)")).rgb, Rgb8::new(255, 255, 255), "hue {hue}");
        assert_eq!(colour(&format!("hsl({hue}, 100%, 0%)")).rgb, Rgb8::new(0, 0, 0), "hue {hue}");
        assert_eq!(colour(&format!("hsv({hue}, 0%, 30%)")).rgb, Rgb8::new(77, 77, 77), "hue {hue}");
        assert_eq!(colour(&format!("hsv({hue}, 100%, 0%)")).rgb, Rgb8::new(0, 0, 0), "hue {hue}");
    }
}

#[test]
fn text_that_is_not_a_colour_has_no_reading() {
    for text in [
        "",
        "#",
        "#12",
        "#12345",
        "#1234567",
        "#ggg",
        "ff0000",
        "rgb(256, 0, 0)",
        "rgb(-1, 0, 0)",
        "rgb(1, 2)",
        "rgb(1, 2, 3, 4, 5)",
        "rgb(1,, 2, 3)",
        "rgb(1, 2, 3",
        "rgb 1, 2, 3)",
        "rgb(1 2 3 /)",
        "rgb(1, 2, 3, 1.5)",
        "rgb(1, 2, 3, 101%)",
        "rgb(inf, 0, 0)",
        "rgb(nan, 0, 0)",
        "rgb(1e2, 0, 0)",
        "rgb(1.2.3, 0, 0)",
        "rgb(a, b, c)",
        "hsl(30, 101%, 50%)",
        "hsl(30, 50%)",
        "hsv(30, 50%, 50%, 0.5)",
        "cmyk(0, 0, 0)",
        "cmyk(0%, 0%, 0%, 101%)",
        "cmyk(0%, 0%, 0%, 0%, 0.5)",
        "lab(50, 20, 20)",
        "blue",
        "12px",
    ] {
        assert_eq!(parse_colour(text), None, "{text:?}");
    }
}

#[test]
fn alpha_text_is_short_and_reads_back_as_the_same_byte() {
    assert_eq!(alpha_text(0), "0");
    assert_eq!(alpha_text(255), "1");
    assert_eq!(alpha_text(128), "0.5");
    assert_eq!(alpha_text(51), "0.2");
    assert_eq!(alpha_text(129), "0.506");
    for alpha in 0..=255_u8 {
        let text = format!("rgba(1, 2, 3, {})", alpha_text(alpha));
        assert_eq!(colour(&text).alpha, alpha, "{text}");
    }
}

#[test]
fn hex_rgb_and_rgba_round_trip_every_colour_and_alpha() {
    for red in (0..=255).step_by(5) {
        for green in (0..=255).step_by(7) {
            for blue in (0..=255).step_by(11) {
                for alpha in [0, 1, 127, 128, 200, 255] {
                    let source = Colour { rgb: Rgb8::new(red, green, blue), alpha };
                    assert_eq!(colour(&source.hex_text()), source);
                    assert_eq!(colour(&source.rgba_text()), source);
                    assert_eq!(colour(&source.rgb_text()).rgb, source.rgb);
                }
            }
        }
    }
}

#[test]
fn the_other_formats_read_back_as_the_text_they_were_written_as() {
    let writers: [fn(Rgb8) -> String; 3] = [Rgb8::hsl_text, Rgb8::hsv_text, Rgb8::cmyk_text];
    let mut unstable = Vec::new();
    for red in (0..=255).step_by(3) {
        for green in (0..=255).step_by(3) {
            for blue in (0..=255).step_by(3) {
                for write in writers {
                    let text = write(Rgb8::new(red, green, blue));
                    let again = write(colour(&text).rgb);
                    if again != text {
                        unstable.push(format!("{text} -> {again}"));
                    }
                }
            }
        }
    }
    assert!(unstable.is_empty(), "{} unstable, first {:?}", unstable.len(), &unstable[..unstable.len().min(5)]);
    let translucent = Colour { rgb: Rgb8::new(10, 200, 99), alpha: 77 };
    assert_eq!(colour(&translucent.hsl_text()), Colour { rgb: colour(&translucent.hsl_text()).rgb, alpha: 77 });
    assert_eq!(colour(&translucent.hsl_text()).hsl_text(), translucent.hsl_text());
}

