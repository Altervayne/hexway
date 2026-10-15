//! The calls windows make, against a model made up in memory: a call that
//! begins behind and ends in front or when the app moves on, one breath per
//! call, the still plate of an answer, the lane alone for a state back within
//! 30 s, the order of the plates, Start's count and the calm's end line.

#[cfg(test)]
mod tests {
    use super::super::calls::{ANSWERS_FOR, CallMoment, FLAP_QUIET, KEPT_FOR, group_call, unseen_without_button};
    use super::super::model::{WindowEntry, WindowModel};
    use crate::platform::{ForeignWindow, ProcessFacts, WindowFlags, WindowReading};
    use crate::tray::ProgressState::{self, Error, Indeterminate, Normal, Paused};
    use crate::ui::{CallKind, CallShown};

    /// The window in front at the start of every test.
    const FRONT: isize = 9;

    fn reading(bits: isize, cloaked: bool) -> WindowReading {
        WindowReading {
            window: ForeignWindow::for_test(bits, 100 + bits as u32),
            cloaked,
            title: format!("Window {bits}"),
            class_name: "Class".to_owned(),
            flags: WindowFlags::default(),
            screen: None,
        }
    }

    /// Windows 1 to 4 behind and `FRONT` in front, the apps' states, and the
    /// breaths handed so far.
    struct Bench {
        model: WindowModel,
        states: Vec<(isize, ProgressState)>,
        breaths: u64,
    }

    impl Bench {
        fn new() -> Bench {
            let mut model = WindowModel::default();
            for bits in [1, 2, 3, 4, FRONT] {
                model.take_reading(reading(bits, false), &mut |_| ProcessFacts::default());
            }
            model.came_forward(FRONT);
            Bench { model, states: Vec::new(), breaths: 0 }
        }

        fn state_of(&self, bits: isize) -> Option<ProgressState> {
            self.states.iter().find(|(window, _)| *window == bits).map(|(_, state)| *state)
        }

        /// The app of `bits` shows `state`, followed at `now`.
        fn set(&mut self, bits: isize, state: Option<ProgressState>, now: u64) {
            self.set_with(bits, state, CallMoment { now, ..CallMoment::default() });
        }

        fn set_with(&mut self, bits: isize, state: Option<ProgressState>, moment: CallMoment) {
            self.states.retain(|(window, _)| *window != bits);
            self.states.extend(state.map(|state| (bits, state)));
            self.follow(moment);
        }

        fn follow(&mut self, moment: CallMoment) {
            let states = self.states.clone();
            let state_of = |entry: &WindowEntry| states.iter().find(|(window, _)| *window == entry.bits()).map(|(_, state)| *state);
            self.model.follow_calls(state_of, moment, &mut self.breaths);
        }

        fn at(&mut self, now: u64) {
            self.follow(CallMoment { now, ..CallMoment::default() });
        }

        fn entry(&self, bits: isize) -> &WindowEntry {
            self.model.entry(bits).expect("a window of the bench")
        }

        /// What the button of `bits` alone shows.
        fn call(&self, bits: isize) -> Option<CallShown> {
            group_call(&[self.entry(bits)], self.state_of(bits))
        }

        fn kind(&self, bits: isize) -> Option<CallKind> {
            self.call(bits).map(|call| call.kind)
        }

        /// The window `bits` comes forward, then `FRONT` again.
        fn looked_at(&mut self, bits: isize, now: u64) {
            self.model.came_forward(bits);
            self.at(now);
            self.model.came_forward(FRONT);
            self.at(now);
        }
    }

    #[test]
    fn an_error_or_a_pause_behind_calls_until_its_window_comes_forward() {
        for (state, kind) in [(Error, CallKind::Error), (Paused, CallKind::Paused)] {
            let mut bench = Bench::new();
            bench.set(1, Some(state), 0);
            assert_eq!(bench.call(1), Some(CallShown { kind, breath: Some(1) }), "{state:?}");
            bench.model.hand_breaths();
            bench.at(60_000);
            assert_eq!(bench.call(1), Some(CallShown { kind, breath: None }), "still, until looked at");
            bench.model.came_forward(1);
            bench.at(61_000);
            assert_eq!(bench.call(1), None, "{state:?}: brought forward");
        }
    }

