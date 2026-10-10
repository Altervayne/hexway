//! Placing a step's window by picking a zone: the templates the picker and
//! the layout stage offer (halves, thirds, two thirds and a third, quarters,
//! the whole screen), each a set of the zones a step writes as `zone`, and
//! the screen a step names: by its record, as the picker writes it, or, as
//! a hand-written step may, as the main one or by its direction from it.
//! Pure geometry.

// -- Crate Imports --
use crate::config::{ScreenBox, WHOLE, ZONES, ZonePlace};
use crate::render::LogicalRect;

/// The templates' zones, in the order the template choices list them.
pub(in crate::ui) const TEMPLATES: [&[&str]; 5] = [
    &["left_half", "right_half"],
    &["left_third", "center_third", "right_third"],
    &["left_two_thirds", "right_third"],
    &["top_left", "top_right", "bottom_left", "bottom_right"],
    &["maximized"],
];

/// The template a zone belongs to; the halves for none.
pub(in crate::ui) fn template_of(zone: Option<&str>) -> usize {
    zone.and_then(|zone| {
        TEMPLATES
            .iter()
            .position(|template| template.iter().any(|held| held.eq_ignore_ascii_case(zone)))
    })
    .unwrap_or(0)
}

/// Where `zone` sits in `screen`.
pub(in crate::ui) fn zone_rect(zone: &str, screen: LogicalRect) -> Option<LogicalRect> {
    let place = ZONES
        .iter()
        .find(|(token, _)| token.eq_ignore_ascii_case(zone))
        .map(|(_, place)| *place)?;
    let fraction = |value: u16| f32::from(value) / f32::from(WHOLE);
    match place {
        ZonePlace::Rect(rect) => Some(LogicalRect {
            left: screen.left + screen.width() * fraction(rect.left),
            top: screen.top + screen.height() * fraction(rect.top),
            right: screen.left + screen.width() * fraction(rect.left + rect.width),
            bottom: screen.top + screen.height() * fraction(rect.top + rect.height),
        }),
        ZonePlace::Maximized => Some(screen),
        ZonePlace::Centered => None,
    }
}

/// How a step names the screen at `index` of `screens`: `main` for the main
/// one, else its direction from it, the axis it is furthest along.
pub(in crate::ui) fn screen_token(
    screens: &[ScreenBox],
    main: usize,
    index: usize,
) -> &'static str {
    let (Some(main_box), Some(screen)) = (screens.get(main), screens.get(index)) else {
        return "main";
    };
    if index == main {
        return "main";
    }
    let center = |screen: &ScreenBox| {
        (
            (i64::from(screen.left) + i64::from(screen.right)) / 2,
            (i64::from(screen.top) + i64::from(screen.bottom)) / 2,
        )
    };
    let ((main_x, main_y), (x, y)) = (center(main_box), center(screen));
    let (across, down) = (x - main_x, y - main_y);
    if across.abs() >= down.abs() {
        if across < 0 { "left" } else { "right" }
    } else if down < 0 {
        "above"
    } else {
        "below"
    }
}

/// The screen `token` names among `screens`, if one of them.
pub(in crate::ui) fn screen_of(screens: &[ScreenBox], main: usize, token: &str) -> Option<usize> {
    (0..screens.len()).find(|index| screen_token(screens, main, *index).eq_ignore_ascii_case(token))
}

/// The screen a step's `screen` value names among `screens`, whose records
/// are `records`: `screen.<id>` by its record, else as `screen_of` reads it.
pub(in crate::ui) fn placed_screen(
    screens: &[ScreenBox],
    records: &[Option<String>],
    main: usize,
    value: Option<&str>,
) -> Option<usize> {
    let value = value.unwrap_or("main");
    match value.get(..7) {
        Some(head) if head.eq_ignore_ascii_case("screen.") => records.iter().position(|record| {
            record
                .as_deref()
                .is_some_and(|record| record.eq_ignore_ascii_case(&value[7..]))
        }),
        _ => screen_of(screens, main, value),
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{TEMPLATES, placed_screen, screen_of, screen_token, template_of, zone_rect};
    use crate::config::ScreenBox;
    use crate::render::LogicalRect;

    fn screen(left: i32, top: i32) -> ScreenBox {
        ScreenBox {
            left,
            top,
            right: left + 1920,
            bottom: top + 1080,
        }
    }

    #[test]
    fn every_zone_a_template_offers_has_a_place_on_a_screen() {
        let area = LogicalRect {
            left: 0.0,
            top: 0.0,
            right: 120.0,
            bottom: 68.0,
        };
        for template in TEMPLATES {
            for zone in template {
                let rect = zone_rect(zone, area).expect(zone);
                assert!(rect.width() > 0.0 && rect.height() > 0.0, "{zone}");
            }
        }
        assert_eq!(template_of(Some("RIGHT_THIRD")), 1);
        assert_eq!(template_of(Some("centered")), 0);
    }

    #[test]
    fn a_screen_is_named_main_or_by_its_direction_from_main() {
        let screens = [screen(0, 0), screen(1920, 0), screen(0, -1080)];
        assert_eq!(screen_token(&screens, 0, 0), "main");
        assert_eq!(screen_token(&screens, 0, 1), "right");
        assert_eq!(screen_token(&screens, 0, 2), "above");
        assert_eq!(screen_token(&screens, 1, 0), "left");
        assert_eq!(screen_of(&screens, 0, "RIGHT"), Some(1));
        assert_eq!(screen_of(&screens, 0, "below"), None);
    }

    #[test]
    fn a_screen_named_by_its_record_is_that_screen_however_many_are_in_a_row() {
        let screens = [screen(0, 0), screen(1920, 0), screen(3840, 0)];
        let records = [None, Some("aa".to_owned()), Some("bb".to_owned())];
        assert_eq!(
            placed_screen(&screens, &records, 0, Some("screen.BB")),
            Some(2)
        );
        assert_eq!(
            placed_screen(&screens, &records, 0, Some("screen.aa")),
            Some(1)
        );
        assert_eq!(
            placed_screen(&screens, &records, 0, Some("screen.zz")),
            None
        );
        assert_eq!(placed_screen(&screens, &records, 0, None), Some(0));
        assert_eq!(
            screen_token(&screens, 0, 2),
            screen_token(&screens, 0, 1),
            "a direction cannot tell the far screen from the near one"
        );
    }
}
