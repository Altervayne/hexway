//! Asking the running programs of the install to quit, for Setup and the
//! uninstaller alike, with nothing unsaved lost on the way. A recording under
//! way asks nobody: the person stops it first. A program holding an edit not
//! saved, or exporting a video, is asked alone when it says it keeps them: it
//! stays and brings its editor forward; one that would drop them is never
//! asked. Ending a program is the person's own choice, and still never ends
//! one that holds such work. A program that finds work not saved as it is
//! asked stays too, and says so on its host. The programs are found afresh on
//! each go, so one started meanwhile is asked too.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::busy_marks::BusyMarks;
use super::quit_bound::QUIT_LIMIT;
use crate::platform::{RunningHexway, wait_for_exit};
use crate::ui::Busy;

/// How often the wait for the programs looks again.
pub(in crate::app) const QUIT_SLICE: Duration = Duration::from_millis(250);

/// How long a program asked to quit has to take its marks off, or to be
/// taken for one that stays with its work.
const ANSWER_TIME: Duration = Duration::from_secs(1);

/// What asking the programs to quit came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app) enum ProgramsQuit {
    Ended,
    StillRunning,
    /// One cannot be watched ending, so none was asked.
    Unwatched,
    /// One holds work a quit would lose, or records; the others run on.
    Busy(Busy),
    /// One found such work as it was asked and stays; the others asked with it
    /// quit.
    Held(Busy),
}

/// A running program, as the quit asks it.
pub(in crate::app) trait AskedProgram {
    fn marks(&self) -> BusyMarks;
    fn watchable(&self) -> bool;
    /// Ask it to quit, or end it at once when `end`.
    fn stop(&self, end: bool);
    fn ended(&self) -> bool;
}

impl AskedProgram for RunningHexway {
    fn marks(&self) -> BusyMarks {
        BusyMarks::from_bits(self.busy_marks())
    }

    fn watchable(&self) -> bool {
        RunningHexway::watchable(self)
    }

    fn stop(&self, end: bool) {
        RunningHexway::stop(self, end);
    }

    fn ended(&self) -> bool {
        wait_for_exit(std::slice::from_ref(self), Duration::ZERO)
    }
}

/// Ask every program `find` finds to quit, or end each when `end`, and wait
/// for them, `pause` between two looks.
pub(in crate::app) fn quit_programs<P: AskedProgram>(
    mut find: impl FnMut() -> Vec<P>,
    end: bool,
    mut pause: impl FnMut(Duration),
) -> ProgramsQuit {
    if let Some(busy) = held_by_work(&find(), &mut pause) {
        return ProgramsQuit::Busy(busy);
    }
    let running = find();
    if !running.iter().all(AskedProgram::watchable) {
        return ProgramsQuit::Unwatched;
    }
    // A guardian is only asked, and ends once its Hexway has.
    running.iter().for_each(|program| program.stop(end));
    let mut waited = Duration::ZERO;
    loop {
        let left: Vec<&P> = running.iter().filter(|program| !program.ended()).collect();
        if left.is_empty() {
            return ProgramsQuit::Ended;
        }
        // One that found work not saved as it was asked says so and stays.
        if let Some(busy) = left.iter().map(|program| program.marks()).filter(|marks| marks.asks_first).find_map(BusyMarks::waited_for) {
            return ProgramsQuit::Held(busy);
        }
        if waited >= QUIT_LIMIT {
            return ProgramsQuit::StillRunning;
        }
        pause(QUIT_SLICE);
        waited += QUIT_SLICE;
    }
}

