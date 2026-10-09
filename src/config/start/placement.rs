//! Where a routine step's window goes, typed: a `rect` held exactly in
//! ten-thousandths of the target screen's work area, the named zones in the
//! same units (so thirds add up to the whole), the screen a step names, and
//! the state it leaves the window in. Every parser here is exact: no number
//! goes through a float, so a value Hexway reads is the value it would write.

/// The whole work area, in ten-thousandths.
pub const WHOLE: u16 = 10_000;
/// The smallest width or height a `rect` may give.
const SMALLEST_SIDE: u16 = 200;

// ########
// # Rect #
// ########

/// A window's visible frame as ten-thousandths of the work area: left, top,
/// width and height, each 0 to 10000.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlacementRect {
    pub left: u16,
    pub top: u16,
    pub width: u16,
    pub height: u16,
}

const EXPECTED_RECT: &str = "left, top, width, height as fractions of the screen";

/// Parse `left, top, width, height`. Each number is digits with an optional
/// `.` and more digits, at most 1; past four decimals it rounds half up. The
/// frame must be at least 0.02 on each side and fit the work area.
pub fn parse_rect(value: &str) -> Result<PlacementRect, &'static str> {
    let numbers: Vec<u16> = value
        .split(',')
        .map(|part| parse_fraction(part.trim()))
        .collect::<Option<_>>()
        .ok_or(EXPECTED_RECT)?;
    let [left, top, width, height] = numbers[..] else {
        return Err(EXPECTED_RECT);
    };
    let fits = width >= SMALLEST_SIDE
        && height >= SMALLEST_SIDE
        && u32::from(left) + u32::from(width) <= u32::from(WHOLE)
        && u32::from(top) + u32::from(height) <= u32::from(WHOLE);
    fits.then_some(PlacementRect {
        left,
        top,
        width,
        height,
    })
    .ok_or(EXPECTED_RECT)
}

/// One fraction in ten-thousandths, or `None` when it is not one.
fn parse_fraction(text: &str) -> Option<u16> {
    let (whole, decimals) = match text.split_once('.') {
        Some((whole, decimals)) => (whole, Some(decimals)),
        None => (text, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    if !digits(whole) || decimals.is_some_and(|decimals| !digits(decimals)) {
        return None;
    }
    let whole = whole.trim_start_matches('0');
    let units: u32 = match whole {
        "" => 0,
        "1" => 1,
        _ => return None,
    };
    let decimals = decimals.unwrap_or("").as_bytes();
    let place = |index: usize| {
        decimals
            .get(index)
            .map_or(0, |digit| u32::from(digit - b'0'))
    };
    let kept = (0..4).fold(0, |value, index| value * 10 + place(index));
    let rounded = kept + u32::from(place(4) >= 5);
    let total = units * u32::from(WHOLE) + rounded;
    // A 1 with any decimal past zero is more than the whole.
    let exceeds = units == 1 && decimals.iter().any(|digit| *digit != b'0');
    (!exceeds && total <= u32::from(WHOLE)).then_some(total as u16)
}

/// The frame a placement gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Frame {
    Rect(PlacementRect),
    /// The window's own size, centred, shrunk to fit.
    Centered,
}

// #########
// # Zones #
// #########

/// What a named zone places.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZonePlace {
    Rect(PlacementRect),
    /// The window's own size, centred, shrunk to fit.
    Centered,
    /// No rectangle: the window is maximized.
    Maximized,
}

/// Every zone token, with what it places.
pub const ZONES: [(&str, ZonePlace); 15] = [
    ("left_half", zone(0, 0, 5000, 10000)),
    ("right_half", zone(5000, 0, 5000, 10000)),
    ("top_half", zone(0, 0, 10000, 5000)),
    ("bottom_half", zone(0, 5000, 10000, 5000)),
    ("left_third", zone(0, 0, 3333, 10000)),
    ("center_third", zone(3333, 0, 3334, 10000)),
    ("right_third", zone(6667, 0, 3333, 10000)),
    ("left_two_thirds", zone(0, 0, 6667, 10000)),
    ("right_two_thirds", zone(3333, 0, 6667, 10000)),
    ("top_left", zone(0, 0, 5000, 5000)),
    ("top_right", zone(5000, 0, 5000, 5000)),
    ("bottom_left", zone(0, 5000, 5000, 5000)),
    ("bottom_right", zone(5000, 5000, 5000, 5000)),
    ("maximized", ZonePlace::Maximized),
    ("centered", ZonePlace::Centered),
];

