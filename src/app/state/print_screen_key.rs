//! The Print Screen key, registered while Hexsnap's switch is on and
//! Windows' own option leaves the key free. Both are read again at every
//! sync: each time the settings are applied, a settings window gains or
//! loses the foreground, or the registry key that holds Windows' option
//! changes, which a watch follows while the switch is on. The key is not
//! part of the startup retries: another app holding it is said once and
//! tried again at the next sync. A press opens Hexsnap, as its hotkey does.

// -- Crate Imports --
use super::AppState;
use super::shortcut_registry::{LiveHotkeys, Refusal, SwitchHost, print_screen_entry, sync_switch};
use crate::config::{hexsnap_settings_paths, read_print_screen_switch};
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
    /// The watch on Windows' option, while the switch is on.
    watch: Option<PrintScreenWatch>,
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
}

impl AppState {
    /// Read the switch and Windows' option again, then register Print Screen
    /// while the switch asks for it and let it go otherwise. The file's
    /// faults are said at the first read only.
    pub(super) fn sync_print_screen_key(&mut self) {
        // A module's own program registers no hotkey.
        if self.role.is_module() {
            return;
        }
        let first = self.hives.print_screen.read.is_none();
        let switch = read_print_screen_switch(hexsnap_settings_paths().as_ref(), first);
        self.hives.print_screen.read = Some((switch, read_print_screen_owner()));
        self.refresh_snap_start(false);
        self.follow_print_screen_watch(switch);
        let entry = print_screen_entry(&self.shortcut_sources());
        sync_switch(&mut LiveHotkeys(self), entry);
    }

    /// Watch Windows' option while the switch is on, and stop otherwise.
    fn follow_print_screen_watch(&mut self, switch: bool) {
        if !switch {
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

    fn say_switch_refused(&mut self, error: &HotkeyError) {
        let line = format!("hexway: the Print Screen key could not be registered ({error})");
        self.0.say_print_screen_once(line);
    }

    fn say_held_by_windows(&mut self) {
        let line = "hexway: the Print Screen key is left to Windows, whose screen capture uses it".to_owned();
        self.0.say_print_screen_once(line);
    }
}
