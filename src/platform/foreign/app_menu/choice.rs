//! Sending a program the entry a person chose. Coming to the front is when a
//! program finds its file changed and asks about it, so nothing seen before
//! the front came back counts: the window, its dialogs and the entry are all
//! looked at again after, and once more right before the entry is sent. Pure:
//! the steps are the session's.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::session::MenuTrouble;
use super::tree::MenuEntry;

/// The longest a program has, in all, to open the submenus on the way to an
/// entry a person chose: they wait for that one, so a slow program gets longer
/// than for a menu merely shown.
const CHOICE_LIMIT: Duration = Duration::from_secs(2);

/// The entry a person chose, as they saw it.
#[derive(Clone, PartialEq, Eq)]
pub struct MenuChoice {
    /// Its place in the menu bar, then in each submenu on its way.
    pub path: Vec<usize>,
    /// What each entry on its way says: programs that go by place give entries
    /// of several submenus one command and the same words.
    pub parents: Vec<String>,
    pub command: u32,
    pub words: String,
}

/// What sending a choice does, one step at a time.
pub(super) trait ChoiceSteps {
    /// Whether the window can take a command now.
    fn check(&self) -> Result<(), MenuTrouble>;
    /// Tell the program every submenu closed.
    fn close(&mut self);
    /// Wait for the front to pass to the window. Returns whether it did.
    fn come_to_front(&mut self) -> bool;
    fn has_front(&self) -> bool;
    /// Open the submenus on the way to `choice` anew, while each entry on it
    /// says what it did, and read the entry there, with the menu it is in.
    /// The program has `within` to answer all of it.
    fn read_anew(&mut self, choice: &MenuChoice, within: Duration) -> Result<(isize, MenuEntry), MenuTrouble>;
    fn post(&mut self, entry: &MenuEntry, at: (isize, usize)) -> Result<(), MenuTrouble>;
}

/// Send `choice`, when the window came to the front and the entry still
/// stands there saying the same.
pub(super) fn send(steps: &mut impl ChoiceSteps, choice: &MenuChoice) -> Result<(), MenuTrouble> {
    let place = *choice.path.last().ok_or(MenuTrouble::Gone)?;
    steps.check()?;
    steps.close();
    if !steps.come_to_front() {
        return Err(MenuTrouble::Behind);
    }
    steps.check()?;
    let read = steps.read_anew(choice, CHOICE_LIMIT);
    steps.close();
    let (menu, entry) = read?;
    if !still_the(&entry, choice) {
        return Err(MenuTrouble::Gone);
    }
    steps.check()?;
    if !steps.has_front() {
        return Err(MenuTrouble::Behind);
    }
    steps.post(&entry, (menu, place))
}

