//! The media controls' progress line: a thin neutral line along the screen
//! edge, its fill worked out from the session's timeline on every paint. It
//! moves by whole DIPs only, and the bar asks for a paint for it only when
//! the fill would move by at least one, checked on the clock's tick, so it
//! steps at most once a second and rides the repaints that happen anyway; no
//! frame loop runs while music plays. Paused, it stands still.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use crate::render::theme::Palette;
use crate::render::{Error as RenderError, LogicalRect, RenderContext};
use crate::ui::status::TimelineAnchor;

/// The fill's length at `now` along a line `length` long, in whole DIPs;
/// `None` for a session with no length to show.
pub(in crate::ui) fn fill_length(anchor: Option<&TimelineAnchor>, now: Instant, length: f32) -> Option<f32> {
    let fraction = anchor?.fraction_at(now)?;
    Some((fraction * length.max(0.0)).floor())
}

/// Whether a line last drawn with `drawn` would look different with `now`:
/// only a move of a whole DIP, or the line coming or going, counts.
pub(in crate::ui) fn fill_moved(drawn: Option<f32>, now: Option<f32>) -> bool {
    match (drawn, now) {
        (Some(drawn), Some(now)) => (now - drawn).abs() >= 1.0,
        (None, None) => false,
        _ => true,
    }
}

/// Draw the line in `line` with `fill` DIPs of it filled, from its start:
/// left to right on a horizontal line, top to bottom on a vertical one.
pub(in crate::ui) fn draw_progress(
    context: &mut RenderContext<'_>,
    line: LogicalRect,
    fill: f32,
    palette: &Palette,
) -> Result<(), RenderError> {
    context.fill_rect(line, palette.meter_track)?;
    if fill <= 0.0 {
        return Ok(());
    }
    let filled = if line.width() >= line.height() {
        LogicalRect {
            right: (line.left + fill).min(line.right),
            ..line
        }
    } else {
        LogicalRect {
            bottom: (line.top + fill).min(line.bottom),
            ..line
        }
    };
    context.fill_rect(filled, palette.meter_fill)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{fill_length, fill_moved};
    use crate::ui::status::TimelineAnchor;
    use std::time::{Duration, Instant};

    #[test]
    fn the_fill_steps_by_whole_dips_and_asks_for_a_paint_only_when_it_moved_one() {
        let at = Instant::now();
        let anchor = TimelineAnchor {
            at,
            elapsed: Duration::ZERO,
            duration: Some(Duration::from_secs(180)),
            rate: 1.0,
        };
        // A 300 DIP line under a three-minute track grows 1.7 DIP a second.
        let fill = |seconds: u64| fill_length(Some(&anchor), at + Duration::from_secs(seconds), 300.0);
        assert_eq!(fill(0), Some(0.0));
        assert_eq!(fill(1), Some(1.0));
        assert_eq!(fill(3), Some(5.0));
        assert_eq!(fill(1000), Some(300.0));
        let half = Duration::from_millis(500);
        assert_eq!(fill_length(Some(&anchor), at + half, 300.0), Some(0.0), "no part DIP");
        assert!(!fill_moved(Some(5.0), Some(5.0)));
        assert!(fill_moved(Some(5.0), Some(6.0)));
        assert!(!fill_moved(Some(5.0), Some(5.75)), "under one DIP is no move");
        assert!(fill_moved(Some(5.0), Some(4.0)));
        assert!(!fill_moved(None, None));
        assert!(fill_moved(Some(5.0), None));
        let paused = TimelineAnchor { rate: 0.0, ..anchor };
        assert_eq!(fill_length(Some(&paused), at + Duration::from_secs(60), 300.0), Some(0.0));
        let live = TimelineAnchor { duration: None, ..anchor };
        assert_eq!(fill_length(Some(&live), at, 300.0), None);
        assert_eq!(fill_length(None, at, 300.0), None);
    }
}
