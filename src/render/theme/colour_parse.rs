//! Reading a colour from text: `#RGB`, `#RGBA`, `#RRGGBB`, `#RRGGBBAA`,
//! `rgb()`, `rgba()`, `hsl()`, `hsla()`, `hsv()` and `cmyk()`, in either
//! case, with commas or spaces and CSS's `/ alpha`. Channels may be numbers
//! or percentages where CSS allows; a hue may carry `deg`. Alpha is `0` to
//! `1` or a percentage. Anything out of range or not a colour is `None`:
//! nothing is clamped into a guess. Pure std, rounding half up.

// -- Crate Imports --
use super::color_math::Rgb8;
use super::colour_formats::{Colour, ColourFormat, OPAQUE};

/// A colour read from text, and how it was written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub colour: Colour,
    pub format: ColourFormat,
    /// The text carried an alpha, even an opaque one.
    pub had_alpha: bool,
}

/// The colour `text` writes, if it writes one.
pub fn parse_colour(text: &str) -> Option<Parsed> {
    let text = text.trim().to_ascii_lowercase();
    if let Some(digits) = text.strip_prefix('#') {
        return parse_hex(digits);
    }
    let (name, rest) = text.split_once('(')?;
    let inner = rest.strip_suffix(')')?;
    let (format, parts) = match name.trim() {
        "rgb" | "rgba" => (ColourFormat::Rgb, 3),
        "hsl" | "hsla" => (ColourFormat::Hsl, 3),
        "hsv" => (ColourFormat::Hsv, 3),
        "cmyk" => (ColourFormat::Cmyk, 4),
        _ => return None,
    };
    let (channels, alpha) = split_arguments(inner, parts)?;
    if alpha.is_some() && matches!(format, ColourFormat::Hsv | ColourFormat::Cmyk) {
        return None;
    }
    let rgb = match format {
        ColourFormat::Rgb => {
            let [red, green, blue] = [0, 1, 2].map(|at| byte_channel(channels[at]));
            Rgb8::new(red?, green?, blue?)
        }
        ColourFormat::Cmyk => {
            let [cyan, magenta, yellow, key] = [0, 1, 2, 3].map(|at| percent(channels[at]));
            let (cyan, magenta, yellow, key) = (cyan?, magenta?, yellow?, key?);
            let white = 1.0 - key / 100.0;
            let ink = |ink: f64| byte((1.0 - ink / 100.0) * white);
            let rgb = Rgb8::new(ink(cyan), ink(magenta), ink(yellow));
            settle(rgb, format, [cyan, magenta, yellow, key].map(|part| half_up(part) as i64))
        }
        _ => {
            let hue = hue(channels[0])?;
            let (saturation, other) = (percent(channels[1])?, percent(channels[2])?);
            let (fraction, other_fraction) = (saturation / 100.0, other / 100.0);
            let rgb = if format == ColourFormat::Hsl {
                let chroma = (1.0 - (2.0 * other_fraction - 1.0).abs()) * fraction;
                from_hue(hue, chroma, other_fraction - chroma / 2.0)
            } else {
                let chroma = other_fraction * fraction;
                from_hue(hue, chroma, other_fraction - chroma)
            };
            let wanted = [half_up(hue) as i64 % 360, half_up(saturation) as i64, half_up(other) as i64, 0];
            settle(rgb, format, wanted)
        }
    };
    let alpha = match alpha {
        Some(token) => Some(alpha_byte(token)?),
        None => None,
    };
    Some(Parsed {
        colour: Colour { rgb, alpha: alpha.unwrap_or(OPAQUE) },
        format,
        had_alpha: alpha.is_some(),
    })
}

/// `#RGB`, `#RGBA`, `#RRGGBB` or `#RRGGBBAA` after the `#`.
fn parse_hex(digits: &str) -> Option<Parsed> {
    let values: Vec<u8> = digits
        .chars()
        .map(|digit| digit.to_digit(16).map(|value| value as u8))
        .collect::<Option<_>>()?;
    let pairs: Vec<u8> = match values.len() {
        3 | 4 => values.iter().map(|value| value * 17).collect(),
        6 | 8 => values.chunks(2).map(|pair| pair[0] * 16 + pair[1]).collect(),
        _ => return None,
    };
    Some(Parsed {
        colour: Colour { rgb: Rgb8::new(pairs[0], pairs[1], pairs[2]), alpha: pairs.get(3).copied().unwrap_or(OPAQUE) },
        format: ColourFormat::Hex,
        had_alpha: pairs.len() == 4,
    })
}

/// The `count` channel tokens inside the brackets, and the alpha token if
/// there is one: after a `/`, or as one more comma or space part.
fn split_arguments(inner: &str, count: usize) -> Option<(Vec<&str>, Option<&str>)> {
    let (head, slash) = match inner.split_once('/') {
        Some((head, alpha)) => (head, Some(alpha.trim())),
        None => (inner, None),
    };
    let mut parts: Vec<&str> = if head.contains(',') {
        head.split(',').map(str::trim).collect()
    } else {
        head.split_whitespace().collect()
    };
    if parts.iter().any(|part| part.is_empty()) {
        return None;
    }
    let alpha = match slash {
        Some(alpha) if parts.len() == count && !alpha.is_empty() => Some(alpha),
        Some(_) => return None,
        None if parts.len() == count + 1 => parts.pop(),
        None => None,
    };
    (parts.len() == count).then_some((parts, alpha))
}

