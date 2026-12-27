//! Print Screen's switch, the one global shortcut a setting turns on rather
//! than binds: its key is Print Screen alone, which no chord can name, so it
//! never takes a chord's place in the clash order and keeps its own
//! registration. Without Hexsnap it is off, whatever its setting says.
//! Windows' own option is the truth: while it gives the key to
//! Windows' screen capture, Windows is never asked for it, and that is said.
//! A refusal is memory only and goes on a later success or once the key is
//! no longer asked for.

// -- Crate Imports --
use super::entries::{ShortcutSources, is_added};
use super::status::{Inactive, Refusal, ShortcutStatus, refusal_of};
use crate::platform::{HotkeyError, PrintScreenOwner};
use crate::shortcuts::GlobalShortcut;

/// Print Screen's switch as the sources stand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) struct SwitchEntry {
    /// Registration asks for the key.
    pub(in crate::app::state) live: bool,
    /// What holds the key back while the switch is on.
    pub(in crate::app::state) inactive: Option<Inactive>,
}

impl SwitchEntry {
    /// Whether Windows' option is followed: only while it decides who has
    /// the key.
    pub(in crate::app::state) fn is_watched(self) -> bool {
        self.live || self.inactive.is_some()
    }
}

/// Print Screen's switch: asked for while Hexsnap is added, it is on and
/// Windows' option leaves the key free.
pub(in crate::app::state) fn print_screen_entry(sources: &ShortcutSources) -> SwitchEntry {
    let on = sources.print_screen && is_added(GlobalShortcut::Snap, sources.modules);
    let held = sources.print_screen_owner == PrintScreenOwner::Windows;
    SwitchEntry {
        live: on && !held,
        inactive: (on && held).then_some(Inactive::HeldByWindows),
    }
}

/// Where the switch stands, given its refusal; `quiet` while the startup
/// tries still run.
#[cfg_attr(not(test), expect(dead_code, reason = "nothing shows a shortcut's status yet"))]
pub(in crate::app::state) fn switch_status(entry: SwitchEntry, refusal: Option<&Refusal>, quiet: bool) -> ShortcutStatus {
    if !entry.live {
        return entry.inactive.map_or(ShortcutStatus::Unbound, ShortcutStatus::Inactive);
    }
    match refusal {
        Some(_) if quiet => ShortcutStatus::Pending,
        Some(refusal) => ShortcutStatus::Refused(refusal.clone()),
        None => ShortcutStatus::Active,
    }
}

/// What the switch's sync runs on.
pub(in crate::app::state) trait SwitchHost {
    /// Whether the key is registered.
    fn switch_held(&self) -> bool;
    fn release_switch(&mut self);
    /// Ask Windows for the key, holding it on success.
    fn register_switch(&mut self) -> Result<(), HotkeyError>;
    fn switch_refusal(&mut self) -> &mut Option<Refusal>;
    /// Whether a refusal waits to be said, while the key's own quiet tries
    /// remain.
    fn switch_quiet(&self) -> bool;
    /// Say once that the key could not be registered, and why.
    fn say_switch_refused(&mut self, error: &HotkeyError);
    /// Say once that Windows holds the key.
    fn say_held_by_windows(&mut self);
}

