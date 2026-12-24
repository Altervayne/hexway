//! The breaths of the calls on a bar's buttons and rows. The application
//! hands each breath out once, under a generation of its own, with the view
//! that carries it; the bar takes it at once, so a view replaced before the
//! next frame never loses it, and keeps the view itself still. A breath plays
//! from its first frame for its three cycles and is then let go, so the
//! button moving, a calm ending or another bar taking the button never plays
//! it again; a later call's breath restarts it. The compositor plays a pulse
//! whole and from its start, so a breath whose plate moves or changes colour
//! before its cycles end is never played again: it fades out from where it
//! is, and three cycles stay the most a call ever breathes.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::window_list::{CallKind, WindowListView};
use crate::render::{Easing, Shape, Timing};

/// The breath: three cycles of this period, the attention pulse's rhythm.
pub(super) const BREATH_CYCLES: u32 = 3;
pub(super) const BREATH_PERIOD: Duration = Duration::from_millis(900);
/// How a breath cut short fades out.
pub(super) const BREATH_FADE: Timing = Timing::new(150, Easing::Linear);

/// A breath on one button or row.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Breath {
    /// The button's or the row's key.
    pub(super) key: u64,
    pub(super) generation: u64,
    pub(super) since: Instant,
    /// The plate it covers, and the call whose colour it takes.
    pub(super) shape: Shape,
    /// That plate as it is drawn: apart from `shape` while a dock grows.
    pub(super) drawn: Shape,
    pub(super) kind: CallKind,
    /// Cut short: when it began to fade, and from what opacity.
    pub(super) fading: Option<(Instant, f32)>,
}

impl Breath {
    /// When it is over: its cycles' end, or its fade's.
    pub(super) fn ends(&self) -> Instant {
        match self.fading {
            Some((at, _)) => at + BREATH_FADE.duration,
            None => self.since + BREATH_PERIOD * BREATH_CYCLES,
        }
    }
}

/// The breaths `view` hands its buttons and rows, by key, and the view with
/// none left in it.
pub(super) fn take_breaths(mut view: WindowListView) -> (Vec<(u64, u64)>, WindowListView) {
    let mut handed = Vec::new();
    for slot in &mut view.slots {
        let badges = std::iter::once((slot.key, &mut slot.badge)).chain(slot.children.iter_mut().map(|child| (child.key, &mut child.badge)));
        for (key, badge) in badges {
            if let Some(call) = badge.call.as_mut()
                && let Some(generation) = call.breath.take()
            {
                handed.push((key, generation));
            }
        }
    }
    (handed, view)
}

/// The breaths `handed` whose cycles could still play at `now`, by key: one
/// handed to a bar that drew nothing for as long goes unplayed.
pub(super) fn still_due(handed: Vec<(u64, u64, Instant)>, now: Instant) -> Vec<(u64, u64)> {
    let span = BREATH_PERIOD * BREATH_CYCLES;
    handed.into_iter().filter(|(_, _, at)| now < *at + span).map(|(key, generation, _)| (key, generation)).collect()
}

/// The opacity a breath rising to `peak` shows `elapsed` into its cycles, on
/// the compositor's own curve: up decelerating, down accelerating.
pub(super) fn breath_opacity(elapsed: Duration, peak: f32) -> f32 {
    if elapsed >= BREATH_PERIOD * BREATH_CYCLES {
        return 0.0;
    }
    let half = BREATH_PERIOD.as_secs_f32() / 2.0;
    let within = elapsed.as_secs_f32() % BREATH_PERIOD.as_secs_f32();
    if within < half {
        peak * Easing::Decelerate.progress(within / half)
    } else {
        peak * (1.0 - Easing::Accelerate.progress((within - half) / half))
    }
}