const fn zone(left: u16, top: u16, width: u16, height: u16) -> ZonePlace {
    ZonePlace::Rect(PlacementRect {
        left,
        top,
        width,
        height,
    })
}

/// The zone a token names.
pub fn parse_zone(value: &str) -> Result<ZonePlace, &'static str> {
    ZONES
        .iter()
        .find(|(token, _)| value.eq_ignore_ascii_case(token))
        .map(|(_, place)| *place)
        .ok_or("a zone such as left_half or maximized")
}

// ##########
// # Screen #
// ##########

/// A direction from the main screen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Left,
    Right,
    Above,
    Below,
}

/// The screen a step places on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScreenChoice {
    /// The screen that was primary at startup.
    Main,
    /// The screen the run started from.
    Active,
    /// The connected screen nearest the main one in that direction.
    Toward(Direction),
    /// The screen matched to `screen.<id>`, by its id in lower case.
    Record(String),
}

/// Parse a step's `screen`.
pub fn parse_screen(value: &str) -> Result<ScreenChoice, &'static str> {
    const EXPECTED: &str = "main, active, left, right, above, below, or screen.<id>";
    let named = [
        ("main", ScreenChoice::Main),
        ("active", ScreenChoice::Active),
        ("left", ScreenChoice::Toward(Direction::Left)),
        ("right", ScreenChoice::Toward(Direction::Right)),
        ("above", ScreenChoice::Toward(Direction::Above)),
        ("below", ScreenChoice::Toward(Direction::Below)),
    ];
    if let Some((_, choice)) = named
        .into_iter()
        .find(|(token, _)| value.eq_ignore_ascii_case(token))
    {
        return Ok(choice);
    }
    match value.split_once('.') {
        Some((class, id)) if class.eq_ignore_ascii_case("screen") && super::is_record_id(id) => {
            Ok(ScreenChoice::Record(id.to_ascii_lowercase()))
        }
        _ => Err(EXPECTED),
    }
}

// #########
// # State #
// #########

/// The state a placement leaves the window in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowState {
    Normal,
    Maximized,
    /// Placed, then minimized without activation.
    Minimized,
}

