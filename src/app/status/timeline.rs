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

/// The anchor to show: a fresh one with a length wins, otherwise the kept one
/// stands when it had a length. A player can blank its end around a seek, and
/// the length it had is still the track's.
pub(in crate::app) fn hold_good(kept: Option<TimelineAnchor>, fresh: Option<TimelineAnchor>) -> Option<TimelineAnchor> {
    match (kept, fresh) {
        (_, Some(fresh)) if fresh.duration.is_some() => Some(fresh),
        (Some(kept), _) if kept.duration.is_some() => Some(kept),
        _ => fresh,
    }
}

/// A held `anchor` made to follow the session's playback: frozen where it
/// stands at `now` while the session does not play, moving again at the
/// player's `rate` (the anchor's own when that is unusable) once it does.
pub(in crate::app) fn follow_playback(
    anchor: TimelineAnchor,
    playing: bool,
    rate: f64,
    now: Instant,
) -> TimelineAnchor {
    let wanted = if !playing {
        0.0
    } else if rate.is_finite() && rate > 0.0 {
        rate.min(FASTEST_RATE) as f32
    } else if anchor.rate > 0.0 {
        anchor.rate
    } else {
        1.0
    };
    if wanted == anchor.rate {
        return anchor;
    }
    TimelineAnchor {
        rate: wanted,
        ..rebased(anchor, anchor.elapsed_at(now), now)
    }
}

/// `anchor` moved to `elapsed` at `now`, with the same rate and length.
pub(in crate::app) fn rebased(anchor: TimelineAnchor, elapsed: Duration, now: Instant) -> TimelineAnchor {
    TimelineAnchor {
        at: now,
        elapsed: anchor.duration.map_or(elapsed, |duration| elapsed.min(duration)),
        ..anchor
    }
}

fn seconds(ticks: f64) -> Duration {
    Duration::try_from_secs_f64((ticks / TICKS_PER_SECOND).max(0.0)).unwrap_or(Duration::MAX)
}

/// A span of 100 ns ticks as a duration, zero when negative.
pub(in crate::app) fn ticks_span(ticks: i64) -> Duration {
    seconds(ticks as f64)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{anchor_of, follow_playback, hold_good, rebased};
    use crate::platform::TimelineReading;
    use crate::ui::TimelineAnchor;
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

    fn anchor(elapsed: u64, duration: Option<u64>, rate: f32, now: Instant) -> TimelineAnchor {
        TimelineAnchor {
            at: now,
            elapsed: Duration::from_secs(elapsed),
            duration: duration.map(Duration::from_secs),
            rate,
        }
    }

    #[test]
    fn a_fresh_timeline_without_a_length_never_replaces_a_good_one() {
        let now = Instant::now();
        let good = anchor(30, Some(180), 1.0, now);
        assert_eq!(hold_good(Some(good), None), Some(good), "a blank reading");
        assert_eq!(hold_good(Some(good), Some(anchor(0, None, 1.0, now))), Some(good), "a lost length");
        assert_eq!(hold_good(None, None), None, "nothing held, nothing shown");
        let live = anchor(90, None, 1.0, now);
        assert_eq!(hold_good(None, Some(live)), Some(live), "a live stream stays live");
        assert_eq!(hold_good(Some(live), Some(live)), Some(live));
    }

    #[test]
    fn a_fresh_timeline_with_a_length_replaces_it() {
        let now = Instant::now();
        let fresh = anchor(5, Some(240), 1.0, now);
        assert_eq!(hold_good(Some(anchor(30, Some(180), 1.0, now)), Some(fresh)), Some(fresh));
        assert_eq!(hold_good(None, Some(fresh)), Some(fresh));
    }

    #[test]
    fn a_held_anchor_freezes_while_paused_and_moves_again_on_resume() {
        let now = Instant::now();
        let at = |seconds: u64| now + Duration::from_secs(seconds);
        let playing = anchor(30, Some(180), 1.0, now);
        let still = playing;
        assert_eq!(follow_playback(still, true, 1.0, at(10)), playing, "still playing advances as before");
        let frozen = follow_playback(playing, false, 1.0, at(10));
        assert_eq!((frozen.elapsed, frozen.rate, frozen.at), (Duration::from_secs(40), 0.0, at(10)));
        let second = follow_playback(frozen, false, 1.0, at(20));
        assert_eq!(second, frozen, "a second read keeps it still");
        assert_eq!(second.elapsed_at(at(50)), Duration::from_secs(40));
        let resumed = follow_playback(frozen, true, 1.0, at(60));
        assert_eq!((resumed.elapsed, resumed.rate), (Duration::from_secs(40), 1.0));
        assert_eq!(resumed.elapsed_at(at(65)), Duration::from_secs(45));
        assert_eq!(follow_playback(frozen, true, f64::NAN, at(60)).rate, 1.0, "an unusable rate falls back");
        let fast = anchor(30, Some(180), 1.5, now);
        assert_eq!(follow_playback(fast, true, f64::NAN, at(10)), fast, "a NaN rate keeps the held anchor's own");
        assert_eq!(follow_playback(fast, true, 0.0, at(10)), fast, "so does a rate of 0");
    }

    #[test]
    fn a_rebased_anchor_keeps_its_rate_and_duration() {
        let now = Instant::now();
        let later = now + Duration::from_secs(3);
        let moved = rebased(anchor(30, Some(180), 1.5, now), Duration::from_secs(100), later);
        assert_eq!(moved, anchor(100, Some(180), 1.5, later));
        let past = rebased(anchor(30, Some(180), 1.0, now), Duration::from_secs(999), later);
        assert_eq!(past.elapsed, Duration::from_secs(180), "held to the end");
    }
}