/// Register Print Screen while `entry` asks for it, and let it go otherwise;
/// one held already stays.
pub(in crate::app::state) fn sync_switch(host: &mut impl SwitchHost, entry: SwitchEntry) {
    if !entry.live {
        host.release_switch();
        *host.switch_refusal() = None;
        if entry.inactive == Some(Inactive::HeldByWindows) {
            host.say_held_by_windows();
        }
        return;
    }
    if host.switch_held() {
        *host.switch_refusal() = None;
        return;
    }
    match host.register_switch() {
        Ok(()) => *host.switch_refusal() = None,
        Err(error) => {
            *host.switch_refusal() = Some(refusal_of(&error));
            if !host.switch_quiet() {
                host.say_switch_refused(&error);
            }
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{SwitchEntry, SwitchHost, switch_status, sync_switch};
    use crate::app::state::hotkey_sync::{RetryStep, retry_step};
    use std::time::Duration;
    use crate::app::state::shortcut_registry::status::{Inactive, Refusal, ShortcutStatus};
    use crate::platform::HotkeyError;

    /// A host whose Windows refuses the key while another app holds it, or
    /// with `failing`'s code, and grants it otherwise.
    #[derive(Debug, Default)]
    struct FakeHost {
        held: bool,
        refusal: Option<Refusal>,
        another_app: bool,
        failing: Option<u32>,
        quiet: bool,
        asked: usize,
        said: Vec<String>,
    }

    impl SwitchHost for FakeHost {
        fn switch_held(&self) -> bool {
            self.held
        }

        fn release_switch(&mut self) {
            self.held = false;
        }

        fn register_switch(&mut self) -> Result<(), HotkeyError> {
            self.asked += 1;
            if self.another_app {
                return Err(HotkeyError::TakenByAnotherApp);
            }
            if let Some(code) = self.failing {
                return Err(HotkeyError::RegistrationFailed(code));
            }
            self.held = true;
            Ok(())
        }

        fn switch_refusal(&mut self) -> &mut Option<Refusal> {
            &mut self.refusal
        }

        fn switch_quiet(&self) -> bool {
            self.quiet
        }

        fn say_switch_refused(&mut self, error: &HotkeyError) {
            self.said.push(error.to_string());
        }

        fn say_held_by_windows(&mut self) {
            self.said.push("Windows".to_owned());
        }
    }

    const LIVE: SwitchEntry = SwitchEntry { live: true, inactive: None };
    const OFF: SwitchEntry = SwitchEntry { live: false, inactive: None };
    const WINDOWS: SwitchEntry = SwitchEntry { live: false, inactive: Some(Inactive::HeldByWindows) };

    /// Run the key's own tries as the app does: a quiet sync, then one more
    /// after each wait `retry_step` names, the last one saying a refusal.
    fn tries(host: &mut FakeHost, mut free_at: impl FnMut(usize, &mut FakeHost)) -> Vec<RetryStep> {
        let mut steps = Vec::new();
        host.quiet = true;
        let mut done = 0;
        loop {
            free_at(done, host);
            sync_switch(host, LIVE);
            let step = retry_step(done, host.refusal.is_some());
            steps.push(step);
            match step {
                RetryStep::Again(_) => done += 1,
                RetryStep::Report => {
                    host.quiet = false;
                    sync_switch(host, LIVE);
                    return steps;
                }
                RetryStep::Done => return steps,
            }
        }
    }

    #[test]
    fn a_refused_key_is_tried_again_after_1_s_and_2_s_without_a_word_and_taken_when_it_frees() {
        let mut host = FakeHost { another_app: true, ..FakeHost::default() };
        let steps = tries(&mut host, |done, host| host.another_app = done < 2);
        assert_eq!(steps, [RetryStep::Again(Duration::from_secs(1)), RetryStep::Again(Duration::from_secs(2)), RetryStep::Done]);
        assert!(host.held && host.refusal.is_none() && host.said.is_empty(), "a closing Hexway let go in time: nothing said");
        assert_eq!(host.asked, 3);
    }

    #[test]
    fn a_key_that_stays_refused_is_said_once_after_the_last_quiet_try() {
        let mut host = FakeHost { another_app: true, ..FakeHost::default() };
        let steps = tries(&mut host, |_, _| {});
        assert_eq!(steps.last(), Some(&RetryStep::Report));
        assert_eq!(host.asked, 4, "three quiet tries and the one that says");
        assert_eq!(host.said.len(), 1, "said once: {:?}", host.said);
        assert!(!host.held && host.refusal.is_some());
    }

    #[test]
    fn the_key_is_registered_once_while_asked_for_and_let_go_when_turned_off() {
        let mut host = FakeHost::default();
        sync_switch(&mut host, LIVE);
        sync_switch(&mut host, LIVE);
        assert_eq!((host.held, host.asked), (true, 1), "one held already stays");
        assert_eq!(switch_status(LIVE, host.refusal.as_ref(), false), ShortcutStatus::Active);
        sync_switch(&mut host, OFF);
        assert!(!host.held);
        assert!(host.said.is_empty(), "nothing failed");
        assert_eq!(switch_status(OFF, None, false), ShortcutStatus::Unbound);
    }

    #[test]
    fn while_windows_holds_the_key_nothing_is_asked_and_that_is_said() {
        let mut host = FakeHost { held: true, ..FakeHost::default() };
        sync_switch(&mut host, WINDOWS);
        assert_eq!((host.held, host.asked), (false, 0), "a key held before is let go, and Windows is not asked");
        assert_eq!(host.said, ["Windows"]);
        assert_eq!(switch_status(WINDOWS, None, false), ShortcutStatus::Inactive(Inactive::HeldByWindows));
        sync_switch(&mut host, OFF);
        assert_eq!(host.said, ["Windows"], "an off switch says nothing");
    }

    #[test]
    fn a_key_another_app_holds_is_refused_until_a_later_try_succeeds_or_it_is_no_longer_asked_for() {
        let mut host = FakeHost { another_app: true, ..FakeHost::default() };
        sync_switch(&mut host, LIVE);
        assert_eq!(host.refusal, Some(Refusal::TakenByAnotherApp));
        assert_eq!(host.said, ["another app already uses it"]);
        assert_eq!(switch_status(LIVE, host.refusal.as_ref(), true), ShortcutStatus::Pending);
        assert_eq!(
            switch_status(LIVE, host.refusal.as_ref(), false),
            ShortcutStatus::Refused(Refusal::TakenByAnotherApp)
        );
        host.another_app = false;
        sync_switch(&mut host, LIVE);
        assert_eq!((host.held, host.refusal.clone()), (true, None), "registered, so no longer refused");
        host.another_app = true;
        sync_switch(&mut host, OFF);
        sync_switch(&mut host, LIVE);
        assert!(host.refusal.is_some());
        sync_switch(&mut host, WINDOWS);
        assert_eq!(host.refusal, None, "no longer asked for");
    }

    #[test]
    fn windows_other_refusals_keep_the_words_the_failure_line_says() {
        let mut host = FakeHost { failing: Some(0x5), ..FakeHost::default() };
        sync_switch(&mut host, LIVE);
        let words = HotkeyError::RegistrationFailed(0x5).to_string();
        assert_eq!(host.refusal, Some(Refusal::Os(words.clone())));
        assert_eq!(host.said, [words.as_str()]);
        assert_eq!(switch_status(LIVE, host.refusal.as_ref(), false), ShortcutStatus::Refused(Refusal::Os(words)));
    }
}
