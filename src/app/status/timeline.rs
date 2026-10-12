//! A session's timeline, from what its player last reported to an anchor
//! the bar and the panel work any later moment's position from. Windows
//! reports a position only when it changes, stamped with when; while the
//! session plays, the position since then is that one moved on at the
//! player's rate, held to the track's end. A paused session stays where it
//! is. A session that reports no end and no position has no timeline; one
//! that reports a position but no end is live and has no length. The rate a
//! player claims is held to a sane range.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use crate::platform::TimelineReading;
use crate::ui::TimelineAnchor;

/// 100 ns ticks per second, the unit Windows reports a timeline in.
const TICKS_PER_SECOND: f64 = 10_000_000.0;
/// The fastest rate a player's claim is taken at.
const FASTEST_RATE: f64 = 8.0;

/// The anchor for `reading`, read at `now` (`now_ticks` on the clock the
/// reading is stamped with). `playing` says whether the session moves.
pub(in crate::app) fn anchor_of(
    reading: &TimelineReading,
    playing: bool,
    now_ticks: i64,
    now: Instant,
) -> Option<TimelineAnchor> {
    let length = reading.end.saturating_sub(reading.start);
    let reported = reading.position.saturating_sub(reading.start).max(0);
    if length <= 0 && reported == 0 {
        return None;
    }
    let rate = if reading.rate.is_finite() { reading.rate.clamp(0.0, FASTEST_RATE) } else { 1.0 };
    let rate = if playing { rate } else { 0.0 };
    let mut elapsed = reported as f64;
    if rate > 0.0 && reading.updated > 0 && now_ticks > reading.updated {
        elapsed += (now_ticks - reading.updated) as f64 * rate;
    }
    let duration = (length > 0).then(|| seconds(length as f64));
    if length > 0 {
        elapsed = elapsed.min(length as f64);
    }
    Some(TimelineAnchor {
        at: now,
        elapsed: seconds(elapsed),
        duration,
        rate: rate as f32,
    })
}

fn seconds(ticks: f64) -> Duration {
    Duration::try_from_secs_f64((ticks / TICKS_PER_SECOND).max(0.0)).unwrap_or(Duration::MAX)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::anchor_of;
    use crate::platform::TimelineReading;
    use std::time::{Duration, Instant};

    const SECOND: i64 = 10_000_000;

    fn reading(position: i64, end: i64, updated: i64, rate: f64) -> TimelineReading {
        TimelineReading {
            start: 0,
            end,
            position,
            updated,
            rate,
        }
    }

    #[test]
    fn a_playing_session_moves_on_from_its_last_report_at_its_rate() {
        let now = Instant::now();
        let played = reading(30 * SECOND, 180 * SECOND, 1_000 * SECOND, 1.0);
        let anchor = anchor_of(&played, true, 1_010 * SECOND, now).expect("a timeline");
        assert_eq!(anchor.elapsed, Duration::from_secs(40));
        assert_eq!(anchor.duration, Some(Duration::from_secs(180)));
        assert_eq!(anchor.elapsed_at(now + Duration::from_secs(5)), Duration::from_secs(45));
        let faster = anchor_of(&reading(30 * SECOND, 180 * SECOND, 1_000 * SECOND, 2.0), true, 1_010 * SECOND, now);
        assert_eq!(faster.map(|anchor| anchor.elapsed), Some(Duration::from_secs(50)));
    }

    #[test]
    fn a_paused_session_stays_put_and_the_end_holds() {
        let now = Instant::now();
        let paused = anchor_of(&reading(30 * SECOND, 180 * SECOND, 1_000 * SECOND, 1.0), false, 1_100 * SECOND, now);
        let paused = paused.expect("a timeline");
        assert_eq!(paused.elapsed, Duration::from_secs(30));
        assert_eq!(paused.elapsed_at(now + Duration::from_secs(60)), Duration::from_secs(30));
        let late = anchor_of(&reading(170 * SECOND, 180 * SECOND, 1_000 * SECOND, 1.0), true, 1_100 * SECOND, now);
        assert_eq!(late.map(|anchor| anchor.elapsed), Some(Duration::from_secs(180)), "held to the end");
    }

    #[test]
    fn a_new_report_anchors_again_and_a_later_stamp_never_runs_backwards() {
        let now = Instant::now();
        let first = anchor_of(&reading(30 * SECOND, 180 * SECOND, 1_000 * SECOND, 1.0), true, 1_010 * SECOND, now);
        let seeked = anchor_of(&reading(5 * SECOND, 180 * SECOND, 1_009 * SECOND, 1.0), true, 1_010 * SECOND, now);
        assert_eq!(first.map(|anchor| anchor.elapsed), Some(Duration::from_secs(40)));
        assert_eq!(seeked.map(|anchor| anchor.elapsed), Some(Duration::from_secs(6)));
        let ahead = anchor_of(&reading(30 * SECOND, 180 * SECOND, 2_000 * SECOND, 1.0), true, 1_010 * SECOND, now);
        assert_eq!(ahead.map(|anchor| anchor.elapsed), Some(Duration::from_secs(30)));
    }

    #[test]
    fn no_end_is_live_or_no_timeline_and_a_wild_rate_is_held() {
        let now = Instant::now();
        assert_eq!(anchor_of(&reading(0, 0, 0, 1.0), true, SECOND, now), None, "nothing reported");
        let live = anchor_of(&reading(90 * SECOND, 0, 1_000 * SECOND, 1.0), true, 1_000 * SECOND, now);
        let live = live.expect("a live timeline");
        assert_eq!(live.duration, None);
        assert_eq!(live.fraction_at(now), None);
        let wild = anchor_of(&reading(0, 180 * SECOND, 1_000 * SECOND, 1e9), true, 1_001 * SECOND, now);
        assert_eq!(wild.map(|anchor| anchor.elapsed), Some(Duration::from_secs(8)));
        let broken = anchor_of(&reading(0, 180 * SECOND, 1_000 * SECOND, f64::NAN), true, 1_001 * SECOND, now);
        assert_eq!(broken.map(|anchor| anchor.elapsed), Some(Duration::from_secs(1)));
    }
}