    #[test]
    fn coming_forward_between_two_looks_still_counts_as_seen() {
        let mut bench = Bench::new();
        bench.set(1, Some(Error), 0);
        bench.looked_at(1, 500);
        assert_eq!(bench.call(1), None);
        assert!(!bench.entry(1).calls.unseen());
        bench.set(1, Some(Normal), 1_000);
        bench.set(1, Some(Paused), 40_000);
        bench.at(41_000);
        bench.at(90_000);
        assert_eq!(bench.kind(1), Some(CallKind::Paused), "a window once in front calls again later, and holds");
    }

    #[test]
    fn the_app_leaving_the_state_ends_the_call_at_once() {
        for after in [None, Some(Normal), Some(Indeterminate)] {
            for state in [Error, Paused] {
                let mut bench = Bench::new();
                bench.set(1, Some(state), 0);
                bench.set(1, after, 100);
                assert_eq!(bench.call(1), None, "{state:?} then {after:?}");
                assert!(!bench.entry(1).calls.unseen());
            }
        }
        let mut bench = Bench::new();
        bench.set(1, Some(Error), 0);
        bench.set(1, Some(Paused), 100);
        assert_eq!(bench.call(1), Some(CallShown { kind: CallKind::Paused, breath: Some(2) }), "a new state, a new call");
    }

    #[test]
    fn each_call_breathes_once_and_a_new_value_is_not_a_new_call() {
        let mut bench = Bench::new();
        bench.set(1, Some(Error), 0);
        bench.at(10);
        assert_eq!(bench.call(1), Some(CallShown { kind: CallKind::Error, breath: Some(1) }), "kept until handed");
        bench.model.hand_breaths();
        bench.set(1, Some(Error), 20);
        assert_eq!(bench.call(1), Some(CallShown { kind: CallKind::Error, breath: None }));
        assert_eq!(bench.breaths, 1, "no second breath for the same error");
        bench.set(2, Some(Error), 30);
        assert_eq!(bench.call(2).and_then(|call| call.breath), Some(2), "another window's call has its own");
    }

    #[test]
    fn a_call_that_answers_an_ask_holds_a_still_plate_and_one_kept_through_it_stays_seen() {
        let answering = |now| CallMoment { now, answering: true, ..CallMoment::default() };
        let mut bench = Bench::new();
        bench.set_with(1, Some(Error), answering(0));
        assert_eq!(bench.call(1), Some(CallShown { kind: CallKind::Error, breath: None }));
        assert_eq!(bench.breaths, 0);
        bench.set(2, Some(Paused), 0);
        bench.looked_at(2, 100);
        bench.follow(answering(5_000));
        assert_eq!(bench.call(2), None, "sent again through the grace: still seen");
        bench.model.flashed(3);
        bench.follow(answering(5_100));
        assert_eq!(bench.call(3).and_then(|call| call.breath), Some(2), "attention is never an answer");
    }

    #[test]
    fn a_state_back_within_thirty_seconds_of_its_plate_going_draws_its_lane_only() {
        let mut bench = Bench::new();
        bench.set(1, Some(Error), 0);
        bench.looked_at(1, 1_000);
        bench.set(1, Some(Normal), 2_000);
        bench.set(1, Some(Error), 1_000 + FLAP_QUIET - 1);
        assert_eq!(bench.call(1), None, "seen 30 s ago less a millisecond");
        bench.set(1, Some(Normal), 1_000 + FLAP_QUIET);
        bench.set(1, Some(Error), 1_000 + FLAP_QUIET);
        assert_eq!(bench.kind(1), Some(CallKind::Error), "30 s after the plate went");

        let mut left = Bench::new();
        left.set(1, Some(Paused), 0);
        left.set(1, None, 5_000);
        left.set(1, Some(Paused), 10_000);
        left.set(1, None, 12_000);
        left.set(1, Some(Paused), 5_000 + FLAP_QUIET - 1);
        assert_eq!(left.call(1), None, "a flap held back does not count as a plate going");
        left.set(1, None, 5_000 + FLAP_QUIET);
        left.set(1, Some(Paused), 5_000 + FLAP_QUIET);
        assert_eq!(left.kind(1), Some(CallKind::Paused));
        left.set(1, Some(Error), 5_000 + FLAP_QUIET + 1);
        assert_eq!(left.kind(1), Some(CallKind::Error), "each state flaps on its own");
        assert_eq!(left.breaths, 3);
    }

