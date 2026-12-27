//! The Print Screen key, registered while Hexsnap's switch is on and
//! Windows' own option leaves the key free. Both are read again at every
//! sync: each time the settings are applied, a settings window gains or
//! loses the foreground, or the registry key that holds Windows' option
//! changes, which a watch follows while the switch is on. Without Hexsnap the
//! key is neither asked for nor watched, and Windows' own tool has it. The key has
//! tries of its own, apart from the startup retries: a refusal (a closing
//! Hexway may still hold the key) is tried again 1 s and 2 s later without a
//! word, and said once if the last try fails too. A press opens Hexsnap, as
//! its hotkey does.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::AppState;
use super::hotkey_sync::{RetryStep, retry_step};
use super::timers::PRINT_SCREEN_RETRY_TIMER;
use super::shortcut_registry::{LiveHotkeys, Refusal, SwitchHost, print_screen_entry, sync_switch};
use crate::platform::{
    HotkeyError, PrintScreenHotkey, PrintScreenOwner, PrintScreenWatch, SystemEvent, read_print_screen_owner,
    take_print_screen_press,
};

/// What `AppState` keeps for the Print Screen key.
#[derive(Default)]
pub(super) struct PrintScreenKey {
    /// Hexsnap's switch and who Windows' option gives the key, as last read.
    read: Option<(bool, PrintScreenOwner)>,
    registration: Option<PrintScreenHotkey>,
    /// Why the key could not be registered at the last try.
    refusal: Option<Refusal>,
    /// The watch on Windows' option, while Hexsnap is added and the switch on.
    watch: Option<PrintScreenWatch>,
    /// How many quiet tries have run since the key was last asked for, and
    /// whether a refusal waits to be said until the last one.
    tries: usize,
    quiet: bool,
}

impl PrintScreenKey {
    /// Whether the switch is on: off until read.
    pub(super) fn switch(&self) -> bool {
        self.read.is_some_and(|(switch, _)| switch)
    }

    /// Who Windows' option gives the key: Windows until read.
    pub(super) fn owner(&self) -> PrintScreenOwner {
        self.read.map_or(PrintScreenOwner::Windows, |(_, owner)| owner)
    }

    /// Stop the watch on Windows' option, when one runs, without waiting.
    pub(super) fn signal_watch_stop(&mut self) {
        if let Some(watch) = &mut self.watch {
            watch.signal_stop();
        }
    }

    /// Wait for the watch until `deadline`.
    pub(super) fn finish_watch_by(&mut self, deadline: Instant) {
        if let Some(watch) = &mut self.watch {
            watch.finish_by(deadline);
        }
    }
}

impl AppState {
    /// Read the switch, from Hexsnap's file as its side holds it, and
    /// Windows' option again, then register Print Screen while the switch
    /// asks for it and let it go otherwise.
    pub(super) fn sync_print_screen_key(&mut self) {
        // A module's own program registers no hotkey.
        if self.role.is_module() {
            return;
        }
        // The key is asked for afresh: a refusal is tried again 1 s and 2 s
        // later without a word, and said if the last try fails too. These
        // tries never hold back the settings change.
        self.hives.print_screen.tries = 0;
        self.hives.print_screen.quiet = true;
        self.host.handle().stop_timer(PRINT_SCREEN_RETRY_TIMER);
        self.sync_print_screen_once();
        self.follow_print_screen_retry();
    }

    /// A quiet try is due.
    pub(super) fn on_print_screen_retry(&mut self) {
        self.host.handle().stop_timer(PRINT_SCREEN_RETRY_TIMER);
        self.hives.print_screen.tries += 1;
        self.sync_print_screen_once();
        self.follow_print_screen_retry();
    }

    /// Schedule the next quiet try, or say the refusal after the last.
    fn follow_print_screen_retry(&mut self) {
        let refused = self.hives.print_screen.refusal.is_some();
        match retry_step(self.hives.print_screen.tries, refused) {
            RetryStep::Again(delay) => {
                let _ = self.host.handle().start_interval_timer(PRINT_SCREEN_RETRY_TIMER, delay);
            }
            RetryStep::Done => self.hives.print_screen.quiet = false,
            RetryStep::Report => {
                self.hives.print_screen.quiet = false;
                self.sync_print_screen_once();
            }
        }
    }

    /// Read the switch and Windows' option, and register or let go once.
    fn sync_print_screen_once(&mut self) {
        let switch = self.live_hexsnap_settings().capture.print_screen;
        self.hives.print_screen.read = Some((switch, read_print_screen_owner()));
        self.refresh_snap_start();
        let entry = print_screen_entry(&self.shortcut_sources());
        self.follow_print_screen_watch(entry.is_watched());
        sync_switch(&mut LiveHotkeys(self), entry);
    }

    /// Watch Windows' option while it decides who has the key, and stop
    /// otherwise.
    fn follow_print_screen_watch(&mut self, watched: bool) {
        if !watched {
            self.hives.print_screen.watch = None;
            return;
        }
        if self.hives.print_screen.watch.is_some() {
            return;
        }
        let poster = self.host.handle().worker_poster();
        match PrintScreenWatch::spawn(move || {
            let _ = poster.post_signal(SystemEvent::PrintScreenOptionChanged);
        }) {
            Ok(watch) => self.hives.print_screen.watch = Some(watch),
            Err(error) => {
                let line = format!("hexway: Windows' Print Screen option cannot be followed ({error})");
                self.say_print_screen_once(line);
            }
        }
    }

    /// Print Screen was pressed while Hexway holds it: Hexsnap opens, or
    /// closes, as its hotkey does.
    pub(super) fn on_print_screen_key(&mut self) {
        if take_print_screen_press() {
            eprintln!("hexway: the Print Screen hotkey arrived, so Hexsnap is asked to open or close");
            self.toggle_snap();
        }
    }

    /// Say `line` once, at once: the startup tries do not wait for it.
    fn say_print_screen_once(&mut self, line: String) {
        if !self.hives.hotkey_failures.contains(&line) {
            eprintln!("{line}");
            self.hives.hotkey_failures.push(line);
        }
    }
}

impl SwitchHost for LiveHotkeys<'_> {
    fn switch_held(&self) -> bool {
        self.0.hives.print_screen.registration.is_some()
    }

    fn release_switch(&mut self) {
        self.0.hives.print_screen.registration = None;
    }

    fn register_switch(&mut self) -> Result<(), HotkeyError> {
        let registration = PrintScreenHotkey::register(self.0.host.handle())?;
        self.0.hives.print_screen.registration = Some(registration);
        Ok(())
    }

    fn switch_refusal(&mut self) -> &mut Option<Refusal> {
        &mut self.0.hives.print_screen.refusal
    }

    fn switch_quiet(&self) -> bool {
        self.0.hives.print_screen.quiet
    }

    fn say_switch_refused(&mut self, error: &HotkeyError) {
        let line = format!("hexway: the Print Screen key could not be registered ({error})");
        self.0.say_print_screen_once(line);
    }

    fn say_held_by_windows(&mut self) {
        let line = "hexway: the Print Screen key is left to Windows, whose screen capture uses it".to_owned();
        self.0.say_print_screen_once(line);
    }
}