/// Whether `entry` is the one chosen, and can be.
fn still_the(entry: &MenuEntry, choice: &MenuChoice) -> bool {
    let can = !entry.separator && !entry.disabled && !entry.owner_drawn && entry.submenu.is_none();
    can && entry.command == choice.command && entry.words == choice.words
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{CHOICE_LIMIT, ChoiceSteps, Duration, MenuChoice, MenuEntry, MenuTrouble, send, still_the};

    fn entry() -> MenuEntry {
        MenuEntry { words: "&Open".to_owned(), command: 7, ..MenuEntry::default() }
    }

    fn choice() -> MenuChoice {
        MenuChoice { path: vec![0, 1], parents: vec!["&File".to_owned()], command: 7, words: "&Open".to_owned() }
    }

    /// A window that behaves as told, and the steps taken on it.
    struct Made {
        taken: Vec<&'static str>,
        /// What each look at the window finds, in turn, then nothing wrong.
        checks: Vec<Result<(), MenuTrouble>>,
        looked: std::cell::Cell<usize>,
        comes: bool,
        stays: bool,
        /// How long it takes to open the way to the entry.
        takes: Duration,
        entry: Result<MenuEntry, MenuTrouble>,
    }

    impl Made {
        fn sound() -> Made {
            Made { taken: Vec::new(), checks: Vec::new(), looked: std::cell::Cell::new(0), comes: true, stays: true, takes: Duration::ZERO, entry: Ok(entry()) }
        }

        fn sent(mut self) -> (Result<(), MenuTrouble>, Vec<&'static str>) {
            (send(&mut self, &choice()), self.taken)
        }
    }

    impl ChoiceSteps for Made {
        fn check(&self) -> Result<(), MenuTrouble> {
            let at = self.looked.replace(self.looked.get() + 1);
            self.checks.get(at).copied().unwrap_or(Ok(()))
        }

        fn close(&mut self) {
            self.taken.push("close");
        }

        fn come_to_front(&mut self) -> bool {
            self.taken.push("front");
            self.comes
        }

        fn has_front(&self) -> bool {
            self.stays
        }

        fn read_anew(&mut self, choice: &MenuChoice, within: Duration) -> Result<(isize, MenuEntry), MenuTrouble> {
            assert!(*choice == self::choice());
            self.taken.push("read");
            if self.takes > within {
                return Err(MenuTrouble::Slow);
            }
            self.entry.clone().map(|entry| (30, entry))
        }

        fn post(&mut self, entry: &MenuEntry, at: (isize, usize)) -> Result<(), MenuTrouble> {
            assert!(entry.command == 7 && at == (30, 1));
            self.taken.push("post");
            Ok(())
        }
    }

    #[test]
    fn an_entry_is_read_after_the_front_came_back_and_sent_last() {
        let (sent, taken) = Made::sound().sent();
        assert_eq!((sent, taken), (Ok(()), vec!["close", "front", "read", "close", "post"]));
    }

    #[test]
    fn a_window_that_did_not_come_to_the_front_or_left_it_is_sent_nothing() {
        let (sent, taken) = Made { comes: false, ..Made::sound() }.sent();
        assert_eq!((sent, taken), (Err(MenuTrouble::Behind), vec!["close", "front"]));
        let (sent, taken) = Made { stays: false, ..Made::sound() }.sent();
        assert!(sent == Err(MenuTrouble::Behind) && !taken.contains(&"post"));
    }

    #[test]
    fn a_dialog_that_opens_as_the_window_comes_to_the_front_stops_the_entry() {
        // Up before the entry is read again, and up only after.
        for looks in [vec![Ok(()), Err(MenuTrouble::Held)], vec![Ok(()), Ok(()), Err(MenuTrouble::Held)]] {
            let (sent, taken) = Made { checks: looks, ..Made::sound() }.sent();
            assert!(sent == Err(MenuTrouble::Held) && !taken.contains(&"post"), "{taken:?}");
        }
    }

    #[test]
    fn an_entry_that_changed_or_did_not_answer_meanwhile_is_not_sent() {
        let changed = MenuEntry { words: "&Delete".to_owned(), ..entry() };
        for (now, trouble) in [(Ok(changed), MenuTrouble::Gone), (Err(MenuTrouble::Slow), MenuTrouble::Slow)] {
            let (sent, taken) = Made { entry: now, ..Made::sound() }.sent();
            assert!(sent == Err(trouble) && !taken.contains(&"post"));
        }
    }

    #[test]
    fn a_slow_answer_that_arrives_runs_the_entry_once_and_one_past_the_limit_nothing() {
        for takes in [Duration::from_millis(400), CHOICE_LIMIT] {
            let (sent, taken) = Made { takes, ..Made::sound() }.sent();
            assert_eq!((sent, taken), (Ok(()), vec!["close", "front", "read", "close", "post"]), "{takes:?}");
        }
        let (sent, taken) = Made { takes: CHOICE_LIMIT + Duration::from_millis(1), ..Made::sound() }.sent();
        assert_eq!((sent, taken), (Err(MenuTrouble::Slow), vec!["close", "front", "read", "close"]));
    }

    #[test]
    fn a_person_who_moved_on_during_a_slow_answer_runs_nothing() {
        let slow = || Made { takes: Duration::from_millis(1500), ..Made::sound() };
        let gone = vec![Ok(()), Ok(()), Err(MenuTrouble::Gone)];
        for (made, trouble) in [(Made { stays: false, ..slow() }, MenuTrouble::Behind), (Made { checks: gone, ..slow() }, MenuTrouble::Gone)] {
            let (sent, taken) = made.sent();
            assert_eq!((sent, taken), (Err(trouble), vec!["close", "front", "read", "close"]));
        }
    }

    #[test]
    fn a_window_windows_calls_hung_is_refused_before_anything_is_sent() {
        let (sent, taken) = Made { checks: vec![Err(MenuTrouble::Hung)], ..Made::sound() }.sent();
        assert_eq!((sent, taken), (Err(MenuTrouble::Hung), Vec::new()));
    }

    #[test]
    fn an_entry_is_chosen_only_while_it_says_the_same_and_can_be() {
        assert!(still_the(&entry(), &choice()));
        assert!(still_the(&MenuEntry { ticked: true, ..entry() }, &choice()));
        for other in [
            MenuEntry { command: 8, ..entry() },
            MenuEntry { words: "&Delete".to_owned(), ..entry() },
            MenuEntry { disabled: true, ..entry() },
            MenuEntry { separator: true, ..entry() },
            MenuEntry { owner_drawn: true, ..entry() },
            MenuEntry { submenu: Some(3), ..entry() },
        ] {
            assert!(!still_the(&other, &choice()), "{}", other.words);
        }
    }
}