    #[test]
    fn the_window_in_front_never_takes_a_plate_even_once_it_is_behind() {
        let mut bench = Bench::new();
        bench.set(FRONT, Some(Error), 0);
        assert_eq!(bench.call(FRONT), None);
        bench.model.came_forward(1);
        bench.at(100);
        assert_eq!(bench.call(FRONT), None, "seen when it came");
        assert_eq!(bench.breaths, 0);
    }

    #[test]
    fn an_error_comes_before_attention_and_attention_before_a_pause() {
        let mut bench = Bench::new();
        bench.model.flashed(1);
        bench.set(1, Some(Error), 0);
        assert_eq!(bench.kind(1), Some(CallKind::Error), "flashed and failed");
        assert!(bench.entry(1).attention, "attention keeps its pip");
        bench.model.flashed(2);
        bench.set(2, Some(Paused), 0);
        assert_eq!(bench.kind(2), Some(CallKind::Attention), "paused and flashed");
        bench.set(3, Some(Paused), 0);
        let group = [bench.entry(1), bench.entry(2), bench.entry(3)];
        assert_eq!(group_call(&group, Some(Error)).map(|call| call.kind), Some(CallKind::Error));
        assert_eq!(group_call(&group[1..], Some(Paused)).map(|call| call.kind), Some(CallKind::Attention));
        assert_eq!(group_call(&group[2..], Some(Paused)).map(|call| call.kind), Some(CallKind::Paused));
    }

    #[test]
    fn a_pause_shows_no_plate_on_a_button_whose_lane_shows_an_error() {
        let mut bench = Bench::new();
        bench.set(1, Some(Error), 0);
        bench.looked_at(1, 10);
        bench.set(2, Some(Paused), 20);
        let group = [bench.entry(1), bench.entry(2)];
        assert_eq!(group_call(&group, Some(Error)), None, "the dashes are not on the button");
        assert_eq!(bench.kind(2), Some(CallKind::Paused), "its own row shows it");
    }

    #[test]
    fn a_group_breathes_the_newest_breath_of_a_window_that_calls() {
        let mut bench = Bench::new();
        bench.set(1, Some(Error), 0);
        bench.set(2, Some(Error), 10);
        let group = [bench.entry(2), bench.entry(1)];
        assert_eq!(group_call(&group, Some(Error)), Some(CallShown { kind: CallKind::Error, breath: Some(2) }));
        bench.model.hand_breaths();
        bench.set(3, Some(Paused), 20);
        let group = [bench.entry(1), bench.entry(3)];
        assert_eq!(group_call(&group, Some(Error)), Some(CallShown { kind: CallKind::Error, breath: None }), "a pause the plate does not show");
    }

    #[test]
    fn a_request_for_attention_breathes_once_with_its_window() {
        let mut bench = Bench::new();
        bench.model.flashed(2);
        bench.at(0);
        assert_eq!(bench.call(2), Some(CallShown { kind: CallKind::Attention, breath: Some(1) }));
        bench.model.hand_breaths();
        bench.at(100);
        assert_eq!(bench.call(2), Some(CallShown { kind: CallKind::Attention, breath: None }), "still asking: no breath again");
        bench.looked_at(2, 200);
        bench.model.flashed(2);
        bench.at(300);
        assert_eq!(bench.call(2).and_then(|call| call.breath), Some(2), "a new request");
    }

    #[test]
    fn start_counts_each_calling_window_without_a_button_once() {
        let mut bench = Bench::new();
        bench.model.take_reading(reading(5, true), &mut |_| ProcessFacts::default());
        bench.model.flashed(1);
        bench.set(1, Some(Error), 0);
        bench.set(2, Some(Paused), 0);
        bench.set(3, Some(Error), 0);
        bench.looked_at(3, 10);
        bench.set(5, Some(Error), 20);
        bench.model.flashed(4);
        let entries = bench.model.entries();
        assert_eq!(unseen_without_button(entries, |_| false), 3, "1 once, 2 and 4; 3 seen, 5 not listed");
        assert_eq!(unseen_without_button(entries, |bits| bits == 2), 2);
        assert_eq!(unseen_without_button(entries, |bits| bits != 4), 1);
    }

