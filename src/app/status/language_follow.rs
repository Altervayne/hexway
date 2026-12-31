//! When the input language is read again after something that may have changed
//! it. A switch is posted to another program, and Windows tells of it late,
//! before that program has the new layout, or not at all, so one read is not
//! enough: a few follow over about a second, until the reading changes. None
//! of them waits, and only one is ever due.

// -- Std Imports --
use std::time::Duration;

/// The waits between the reads, the short ones first: 960 ms in all.
const WAITS: [Duration; 5] = [
    Duration::from_millis(30),
    Duration::from_millis(60),
    Duration::from_millis(120),
    Duration::from_millis(250),
    Duration::from_millis(500),
];

/// What the reads reach in the application.
pub(in crate::app) trait LanguageDesk {
    /// Read the language now and show it. Says whether it changed.
    fn read(&mut self) -> bool;
    /// Look again after `wait`, or not at all; it replaces any look due.
    fn look_after(&mut self, wait: Option<Duration>);
}

/// Where the reads under way stand.
#[derive(Clone, Copy, Debug, Default)]
pub(in crate::app) struct LanguageLooks {
    next: usize,
}

impl LanguageLooks {
    /// The indicator was clicked: the switch is only asked for, so the reads
    /// start over.
    pub(in crate::app) fn clicked(&mut self, desk: &mut impl LanguageDesk) {
        self.start(desk);
    }

    /// Windows said the language changed: read, and on the old one, go on.
    pub(in crate::app) fn noticed(&mut self, desk: &mut impl LanguageDesk) {
        match desk.read() {
            true => desk.look_after(None),
            false => self.start(desk),
        }
    }

    /// Another window came to the front: its language shows now, and it may
    /// still be taking the one Windows gives it.
    pub(in crate::app) fn window_changed(&mut self, desk: &mut impl LanguageDesk) {
        desk.read();
        self.start(desk);
    }

    /// A look came due.
    pub(in crate::app) fn looked(&mut self, desk: &mut impl LanguageDesk) {
        if desk.read() {
            return desk.look_after(None);
        }
        desk.look_after(WAITS.get(self.next).copied());
        self.next += 1;
    }

    fn start(&mut self, desk: &mut impl LanguageDesk) {
        self.next = 1;
        desk.look_after(Some(WAITS[0]));
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{LanguageDesk, LanguageLooks, WAITS};
    use std::time::Duration;

    /// A window whose layout turns at given moments, and the cell showing it.
    #[derive(Default)]
    struct Reader {
        now: Duration,
        /// Each layout taken and when.
        turns: Vec<(Duration, u32)>,
        shown: u32,
        due: Option<Duration>,
        reads: usize,
    }

    impl Reader {
        fn turning(turns: &[(u64, u32)]) -> Reader {
            let turns = turns.iter().map(|(at, layout)| (Duration::from_millis(*at), *layout)).collect();
            Reader { turns, ..Reader::default() }
        }

        /// Run every look due, one after another.
        fn run(&mut self, looks: &mut LanguageLooks) {
            while let Some(at) = self.due.take() {
                self.now = at;
                looks.looked(self);
            }
        }
    }

    impl LanguageDesk for Reader {
        fn read(&mut self) -> bool {
            self.reads += 1;
            let now = self.now;
            let layout = self.turns.iter().filter(|(at, _)| *at <= now).map(|(_, layout)| *layout).next_back().unwrap_or(0);
            std::mem::replace(&mut self.shown, layout) != layout
        }

        fn look_after(&mut self, wait: Option<Duration>) {
            self.due = wait.map(|wait| self.now + wait);
        }
    }

    #[test]
    fn a_notice_that_comes_before_the_window_has_the_layout_is_followed_up() {
        let (mut reader, mut looks) = (Reader::turning(&[(80, 1)]), LanguageLooks::default());
        looks.noticed(&mut reader);
        assert_eq!(reader.shown, 0, "read too early");
        reader.run(&mut looks);
        assert_eq!((reader.shown, reader.reads, reader.due), (1, 3, None), "and no more once it changed");
    }

    #[test]
    fn a_click_with_no_notice_is_read_within_about_a_second_and_gives_up_after() {
        let (mut reader, mut looks) = (Reader::turning(&[(700, 1)]), LanguageLooks::default());
        looks.clicked(&mut reader);
        reader.run(&mut looks);
        assert_eq!((reader.shown, reader.due), (1, None));
        assert!(reader.now <= Duration::from_secs(1));
        let (mut reader, mut looks) = (Reader::default(), LanguageLooks::default());
        looks.clicked(&mut reader);
        reader.run(&mut looks);
        assert_eq!((reader.reads, reader.due), (WAITS.len(), None), "nothing is left running");
    }

    #[test]
    fn a_second_click_or_another_window_starts_the_reads_over() {
        let (mut reader, mut looks) = (Reader::turning(&[(1_200, 2)]), LanguageLooks::default());
        looks.clicked(&mut reader);
        for _ in 0..4 {
            reader.now = reader.due.take().expect("due");
            looks.looked(&mut reader);
        }
        looks.clicked(&mut reader);
        assert_eq!(reader.due, Some(reader.now + WAITS[0]));
        reader.run(&mut looks);
        assert_eq!(reader.shown, 2);
        // The new front window reads at once, then takes another layout.
        let (mut reader, mut looks) = (Reader::turning(&[(0, 1), (200, 2)]), LanguageLooks::default());
        looks.window_changed(&mut reader);
        assert_eq!(reader.shown, 1);
        reader.run(&mut looks);
        assert_eq!((reader.shown, reader.due), (2, None));
    }
}
