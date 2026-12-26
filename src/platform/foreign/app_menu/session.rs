//! One use of another program's menu bar, from its first submenu to its close:
//! the program hears what a menu of its own would send it (`WM_INITMENU` once,
//! `WM_INITMENUPOPUP` as each submenu opens, `WM_UNINITMENUPOPUP` as each
//! closes), so its ticks and disabled entries are fresh, and a chosen entry
//! goes back as the message its menu asks for. Off the UI thread only: an
//! opening waits for its answer, a moment at most, and a choice longer. A
//! program too busy to answer in time is asked again the next time; one Windows
//! calls hung, or that refuses, is sent nothing more.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Windows Imports --
use windows::Win32::Foundation::{ERROR_ACCESS_DENIED, GetLastError, LPARAM, SetLastError, WIN32_ERROR, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, SMTO_ABORTIFHUNG, SMTO_ERRORONEXIT, SendMessageTimeoutW, SendNotifyMessageW, WM_COMMAND, WM_INITMENU,
    WM_INITMENUPOPUP, WM_MENUCOMMAND, WM_UNINITMENUPOPUP,
};

// -- Crate Imports --
use super::super::foreign_window::ForeignWindow;
use super::super::window_dialogs::is_disabled;
use super::READ_LIMIT;
use super::choice::{ChoiceSteps, MenuChoice, send};
use super::front::{has_front, wait_to_be_in_front};
use super::handles::{ForeignMenus, menu_bar, wants_places};
use super::tree::{MenuEntry, Menus, read};

/// The longest one message waits for its answer while menus are shown.
const MESSAGE_LIMIT: Duration = Duration::from_millis(250);
/// How long opening the menu bar's submenus ahead goes on; the ones left over
/// are asked as they open.
const AHEAD_LIMIT: Duration = Duration::from_millis(100);

/// Why a menu did not open or an entry was not chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuTrouble {
    /// The window, its menu bar, or the entry is not the one it was.
    Gone,
    /// A dialog of its own holds the window.
    Held,
    /// Windows refuses what is sent to it: it is above Hexway's level.
    Refused,
    /// Windows calls it not responding.
    Hung,
    /// It did not answer in time, this once.
    Slow,
    /// It did not come to the front.
    Behind,
}

/// A submenu on the way to another: its place, and what its entry said when it
/// was shown.
pub type MenuStep = (usize, String);

/// What a submenu held when it opened.
pub type MenuHeld = Result<Vec<MenuEntry>, MenuTrouble>;

/// A window's menu bar while it is in use.
pub struct MenuSession {
    window: ForeignWindow,
    bar: isize,
    /// The open submenus with their places, the outermost first.
    opened: Vec<(usize, isize)>,
    /// The program was told its menu bar is in use.
    told: bool,
    /// Why it is sent nothing more.
    lost: Option<MenuTrouble>,
    /// When the messages of a choice, all together, are waited for no longer.
    until: Option<Instant>,
}

impl MenuSession {
    /// The menu bar of `window` as it stands, told nothing yet.
    pub fn new(window: ForeignWindow) -> Option<MenuSession> {
        let bar = window.is_alive().then(|| menu_bar(window)).flatten()?;
        Some(MenuSession { window, bar, opened: Vec::new(), told: false, lost: None, until: None })
    }

    pub fn window(&self) -> ForeignWindow {
        self.window
    }

    /// Open the submenu at the end of `way` and the ones before it, closing
    /// any other, and read what it holds now. `Gone` when one on the way no
    /// longer says what it did: the menu bar is another by now.
    pub fn open(&mut self, way: &[MenuStep]) -> MenuHeld {
        self.check()?;
        self.close_past(way.len());
        self.tell()?;
        for (depth, (place, words)) in way.iter().enumerate() {
            let menu = if depth == 0 { self.bar } else { self.opened[depth - 1].1 };
            let submenu = submenu_saying(&ForeignMenus, menu, *place, words).ok_or(MenuTrouble::Gone)?;
            if self.opened.get(depth) != Some(&(*place, submenu)) {
                self.close_past(depth);
                self.enter(*place, submenu)?;
            }
        }
        let began = Instant::now();
        let (entries, _) = read(&ForeignMenus, self.innermost(), &|| began.elapsed() >= READ_LIMIT);
        Ok(entries)
    }

    /// Open and close each submenu of the menu bar in `tops` while its own
    /// window has the front, and read it: a program asks which part of it has
    /// the keyboard, and finds none once a menu of Hexway's took it. The first
    /// one is always asked, the others while there is time.
    pub fn open_ahead(&mut self, tops: &[MenuStep]) -> Result<Vec<(usize, MenuHeld)>, MenuTrouble> {
        let began = Instant::now();
        let mut held = Vec::new();
        for (index, top) in tops.iter().enumerate() {
            if index > 0 && (began.elapsed() >= AHEAD_LIMIT || !has_front(self.window)) {
                break;
            }
            let one = self.open(std::slice::from_ref(top));
            match one {
                Err(trouble) if trouble != MenuTrouble::Slow => return Err(trouble),
                _ => {}
            }
            let slow = one.is_err();
            held.push((top.0, one));
            if slow {
                break;
            }
        }
        self.close_past(0);
        Ok(held)
    }