/// A plain decimal number: digits with at most one point, a sign allowed.
fn number(token: &str) -> Option<f64> {
    let digits = token.strip_prefix(['-', '+']).unwrap_or(token);
    let plain = digits.bytes().all(|byte| byte.is_ascii_digit() || byte == b'.')
        && digits.bytes().filter(|byte| *byte == b'.').count() <= 1
        && digits.bytes().any(|byte| byte.is_ascii_digit());
    plain.then(|| token.parse::<f64>().ok()).flatten().filter(|value| value.is_finite())
}

/// Half up, with a hair of room so an exact tie computed in floats lands up.
fn half_up(value: f64) -> f64 {
    (value + 0.5 + 1e-9).floor()
}

/// A `0.0..=1.0` fraction as a byte.
fn byte(fraction: f64) -> u8 {
    half_up(fraction * 255.0).clamp(0.0, 255.0) as u8
}

/// An RGB channel: `0` to `255`, or a percentage.
fn byte_channel(token: &str) -> Option<u8> {
    match token.strip_suffix('%') {
        Some(percent) => Some(byte(in_range(number(percent)?, 100.0)? / 100.0)),
        None => Some(half_up(in_range(number(token)?, 255.0)?) as u8),
    }
}

/// A percentage, the `%` optional, from 0 to 100.
fn percent(token: &str) -> Option<f64> {
    in_range(number(token.strip_suffix('%').unwrap_or(token))?, 100.0)
}

/// A hue in degrees, `deg` optional, any value: it wraps.
fn hue(token: &str) -> Option<f64> {
    Some(number(token.strip_suffix("deg").unwrap_or(token))?.rem_euclid(360.0))
}

/// An alpha: `0` to `1`, or a percentage.
fn alpha_byte(token: &str) -> Option<u8> {
    match token.strip_suffix('%') {
        Some(percent) => Some(byte(in_range(number(percent)?, 100.0)? / 100.0)),
        None => Some(byte(in_range(number(token)?, 1.0)?)),
    }
}

fn in_range(value: f64, maximum: f64) -> Option<f64> {
    (0.0..=maximum).contains(&value).then_some(value)
}

/// The parts `format` writes for `rgb`, as whole numbers; the fourth is 0
/// unless the format has four.
fn written_parts(rgb: Rgb8, format: ColourFormat) -> [i64; 4] {
    match format {
        ColourFormat::Cmyk => {
            let (cyan, magenta, yellow, key) = rgb.cmyk_parts();
            [cyan, magenta, yellow, key]
        }
        ColourFormat::Hsv => {
            let (hue, saturation, value) = rgb.hsv_parts();
            [hue, saturation, value, 0]
        }
        _ => {
            let (hue, saturation, lightness) = rgb.hsl_parts();
            [hue, saturation, lightness, 0]
        }
    }
}

/// Whether `rgb` is written with the `wanted` parts, not counting a part
/// its own text leaves undefined: the hue of a grey, and the hue and
/// saturation of black (and, in HSL, white). The typed colour wins there.
fn writes_as(rgb: Rgb8, format: ColourFormat, wanted: [i64; 4]) -> bool {
    let parts = written_parts(rgb, format);
    if format == ColourFormat::Cmyk {
        return parts == wanted;
    }
    let extreme = parts[2] == 0 || (format == ColourFormat::Hsl && parts[2] == 100);
    let hue_free = extreme || parts[1] == 0;
    (hue_free || parts[0] == wanted[0]) && (extreme || parts[1] == wanted[1]) && parts[2] == wanted[2]
}

/// `rgb`, or when it would be written with other parts than `wanted`, the
/// nearest colour within two steps a channel that is written with them: a
/// whole-number text then reads back as itself. HSL, HSV and CMYK have fewer
/// steps than 8-bit RGB in places, so the nearest colour is not always one.
/// The colour is never moved for a part its text leaves undefined.
fn settle(rgb: Rgb8, format: ColourFormat, wanted: [i64; 4]) -> Rgb8 {
    if writes_as(rgb, format, wanted) {
        return rgb;
    }
    let moved = |channel: u8, step: i16| u8::try_from(i16::from(channel) + step).ok();
    let mut best: Option<(i16, Rgb8)> = None;
    for red in -2..=2_i16 {
        for green in -2..=2_i16 {
            for blue in -2..=2_i16 {
                let (Some(r), Some(g), Some(b)) = (moved(rgb.red, red), moved(rgb.green, green), moved(rgb.blue, blue)) else {
                    continue;
                };
                let near = Rgb8::new(r, g, b);
                let distance = red * red + green * green + blue * blue;
                if written_parts(near, format) == wanted && best.is_none_or(|(least, _)| distance < least) {
                    best = Some((distance, near));
                }
            }
        }
    }
    best.map_or(rgb, |(_, near)| near)
}

/// The colour at `hue` degrees with `chroma`, and `floor` added to each
/// channel (both as fractions of full scale).
fn from_hue(hue: f64, chroma: f64, floor: f64) -> Rgb8 {
    let sector = hue / 60.0;
    let second = chroma * (1.0 - (sector % 2.0 - 1.0).abs());
    let (red, green, blue) = match sector as u32 {
        0 => (chroma, second, 0.0),
        1 => (second, chroma, 0.0),
        2 => (0.0, chroma, second),
        3 => (0.0, second, chroma),
        4 => (second, 0.0, chroma),
        _ => (chroma, 0.0, second),
    };
    Rgb8::new(byte(red + floor), byte(green + floor), byte(blue + floor))
}