/// The work that holds the quit, when one of `running` has any. One that says
/// it keeps its work is asked, so it shows it; its marks follow a clock, so
/// one whose work was just saved simply quits.
fn held_by_work<P: AskedProgram>(running: &[P], pause: &mut impl FnMut(Duration)) -> Option<Busy> {
    if running.iter().any(|program| program.marks().recording) {
        return Some(Busy::Recording);
    }
    let holding: Vec<&P> = running.iter().filter(|program| program.marks().waited_for().is_some()).collect();
    if holding.iter().all(|program| program.marks().asks_first) {
        holding.iter().for_each(|program| program.stop(false));
    }
    let held = || holding.iter().filter(|program| !program.ended()).find_map(|program| program.marks().waited_for());
    let mut waited = Duration::ZERO;
    while held().is_some() && waited < ANSWER_TIME {
        pause(QUIT_SLICE);
        waited += QUIT_SLICE;
    }
    held()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{AskedProgram, ProgramsQuit, quit_programs};
    use crate::app::busy_marks::BusyMarks;
    use crate::ui::Busy;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    /// What a program does when it is asked to quit.
    #[derive(Clone, Copy, PartialEq)]
    enum Does {
        Quits,
        /// It finds an edit as it is asked, and stays with it.
        Holds,
        Hangs,
    }

    struct Fake {
        name: &'static str,
        marks: Cell<BusyMarks>,
        does: Does,
        gone: Cell<bool>,
    }

    /// A fake shared with the test, and who was asked or ended, in order.
    #[derive(Clone)]
    struct Shared(Rc<Fake>, Rc<RefCell<Vec<String>>>);

    impl AskedProgram for Shared {
        fn marks(&self) -> BusyMarks {
            self.0.marks.get()
        }
        fn watchable(&self) -> bool {
            true
        }
        fn stop(&self, end: bool) {
            self.1.borrow_mut().push(format!("{} {}", if end { "end" } else { "ask" }, self.0.name));
            if end {
                return self.0.gone.set(true);
            }
            let marks = self.0.marks.get();
            match self.0.does {
                Does::Holds => self.0.marks.set(BusyMarks { unsaved_edit: true, asks_first: true, ..marks }),
                // One that keeps its work stays; an older one drops it.
                Does::Quits => self.0.gone.set(!(marks.unsaved_edit && marks.asks_first)),
                Does::Hangs => {}
            }
        }
        fn ended(&self) -> bool {
            self.0.gone.get()
        }
    }

    /// Quit `fakes`; what it came to, who was asked, and how many are gone.
    fn quit(fakes: &[(&'static str, BusyMarks, Does)], end: bool) -> (ProgramsQuit, Vec<String>, usize) {
        let asked = Rc::new(RefCell::new(Vec::new()));
        let make = |&(name, marks, does): &(&'static str, BusyMarks, Does)| {
            let fake = Fake { name, marks: Cell::new(marks), does, gone: Cell::new(false) };
            Shared(Rc::new(fake), Rc::clone(&asked))
        };
        let all: Vec<Shared> = fakes.iter().map(make).collect();
        let find = || all.iter().filter(|program| !program.ended()).cloned().collect::<Vec<_>>();
        let came_to = quit_programs(find, end, |_| {});
        let gone = all.iter().filter(|program| program.ended()).count();
        let asked = asked.borrow().clone();
        (came_to, asked, gone)
    }

    fn idle() -> BusyMarks {
        BusyMarks::default()
    }

    fn older_edit() -> BusyMarks {
        BusyMarks { unsaved_edit: true, ..idle() }
    }

    fn edit() -> BusyMarks {
        BusyMarks { asks_first: true, ..older_edit() }
    }

    #[test]
    fn an_edit_an_older_hexway_would_drop_is_never_asked_to_go() {
        let (came_to, asked, gone) = quit(&[("hexway", older_edit(), Does::Quits), ("hexpick", idle(), Does::Quits)], false);
        assert_eq!((came_to, gone), (ProgramsQuit::Busy(Busy::UnsavedEdit), 0));
        assert!(asked.is_empty(), "nothing was asked: {asked:?}");
    }

    #[test]
    fn a_program_that_keeps_its_edit_is_asked_alone_so_it_shows_it_and_the_rest_run_on() {
        let (came_to, asked, gone) = quit(&[("hexway", idle(), Does::Quits), ("hexsnap", edit(), Does::Quits)], false);
        assert_eq!((came_to, gone), (ProgramsQuit::Busy(Busy::UnsavedEdit), 0));
        assert_eq!(asked, ["ask hexsnap"], "a standalone Hexsnap counts as Hexway does");
    }

    #[test]
    fn a_recording_and_an_export_are_waited_for_and_named() {
        let recording = BusyMarks { recording: true, ..idle() };
        let (came_to, asked, gone) = quit(&[("hexway", idle(), Does::Quits), ("hexsnap", recording, Does::Quits)], false);
        assert_eq!((came_to, asked.len(), gone), (ProgramsQuit::Busy(Busy::Recording), 0, 0));
        let exporting = BusyMarks { exporting: true, ..edit() };
        assert_eq!(quit(&[("hexway", exporting, Does::Quits)], false).0, ProgramsQuit::Busy(Busy::Exporting));
    }

    #[test]
    fn an_edit_made_since_the_marks_were_read_is_said_and_not_taken_for_a_hang() {
        let (came_to, _, gone) = quit(&[("hexway", idle(), Does::Holds)], false);
        assert_eq!((came_to, gone), (ProgramsQuit::Held(Busy::UnsavedEdit), 0));
    }

    #[test]
    fn ending_never_ends_a_program_that_holds_an_edit() {
        let (came_to, asked, gone) = quit(&[("hexway", older_edit(), Does::Hangs)], true);
        assert_eq!((came_to, gone), (ProgramsQuit::Busy(Busy::UnsavedEdit), 0), "{asked:?}");
        let (came_to, asked, gone) = quit(&[("hexway", idle(), Does::Hangs)], true);
        assert_eq!((came_to, gone), (ProgramsQuit::Ended, 1), "{asked:?}");
    }

    #[test]
    fn idle_programs_quit_together_and_one_that_hangs_is_still_running() {
        let (came_to, asked, _) = quit(&[("hexway", idle(), Does::Quits), ("hexsnap", idle(), Does::Quits)], false);
        assert_eq!((came_to, asked), (ProgramsQuit::Ended, vec!["ask hexway".to_owned(), "ask hexsnap".to_owned()]));
        assert_eq!(quit(&[("hexway", idle(), Does::Hangs)], false).0, ProgramsQuit::StillRunning);
        assert_eq!(quit(&[], false).0, ProgramsQuit::Ended, "nothing runs");
    }
}