    /// Post the entry `choice` names, once every submenu closed and the window
    /// has the front back, so what the command opens is in front.
    pub fn choose(mut self, choice: &MenuChoice) -> Result<(), MenuTrouble> {
        send(&mut self, choice)
    }

    /// The program hears that its menu bar is in use, once each use.
    fn tell(&mut self) -> Result<(), MenuTrouble> {
        if !self.told {
            self.send(WM_INITMENU, self.bar, 0)?;
            self.told = true;
        }
        Ok(())
    }

    /// Open `submenu`, the one at `place` of the innermost open.
    fn enter(&mut self, place: usize, submenu: isize) -> Result<(), MenuTrouble> {
        self.opened.push((place, submenu));
        let sent = self.send(WM_INITMENUPOPUP, submenu, place as isize & 0xFFFF);
        if sent.is_err() {
            self.close_past(self.opened.len() - 1);
        }
        sent
    }

    fn innermost(&self) -> isize {
        self.opened.last().map_or(self.bar, |(_, submenu)| *submenu)
    }

    /// Close every open submenu past the first `kept`, the innermost first. No
    /// answer is waited for; the program takes these before anything sent or
    /// posted after them.
    fn close_past(&mut self, kept: usize) {
        while self.opened.len() > kept {
            if let Some((_, submenu)) = self.opened.pop().filter(|_| self.lost.is_none()) {
                // SAFETY: a message with numbers alone, handed over without
                // waiting.
                let _ = unsafe { SendNotifyMessageW(self.window.handle(), WM_UNINITMENUPOPUP, WPARAM(submenu as usize), LPARAM(0)) };
            }
        }
    }

    /// Send a message of numbers alone and wait for its answer, as long as
    /// `time_left` says.
    fn send(&mut self, message: u32, first: isize, second: isize) -> Result<(), MenuTrouble> {
        let limit = time_left(self.until, Instant::now()).ok_or(MenuTrouble::Slow)?;
        // SAFETY: a message with numbers alone, given up at the time said or
        // when the program does not answer; the last error is this thread's.
        let answer = unsafe {
            SetLastError(WIN32_ERROR(0));
            let flags = SMTO_ABORTIFHUNG | SMTO_ERRORONEXIT;
            let sent = SendMessageTimeoutW(self.window.handle(), message, WPARAM(first as usize), LPARAM(second), flags, limit, None);
            (sent.0 != 0).then_some(()).ok_or_else(|| GetLastError())
        };
        answer.map_err(|code| {
            let trouble = trouble_of(code, self.window.is_alive(), self.window.flags().hung);
            if matches!(trouble, MenuTrouble::Refused | MenuTrouble::Hung) {
                self.lost = Some(trouble);
            }
            trouble
        })
    }
}

impl ChoiceSteps for MenuSession {
    fn check(&self) -> Result<(), MenuTrouble> {
        if let Some(trouble) = self.lost {
            return Err(trouble);
        }
        if !self.window.is_alive() || menu_bar(self.window) != Some(self.bar) {
            return Err(MenuTrouble::Gone);
        }
        if self.window.flags().hung {
            return Err(MenuTrouble::Hung);
        }
        if is_disabled(self.window.handle()) { Err(MenuTrouble::Held) } else { Ok(()) }
    }

    fn close(&mut self) {
        self.close_past(0);
        self.told = false;
    }

    fn come_to_front(&mut self) -> bool {
        wait_to_be_in_front(self.window)
    }

    fn has_front(&self) -> bool {
        has_front(self.window)
    }

    fn read_anew(&mut self, choice: &MenuChoice, within: Duration) -> Result<(isize, MenuEntry), MenuTrouble> {
        let (last, on_the_way) = choice.path.split_last().ok_or(MenuTrouble::Gone)?;
        if on_the_way.len() != choice.parents.len() {
            return Err(MenuTrouble::Gone);
        }
        self.until = Some(Instant::now() + within);
        self.tell()?;
        for (place, words) in on_the_way.iter().zip(&choice.parents) {
            let submenu = way_down(&ForeignMenus, self.innermost(), *place, words).ok_or(MenuTrouble::Gone)?;
            self.enter(*place, submenu)?;
        }
        let menu = self.innermost();
        Ok((menu, ForeignMenus.entry(menu, *last).ok_or(MenuTrouble::Gone)?))
    }

    fn post(&mut self, entry: &MenuEntry, at: (isize, usize)) -> Result<(), MenuTrouble> {
        let (message, first, second) = message_for(entry, at, wants_places(self.bar));
        // SAFETY: posts a message of numbers alone to a window's queue.
        let posted = unsafe { PostMessageW(Some(self.window.handle()), message, WPARAM(first), LPARAM(second)) };
        posted.map_err(|_| MenuTrouble::Refused)
    }
}

impl Drop for MenuSession {
    /// The program hears that every submenu closed, however the use ended.
    fn drop(&mut self) {
        self.close_past(0);
    }
}

