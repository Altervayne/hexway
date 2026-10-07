//! A step's soft keys: `on_failure`, `timeout_ms`, and the placement and
//! window-wait shape. A bad value here falls back and is reported without
//! touching the routine, since these keys decide where windows go and how
//! long to wait, never what runs.

// -- Crate Imports --
use super::StartRecordSink;
use crate::config::ini::IniSection;
use crate::config::values::read_value;

/// The keys whose bad value falls back without touching the routine:
/// `on_failure`, `timeout_ms`, and the placement shape.
pub(super) fn check_soft_keys(section: &IniSection, sink: &mut StartRecordSink<'_>) {
    let tokens = |allowed: &'static [&'static str], expected: &'static str| {
        move |value: &str| -> Result<(), &'static str> {
            allowed
                .iter()
                .any(|token| value.eq_ignore_ascii_case(token))
                .then_some(())
                .ok_or(expected)
        }
    };
    let diagnostics = &mut *sink.diagnostics;
    read_value(
        section,
        "on_failure",
        tokens(&["ask", "skip", "stop"], "ask, skip, or stop"),
        "ask",
        diagnostics,
    );
    read_value(
        section,
        "wait",
        tokens(&["none", "window"], "none or window"),
        "the kind's default",
        diagnostics,
    );
    read_value(
        section,
        "if_open",
        tokens(&["use", "another", "skip"], "use, another, or skip"),
        "use",
        diagnostics,
    );
    read_value(
        section,
        "state",
        tokens(
            &["normal", "maximized", "minimized"],
            "normal, maximized, or minimized",
        ),
        "normal",
        diagnostics,
    );
    read_value(
        section,
        "title_rule",
        tokens(
            &["any", "contains", "starts_with", "exactly"],
            "any, contains, starts_with, or exactly",
        ),
        "any",
        diagnostics,
    );
    read_value(
        section,
        "zone",
        tokens(&ZONES, "a zone such as left_half or maximized"),
        "no placement",
        diagnostics,
    );
    read_value(section, "screen", parse_screen, "main", diagnostics);
    read_value(section, "rect", parse_rect, "no placement", diagnostics);
    if let Some((timeout, entry)) = read_value(
        section,
        "timeout_ms",
        |value| {
            value
                .parse::<u32>()
                .map_err(|_| "a whole number of milliseconds")
        },
        "the default",
        diagnostics,
    ) {
        crate::config::values::clamp_reported(section, entry, timeout, 5_000, 120_000, diagnostics);
    }
}

const ZONES: [&str; 15] = [
    "left_half",
    "right_half",
    "top_half",
    "bottom_half",
    "left_third",
    "center_third",
    "right_third",
    "left_two_thirds",
    "right_two_thirds",
    "top_left",
    "top_right",
    "bottom_left",
    "bottom_right",
    "maximized",
    "centered",
];

fn parse_screen(value: &str) -> Result<(), &'static str> {
    let valid = value.eq_ignore_ascii_case("main")
        || value.eq_ignore_ascii_case("active")
        || value
            .get(..7)
            .is_some_and(|prefix| prefix.eq_ignore_ascii_case("screen."));
    valid.then_some(()).ok_or("main, active, or screen.<id>")
}

/// Four fractions of the work area: left, top, width, height.
fn parse_rect(value: &str) -> Result<(), &'static str> {
    const EXPECTED: &str = "left, top, width, height as fractions of the screen";
    let numbers: Vec<f32> = value
        .split(',')
        .map(|part| part.trim().parse::<f32>())
        .collect::<Result<_, _>>()
        .map_err(|_| EXPECTED)?;
    let [left, top, width, height] = numbers[..] else {
        return Err(EXPECTED);
    };
    let fractions = [left, top, width, height]
        .iter()
        .all(|number| (0.0..=1.0).contains(number));
    let fits = width >= 0.02 && height >= 0.02 && left + width <= 1.0 && top + height <= 1.0;
    (fractions && fits).then_some(()).ok_or(EXPECTED)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{parse_rect, parse_screen};

    #[test]
    fn a_rect_must_fit_the_screen() {
        assert!(parse_rect("0.5, 0, 0.5, 1").is_ok());
        assert!(parse_rect("0.6, 0, 0.5, 1").is_err());
        assert!(parse_rect("0, 0, 0.01, 1").is_err());
        assert!(parse_rect("0, 0, 1").is_err());
        assert!(parse_screen("screen.abc").is_ok());
        assert!(parse_screen("left").is_err());
    }
}