    #[test]
    fn a_call_from_the_calm_still_unseen_at_its_end_is_named_once() {
        let calm = |now| CallMoment { now, calm: true, ..CallMoment::default() };
        let mut bench = Bench::new();
        bench.set_with(1, Some(Error), calm(0));
        bench.set_with(2, Some(Paused), calm(0));
        bench.looked_at(2, 10);
        bench.set(3, Some(Error), 20);
        let named: Vec<isize> = bench.model.end_calm_calls().into_iter().map(ForeignWindow::bits).collect();
        assert_eq!(named, [1], "2 was seen, 3 came after");
        assert!(bench.model.end_calm_calls().is_empty(), "the next calm starts with none");
        assert_eq!(bench.call(1).map(|call| call.breath), Some(Some(1)), "the breath came, the bar keeps it still");
    }

    #[test]
    fn giving_the_role_back_forgets_every_flap() {
        let mut bench = Bench::new();
        bench.set(1, Some(Error), 0);
        bench.model.hand_breaths();
        bench.set(1, None, 100);
        bench.model.forget_calls();
        bench.set_with(1, Some(Error), CallMoment { now: 200, answering: true, ..CallMoment::default() });
        assert_eq!(bench.call(1), Some(CallShown { kind: CallKind::Error, breath: None }));
    }

    /// The apps asked again at 0: window 1's error unseen, window 2's seen,
    /// both dropped by the grace at 2 s.
    fn re_asked() -> Bench {
        let mut bench = Bench::new();
        bench.set(1, Some(Error), 0);
        bench.set(2, Some(Error), 0);
        bench.looked_at(2, 0);
        bench.model.hand_breaths();
        bench.model.keep_calls(0);
        bench.set(1, None, 2_000);
        bench.set(2, None, 2_000);
        bench
    }

    #[test]
    fn a_call_sent_again_after_the_grace_comes_back_as_it_was_with_no_breath() {
        for answer in [2_500, 3_500] {
            let mut bench = re_asked();
            assert_eq!(bench.call(1), None, "no lane while it is away: no plate");
            bench.set(1, Some(Error), answer);
            bench.set(2, Some(Error), answer);
            assert_eq!(bench.call(1), Some(CallShown { kind: CallKind::Error, breath: None }), "{answer}: unseen, still");
            assert_eq!(bench.call(2), None, "{answer}: seen stays seen");
            assert_eq!(bench.breaths, 2, "{answer}: no breath");
        }
    }

    #[test]
    fn a_call_kept_at_a_re_ask_is_let_go_after_thirty_seconds_and_once_sent_again() {
        let mut late = re_asked();
        late.set(1, Some(Error), KEPT_FOR - 1);
        assert_eq!(late.kind(1), Some(CallKind::Error), "kept to the last millisecond");
        let mut gone = re_asked();
        gone.at(KEPT_FOR);
        gone.set(1, Some(Error), KEPT_FOR + 1);
        assert_eq!(gone.call(1), None, "the plate went when the keep ended: back at once is a flap");
        gone.set(1, None, KEPT_FOR + 2);
        gone.set(1, Some(Error), KEPT_FOR + FLAP_QUIET);
        assert_eq!(gone.call(1).and_then(|call| call.breath), Some(3), "a new error once the keep ended");
        let mut confirmed = Bench::new();
        confirmed.set(1, Some(Error), 0);
        confirmed.model.hand_breaths();
        confirmed.model.keep_calls(0);
        confirmed.at(ANSWERS_FOR);
        confirmed.set(1, None, 10_000);
        confirmed.set(1, Some(Error), 12_000);
        assert_eq!(confirmed.call(1), None, "sent again in the grace: back within 30 s is a flap");
    }

    #[test]
    fn behind_one_of_hexway_s_surfaces_the_window_in_front_still_calls() {
        let mut bench = Bench::new();
        bench.set_with(FRONT, Some(Error), CallMoment { now: 0, hexway_in_front: true, ..CallMoment::default() });
        assert_eq!(bench.call(FRONT), Some(CallShown { kind: CallKind::Error, breath: Some(1) }));
        bench.set_with(FRONT, Some(Error), CallMoment { now: 10, ..CallMoment::default() });
        assert_eq!(bench.kind(FRONT), Some(CallKind::Error), "Hexway's surface closing is not the window coming forward");
        bench.model.came_forward(FRONT);
        bench.at(20);
        assert_eq!(bench.call(FRONT), None);
    }
}