/// How long the next message waits, in milliseconds: what is left `until` the
/// end of a choice, or a message's own limit. None once nothing is left.
fn time_left(until: Option<Instant>, now: Instant) -> Option<u32> {
    let left = until.map_or(MESSAGE_LIMIT, |until| until.saturating_duration_since(now));
    u32::try_from(left.as_millis()).ok().filter(|left| *left > 0)
}

/// What a message not answered means, by its error and by what Windows says of
/// the window right after.
fn trouble_of(code: WIN32_ERROR, alive: bool, hung: bool) -> MenuTrouble {
    match () {
        () if code == ERROR_ACCESS_DENIED => MenuTrouble::Refused,
        () if !alive => MenuTrouble::Gone,
        () if hung => MenuTrouble::Hung,
        () => MenuTrouble::Slow,
    }
}

/// The submenu of the entry at `place` of `menu`, while it says `words`.
fn submenu_saying(menus: &impl Menus, menu: isize, place: usize, words: &str) -> Option<isize> {
    menus.entry(menu, place).filter(|entry| entry.words == words)?.submenu
}

/// As `submenu_saying`, while the entry can be used now.
fn way_down(menus: &impl Menus, menu: isize, place: usize, words: &str) -> Option<isize> {
    menus.entry(menu, place).filter(|entry| !entry.disabled)?;
    submenu_saying(menus, menu, place, words)
}

/// The message that says `entry` was chosen, with its two numbers: by its
/// command, or `by_place` in its `menu`.
fn message_for(entry: &MenuEntry, (menu, place): (isize, usize), by_place: bool) -> (u32, usize, isize) {
    if by_place { (WM_MENUCOMMAND, place, menu) } else { (WM_COMMAND, (entry.command & 0xFFFF) as usize, 0) }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{ERROR_ACCESS_DENIED, MenuEntry, MenuSession, MenuTrouble, Menus, WIN32_ERROR, WM_COMMAND, WM_MENUCOMMAND, message_for, submenu_saying, time_left, trouble_of, way_down};
    use std::time::{Duration, Instant};
    use crate::platform::ForeignWindow;

    #[test]
    fn a_command_goes_by_its_number_or_by_its_place_in_its_own_menu() {
        let high = MenuEntry { command: 0x1_0007, ..MenuEntry::default() };
        assert_eq!(message_for(&high, (30, 2), false), (WM_COMMAND, 7, 0));
        assert_eq!(message_for(&high, (30, 2), true), (WM_MENUCOMMAND, 2, 30));
    }

    #[test]
    fn the_messages_of_a_choice_share_one_limit_and_others_have_their_own() {
        let now = Instant::now();
        let until = Some(now + Duration::from_secs(2));
        let after = |ms| time_left(until, now + Duration::from_millis(ms));
        assert_eq!([0, 1500, 2000, 2500].map(after), [Some(2000), Some(500), None, None]);
        assert_eq!(time_left(None, now), Some(250));
    }

    #[test]
    fn a_busy_program_is_only_slow_until_windows_calls_it_hung() {
        let timeout = WIN32_ERROR(1460);
        assert_eq!(trouble_of(timeout, true, false), MenuTrouble::Slow);
        assert_eq!(trouble_of(timeout, true, true), MenuTrouble::Hung);
        assert_eq!(trouble_of(timeout, false, false), MenuTrouble::Gone);
        assert_eq!(trouble_of(ERROR_ACCESS_DENIED, true, false), MenuTrouble::Refused);
    }

    #[test]
    fn a_submenu_opens_only_while_its_entry_says_what_it_said() {
        struct One;
        impl Menus for One {
            fn count(&self, _: isize) -> Option<usize> {
                Some(1)
            }

            fn entry(&self, _: isize, place: usize) -> Option<MenuEntry> {
                (place == 0).then(|| MenuEntry { words: "&Edit".to_owned(), submenu: Some(4), disabled: true, ..MenuEntry::default() })
            }
        }
        assert_eq!(submenu_saying(&One, 1, 0, "&Edit"), Some(4), "dimmed or not: it was open to the person");
        assert_eq!(way_down(&One, 1, 0, "&Edit"), None, "nothing under a dimmed one is chosen");
        assert_eq!(submenu_saying(&One, 1, 0, "&View"), None);
        assert_eq!(submenu_saying(&One, 1, 1, "&Edit"), None);
    }

    #[test]
    fn the_way_to_a_choice_is_the_one_seen_not_another_in_its_place() {
        struct Swapped;
        impl Menus for Swapped {
            fn count(&self, _: isize) -> Option<usize> {
                Some(2)
            }

            fn entry(&self, _: isize, place: usize) -> Option<MenuEntry> {
                let words = ["&Right", "&Left"][place].to_owned();
                Some(MenuEntry { words, submenu: Some(4 + place as isize), ..MenuEntry::default() })
            }
        }
        assert_eq!(way_down(&Swapped, 1, 0, "&Right"), Some(4));
        assert_eq!(way_down(&Swapped, 1, 0, "&Left"), None);
    }

    #[test]
    fn a_window_that_is_gone_starts_no_use() {
        assert!(MenuSession::new(ForeignWindow::for_test(0, 1)).is_none());
    }
}