/// The breath on the button or row `key` at `now`, its plate `shape`
/// holding a call of `kind`: one `handed` to it starts under its generation
/// unless that one already plays; one `playing` goes on while its plate stays
/// the same, fades out from where it is once the plate moves or changes
/// colour, and is let go once over.
pub(super) fn breath_step(
    playing: Option<&Breath>,
    handed: Option<u64>,
    (key, shape, kind): (u64, Shape, CallKind),
    now: Instant,
) -> Option<Breath> {
    let fresh = Breath { key, generation: 0, since: now, shape, drawn: shape, kind, fading: None };
    let playing = match (playing, handed) {
        (Some(playing), Some(generation)) if playing.generation == generation => *playing,
        (_, Some(generation)) => return Some(Breath { generation, ..fresh }),
        (Some(playing), None) => *playing,
        (None, None) => return None,
    };
    if now >= playing.ends() {
        return None;
    }
    if playing.fading.is_some() || (playing.shape == shape && playing.kind == kind) {
        return Some(playing);
    }
    let from = breath_opacity(now.saturating_duration_since(playing.since), playing.kind.breath_peak());
    Some(Breath { fading: Some((now, from)), ..playing })
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{BREATH_CYCLES, BREATH_FADE, BREATH_PERIOD, Breath, breath_opacity, breath_step, still_due, take_breaths};
    use crate::config::WindowButtons;
    use crate::render::{LogicalRect, Shape};
    use crate::ui::bar::window_list::{CallKind, CallShown, SlotBadge, WindowChild, WindowSlot};
    use crate::ui::bar::window_list_pointer_tests::{slot, view};
    use std::time::{Duration, Instant};

    const SPAN: Duration = Duration::from_millis(2700);

    fn calling(breath: Option<u64>) -> SlotBadge {
        SlotBadge { call: Some(CallShown { kind: CallKind::Error, breath }), ..SlotBadge::default() }
    }

    fn plate(left: f32) -> Shape {
        Shape::RoundedRect { bounds: LogicalRect { left, top: 0.0, right: left + 40.0, bottom: 40.0 }, radius: 6.0 }
    }

    fn millis(milliseconds: u64) -> Duration {
        Duration::from_millis(milliseconds)
    }

    #[test]
    fn a_view_hands_over_every_breath_on_its_buttons_and_rows_and_keeps_none() {
        let row = WindowChild { key: 70, window: Some(7), title: String::new(), active: false, member: None, badge: calling(Some(5)), hung: false };
        let still = WindowSlot { badge: calling(None), ..slot(2, "b") };
        let wide = WindowSlot { badge: calling(Some(4)), children: vec![row], ..slot(3, "c") };
        let (handed, kept) = take_breaths(view(vec![slot(1, "a"), still.clone(), wide], WindowButtons::Icons));
        assert_eq!(handed, [(3, 4), (70, 5)]);
        assert_eq!(kept.slots[1], still);
        assert_eq!(kept.slots[2].badge, calling(None), "the plate stays, still");
        assert_eq!(kept.slots[2].children[0].badge, calling(None));
    }

    #[test]
    fn a_breath_plays_once_from_its_first_frame_and_is_let_go_after_its_cycles() {
        assert_eq!(BREATH_PERIOD * BREATH_CYCLES, SPAN);
        let start = Instant::now();
        let at = (1, plate(0.0), CallKind::Error);
        let breath = breath_step(None, Some(8), at, start).expect("it starts");
        assert_eq!((breath.generation, breath.since, breath.fading, breath.ends()), (8, start, None, start + SPAN));
        assert_eq!(breath_step(Some(&breath), None, at, start + SPAN - millis(1)), Some(breath));
        assert_eq!(breath_step(Some(&breath), Some(8), at, start + millis(5)), Some(breath), "handed again: no restart");
        assert_eq!(breath_step(Some(&breath), None, at, start + SPAN), None, "rests: the layer goes");
        assert_eq!(breath_step(None, None, at, start), None, "a held plate never breathes by itself");
    }

    #[test]
    fn a_breath_whose_plate_moves_or_changes_colour_fades_out_from_where_it_is_and_never_replays() {
        let start = Instant::now();
        let breath = breath_step(None, Some(8), (1, plate(0.0), CallKind::Error), start).expect("it starts");
        let quarter = start + millis(225);
        for (shape, kind) in [(plate(48.0), CallKind::Error), (plate(0.0), CallKind::Attention)] {
            let fading = breath_step(Some(&breath), None, (1, shape, kind), quarter).expect("it fades");
            assert_eq!((fading.shape, fading.kind, fading.since), (breath.shape, breath.kind, start), "where and as it was");
            let (at, from) = fading.fading.expect("fading");
            assert_eq!(at, quarter);
            assert!((from - breath_opacity(millis(225), 0.12)).abs() < 1e-6 && from > 0.08, "{from}");
            assert_eq!(fading.ends(), quarter + BREATH_FADE.duration);
            let later = quarter + millis(100);
            assert_eq!(breath_step(Some(&fading), None, (1, plate(96.0), CallKind::Paused), later), Some(fading), "the fade runs on");
            assert_eq!(breath_step(Some(&fading), None, (1, shape, kind), fading.ends()), None);
        }
    }

    #[test]
    fn a_later_call_restarts_the_breath_even_while_one_fades() {
        let start = Instant::now();
        let at = (1, plate(0.0), CallKind::Error);
        let breath = breath_step(None, Some(8), at, start).expect("it starts");
        let later = start + millis(1000);
        assert_eq!(breath_step(Some(&breath), Some(9), at, later), Some(Breath { generation: 9, since: later, ..breath }));
        let fading = Breath { fading: Some((later, 0.05)), ..breath };
        let fresh = breath_step(Some(&fading), Some(9), at, later + millis(10)).expect("a new call");
        assert_eq!((fresh.generation, fresh.fading), (9, None));
    }

    #[test]
    fn the_breath_follows_the_compositor_s_curve_and_rests_after_its_cycles() {
        assert_eq!(breath_opacity(Duration::ZERO, 0.12), 0.0);
        assert!((breath_opacity(millis(450), 0.12) - 0.12).abs() < 1e-6, "the peak at half a period");
        assert!((breath_opacity(millis(900 + 450), 0.08) - 0.08).abs() < 1e-6);
        let rising = breath_opacity(millis(225), 0.12);
        let falling = breath_opacity(millis(675), 0.12);
        assert!((rising - 0.12 * 0.875).abs() < 1e-5 && (falling - 0.12 * 0.75).abs() < 1e-5, "{rising} {falling}");
        assert_eq!(breath_opacity(SPAN, 0.12), 0.0);
        assert_eq!(breath_opacity(SPAN + millis(450), 0.12), 0.0, "no fourth cycle");
    }

    #[test]
    fn a_breath_handed_to_a_bar_that_drew_nothing_for_its_whole_span_goes_unplayed() {
        let at = Instant::now();
        let handed = vec![(1, 5, at), (2, 6, at + millis(1))];
        assert_eq!(still_due(handed.clone(), at + SPAN - millis(1)), [(1, 5), (2, 6)]);
        assert_eq!(still_due(handed, at + SPAN), [(2, 6)]);
    }
}