/// Parse a step's `state`.
pub fn parse_state(value: &str) -> Result<WindowState, &'static str> {
    [
        ("normal", WindowState::Normal),
        ("maximized", WindowState::Maximized),
        ("minimized", WindowState::Minimized),
    ]
    .into_iter()
    .find(|(token, _)| value.eq_ignore_ascii_case(token))
    .map(|(_, state)| state)
    .ok_or("normal, maximized, or minimized")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        Direction, PlacementRect, ScreenChoice, ZONES, ZonePlace, parse_rect, parse_screen,
    };

    fn rect(left: u16, top: u16, width: u16, height: u16) -> PlacementRect {
        PlacementRect {
            left,
            top,
            width,
            height,
        }
    }

    #[test]
    fn a_rect_reads_exactly_in_ten_thousandths() {
        assert_eq!(parse_rect("0.5, 0, 0.5, 1"), Ok(rect(5000, 0, 5000, 10000)));
        assert_eq!(
            parse_rect("0.3333,0,0.3334,1"),
            Ok(rect(3333, 0, 3334, 10000))
        );
        assert_eq!(parse_rect("1.0000, 0, 0, 1").ok(), None, "too narrow");
        assert_eq!(parse_rect("0, 0, 1.0, 1.00"), Ok(rect(0, 0, 10000, 10000)));
    }

    #[test]
    fn past_four_decimals_a_number_rounds_half_up() {
        assert_eq!(
            parse_rect("0.33335, 0, 0.33334, 1"),
            Ok(rect(3334, 0, 3333, 10000))
        );
        assert_eq!(
            parse_rect("0.333349999, 0, 0.5, 1"),
            Ok(rect(3333, 0, 5000, 10000))
        );
        assert!(
            parse_rect("0.50005, 0, 0.5, 1").is_err(),
            "0.5001 + 0.5 overflows the screen"
        );
    }

    #[test]
    fn signs_exponents_and_words_never_read_as_numbers() {
        for value in [
            "-0, 0, 0.5, 1",
            "+0.1, 0, 0.5, 1",
            "1e-1, 0, 0.5, 1",
            "nan, 0, 0.5, 1",
            "inf, 0, 0.5, 1",
            ".5, 0, 0.5, 1",
            "0., 0, 0.5, 1",
            "1.0001, 0, 0.5, 1",
            "2, 0, 0.5, 1",
            "0, 0, 0.5",
            "0, 0, 0.5, 1, 0",
        ] {
            assert!(parse_rect(value).is_err(), "{value}");
        }
    }

    #[test]
    fn a_rect_must_fit_the_screen_and_keep_its_least_side() {
        assert!(parse_rect("0.6, 0, 0.5, 1").is_err());
        assert!(parse_rect("0, 0, 0.0199, 1").is_err());
        assert!(parse_rect("0, 0, 0.02, 0.02").is_ok());
        assert!(parse_rect("0.98, 0.98, 0.02, 0.02").is_ok());
    }

    #[test]
    fn thirds_add_up_to_the_whole() {
        let width = |token: &str| match ZONES.iter().find(|(name, _)| *name == token) {
            Some((_, ZonePlace::Rect(rect))) => rect.width,
            _ => 0,
        };
        assert_eq!(
            width("left_third") + width("center_third") + width("right_third"),
            10000
        );
        assert_eq!(width("left_third") + width("right_two_thirds"), 10000);
    }

    #[test]
    fn a_screen_is_a_role_a_direction_or_a_record() {
        assert_eq!(parse_screen("MAIN"), Ok(ScreenChoice::Main));
        assert_eq!(
            parse_screen("left"),
            Ok(ScreenChoice::Toward(Direction::Left))
        );
        assert_eq!(
            parse_screen("screen.3FA2c1d0"),
            Ok(ScreenChoice::Record("3fa2c1d0".to_owned()))
        );
        assert!(parse_screen("screen.").is_err());
        assert!(parse_screen("west").is_err());
    }

    #[test]
    fn a_number_past_one_never_reads_as_the_whole() {
        assert!(parse_rect("0, 0, 1.00001, 1").is_err());
        assert!(parse_rect("0, 0, 1.000004, 1").is_err());
        assert!(parse_screen("tile.abc").is_err(), "only a screen record");
    }

    #[test]
    fn every_zone_places_its_own_part_of_the_work_area() {
        let expected = [
            ("left_half", rect(0, 0, 5000, 10000)),
            ("right_half", rect(5000, 0, 5000, 10000)),
            ("top_half", rect(0, 0, 10000, 5000)),
            ("bottom_half", rect(0, 5000, 10000, 5000)),
            ("left_third", rect(0, 0, 3333, 10000)),
            ("center_third", rect(3333, 0, 3334, 10000)),
            ("right_third", rect(6667, 0, 3333, 10000)),
            ("left_two_thirds", rect(0, 0, 6667, 10000)),
            ("right_two_thirds", rect(3333, 0, 6667, 10000)),
            ("top_left", rect(0, 0, 5000, 5000)),
            ("top_right", rect(5000, 0, 5000, 5000)),
            ("bottom_left", rect(0, 5000, 5000, 5000)),
            ("bottom_right", rect(5000, 5000, 5000, 5000)),
        ];
        for (token, place) in expected {
            let found = ZONES
                .iter()
                .find(|(name, _)| *name == token)
                .map(|(_, zone)| *zone);
            assert_eq!(found, Some(ZonePlace::Rect(place)), "{token}");
        }
    }
}
