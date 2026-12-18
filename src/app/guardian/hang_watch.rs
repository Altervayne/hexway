//! A guardian's watch for a hang of the Hexway it watches, around the pure
//! judge: the looks at Hexway's threads on the guardian's own clock, the
//! question shown and closed, and the person's answer, End ending Hexway.
//! The taskbar is never touched here: once Hexway is ended, its end wakes
//! the guardian like any other, and the record is settled then, under the
//! settle lock, as a hang. Debug builds only trace the hang, unless
//! `HEXWAY_HANG_ASK=1` has them ask, for checking the question by hand.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::hang_judge::{
    Choice, HangJudge, HangStep, LOOK_EVERY, ThreadLooks, asked_line, choice_line, end_failed_line, explorer_busy,
    explorer_busy_line, responds_line, thread_token, unasked_line,
};
use super::question_words::question_words;
use super::say;
use crate::app::takeover::{WayBack, unix_now};
use crate::platform::{
    HangAnswer, HangQuestion, WatchedHexway, hang_ask_forced, look_at_explorer, look_at_threads, trace_start,
};

/// The watch, its clock counted from its start.
pub(super) struct HangWatch {
    process_id: u32,
    judge: HangJudge,
    origin: Instant,
    next_look: Instant,
    question: Option<HangQuestion>,
}

impl HangWatch {
    /// Watch the Hexway process `process_id`, the first look one interval on.
    pub(super) fn new(process_id: u32) -> HangWatch {
        let origin = Instant::now();
        HangWatch {
            process_id,
            judge: HangJudge::new(!cfg!(debug_assertions) || hang_ask_forced()),
            origin,
            next_look: origin + LOOK_EVERY,
            question: None,
        }
    }

    /// When the next look is due, `None` once Hexway's end is awaited.
    pub(super) fn look_at(&self) -> Option<Instant> {
        self.judge.looks().then_some(self.next_look)
    }

    /// The question shown, if any.
    pub(super) fn question(&self) -> Option<&HangQuestion> {
        self.question.as_ref()
    }

    /// How the hold ended once Hexway has.
    pub(super) fn way_back(&self) -> WayBack {
        self.judge.way_back()
    }

    fn at(&self) -> Duration {
        self.origin.elapsed()
    }

    /// Look at Hexway's threads, and ask, say or close as the judge says.
    pub(super) fn look(&mut self) {
        self.next_look = Instant::now() + LOOK_EVERY;
        let threads = look_at_threads(self.process_id);
        // Explorer is looked at only while the UI thread reads hung.
        let explorer_busy = threads.ui == Some(true) && explorer_busy(look_at_explorer());
        match self.judge.look(self.at(), ThreadLooks { ui: threads.ui, tray: threads.tray, explorer_busy }) {
            HangStep::Nothing => {}
            HangStep::ExplorerBusy => {
                trace_start("guardian hang waits on explorer", String::new);
                say(&explorer_busy_line(unix_now()));
            }
            HangStep::Hung(thread) => {
                trace_start("guardian hang", || format!("(thread={} asks=no)", thread_token(thread)));
            }
            HangStep::Ask(thread) => {
                trace_start("guardian hang", || format!("(thread={} asks=yes)", thread_token(thread)));
                say(&asked_line(thread, unix_now()));
                self.question = HangQuestion::ask(question_words());
                if self.question.is_none() {
                    self.unasked();
                }
            }
            HangStep::Responds { asked } => {
                trace_start("guardian hang over", || format!("(asked={})", if asked { "yes" } else { "no" }));
                if asked {
                    self.close();
                    say(&responds_line(unix_now()));
                }
            }
        }
    }

    /// Take the answer to the question, which has come: End ends `hexway`,
    /// whose end then wakes the guardian.
    pub(super) fn hear_answer(&mut self, hexway: &WatchedHexway) {
        let choice = match self.question.take().and_then(|mut question| question.answer()) {
            Some(HangAnswer::End) => Choice::End,
            Some(HangAnswer::Wait) => Choice::Wait,
            None => return self.unasked(),
        };
        let Some(choice) = self.judge.answer(self.at(), choice) else {
            return;
        };
        trace_start("guardian answer", || format!("(choice={choice:?})"));
        say(&choice_line(choice, unix_now()));
        if choice == Choice::End && !hexway.end() {
            self.judge.end_failed(self.at());
            say(&end_failed_line(unix_now()));
        }
    }

    /// Close the question, if one is shown.
    pub(super) fn close(&mut self) {
        drop(self.question.take());
    }

    /// The question could not be shown: it counts as Wait.
    fn unasked(&mut self) {
        self.question = None;
        if self.judge.answer(self.at(), Choice::Wait).is_some() {
            say(&unasked_line(unix_now()));
        }
    }
}
