//! The Windows key chords the hook took, on the UI thread: keeping the hook
//! in step with the takeover, the switches and the exclusion list; a solo tap
//! toggling Start with the keyboard; Win+number driving the main bar's buttons
//! as Windows' own taskbar does; Win+T opening Start's Windows section; Win+B
//! the tray's keyboard panel; and the keyboard handed back when Explorer's
//! hidden taskbar took it (WK-6).

// -- Crate Imports --
use super::AppState;
use super::own_window_entry::SETTINGS_SLOT_KEY;
use super::start_lifecycle::StartSource;
use crate::app::windows::request_follow::ArrangeAct;
use crate::app::windows::win_number::{WinNumberAct, WinNumberInput, win_number_plan};
use crate::config::{ShellWinKeys, WinKeyOwner, save_shell_win_keys};
use crate::platform::{
    WinChord, WinChordMods, WinKeyConfig, hidden_taskbar_front, set_win_key_config,
    start_win_key_hook, take_pressed_win_chords,
};
use crate::ui::settings_copy as copy;

impl AppState {
    /// The switches as they stand on this PC: the choice in `state.ini`
    /// (bound to this installation) unless `config.ini` locks one off.
    pub(in crate::app::state) fn effective_win_keys(&self) -> ShellWinKeys {
        let chosen = self
            .screens
            .state
            .shell
            .win_keys_here(self.takeover.installation.as_deref());
        let locks = &self.settings.config_file.shell_lock;
        ShellWinKeys {
            win_key: if locks.win_key.is_some() { WinKeyOwner::Windows } else { chosen.win_key },
            shortcuts: if locks.shortcuts.is_some() {
                WinKeyOwner::Windows
            } else {
                chosen.shortcuts
            },
        }
    }

    /// Keep the Windows key hook in step: it runs only while Hexway holds the
    /// taskbar's place and a switch takes something, with the exclusion list
    /// the settings resolve to.
    pub(super) fn sync_win_key_hook(&mut self) {
        let keys = self.effective_win_keys();
        let config = WinKeyConfig {
            open_start: keys.win_key == WinKeyOwner::Hexway,
            shortcuts: keys.shortcuts == WinKeyOwner::Hexway,
            exclusions: self.settings.effective.keys.win_key_exclusions.clone(),
        };
        if !self.takeover.phase.holds() || !config.takes_anything() {
            self.win_key_hook = None;
            self.win_key_mask = None;
            return;
        }
        if let Some(hook) = &self.win_key_hook {
            set_win_key_config(hook, config);
            return;
        }
        let mask = match crate::platform::WinKeyMaskChord::register(self.host.handle()) {
            Ok(mask) => mask,
            Err(error) => {
                eprintln!(
                    "hexway: the Windows key hook's masking chord could not be registered \
                     ({error}); the Windows key stays Windows'"
                );
                return;
            }
        };
        match start_win_key_hook(config, self.host.handle().worker_poster()) {
            Some(hook) => {
                self.win_key_mask = Some(mask);
                self.win_key_hook = Some(hook);
            }
            None => {
                eprintln!("hexway: the Windows key hook could not start; the Windows key stays Windows'");
            }
        }
    }

    /// The hook took chords: act on each, oldest first. While the settings
    /// capture box listens, the keyboard is its own.
    pub(super) fn on_win_chords(&mut self) {
        for chord in take_pressed_win_chords() {
            if self.recording_shortcut() {
                continue;
            }
            match chord {
                WinChord::Start => self.on_start_hotkey(),
                WinChord::Number(number, mods) => self.on_win_number(number, mods),
                WinChord::Tray => self.open_tray_panel_by_keyboard(),
                WinChord::Taskbar => self.open_start_windows_view(),
            }
        }
    }

    /// Windows silently removed the hook and it was reinstalled (WK-12).
    pub(super) fn on_win_key_hook_back(&mut self) {
        self.say_taskbar_line(copy::WIN_KEY_HOOK_BACK, None);
    }

    /// Windows removed the hook a second time: the shortcuts stay off until
    /// the next start (WK-12).
    pub(super) fn on_win_key_hook_gone(&mut self) {
        self.say_taskbar_line(copy::WIN_KEY_HOOK_GONE, None);
    }

    /// The Keyboard page's switch asked for `keys`: written at once, while
    /// held; the flow's pending choice changes with it either way.
    pub(in crate::app::state) fn choose_win_keys(&mut self, keys: ShellWinKeys) {
        self.takeover.flow_win_keys = keys;
        let Some(path) = self.screens.state_path.as_deref() else {
            return;
        };
        let Some(installation) = self.takeover.installation.as_deref() else {
            return;
        };
        match save_shell_win_keys(path, installation, &keys) {
            Ok(()) => {
                self.screens.state.shell.win_keys = keys;
                self.sync_win_key_hook();
                self.refresh_settings_window();
            }
            Err(error) => {
                eprintln!("hexway: the Windows key choice could not be saved: {error}");
            }
        }
    }

    /// Win+number: the main bar's `number`th window button in visual order.
    pub(super) fn on_win_number(&mut self, number: u8, mods: WinChordMods) {
        if self.start.visible {
            self.close_start(false);
        }
        let Some((bar, slots)) = self.main_bar_slots() else {
            return;
        };
        let Some(slot) = slots.iter().filter(|slot| slot.key != SETTINGS_SLOT_KEY).nth(usize::from(number) - 1) else {
            return;
        };
        let press = self.press_active_now();
        let model = &self.windows.model;
        let front = slot
            .windows
            .iter()
            .copied()
            .find(|bits| press.foreground == Some(*bits));
        let recent = slot
            .windows
            .iter()
            .filter_map(|bits| model.entry(*bits))
            .max_by_key(|entry| entry.last_active)
            .map(|entry| entry.bits());
        let starting = self
            .windows
            .starting
            .iter()
            .any(|(key, _)| *key == slot.key);
        let plan = win_number_plan(
            &slot.windows,
            starting,
            press,
            WinNumberInput { shift: mods.shift, control: mods.control, alt: mods.alt },
            front,
            recent,
        );
        let slot = slot.clone();
        match plan {
            WinNumberAct::Nothing => {}
            WinNumberAct::Menu => self.open_window_menu(bar, slot.key, press.previous),
            WinNumberAct::LaunchNew => {
                self.close_flyout(false);
                self.launch_from_slot(&slot, false);
            }
            WinNumberAct::Activate(bits) => self.activate_window(bits, Some(slot.key)),
            WinNumberAct::Minimize(bits) => {
                self.close_flyout(false);
                self.windows.guard.arm(slot.key, std::time::Instant::now());
                if let Some(entry) = self.windows.model.entry(bits) {
                    let window = entry.window();
                    self.arrange(window, ArrangeAct::Minimize);
                }
            }
        }
    }

    /// The main bar's window slots, as the bar draws them: the one choke
    /// point Win+number and the bar share (WK-4).
    fn main_bar_slots(
        &self,
    ) -> Option<(
        crate::platform::WindowHandle,
        Vec<crate::app::windows::grouping::ListSlot>,
    )> {
        let bar = self
            .bars
            .iter()
            .find(|bar| bar.spec.is_main)
            .or_else(|| self.bars.first())?;
        let slots = self
            .windows
            .slots_by_bar
            .iter()
            .find(|(window, _)| *window == bar.handle)
            .map(|(_, slots)| slots.clone())?;
        Some((bar.handle, slots))
    }

    /// Win+T: Start opens on its Windows section, the first window selected.
    fn open_start_windows_view(&mut self) {
        if self.start.visible && !self.start.closing {
            self.start.start.show_windows_view();
            self.draw_start_now();
        } else {
            self.open_start(StartSource::WinTaskbar);
        }
    }

    /// WK-6: a Win+T or Win+B that reached Explorer's hidden taskbar leaves
    /// the keyboard there; give it back to the window that had it.
    pub(super) fn give_back_hidden_taskbar_focus(&mut self) {
        if !self.takeover.phase.holds()
            || self.effective_win_keys().shortcuts == WinKeyOwner::Hexway
            || !hidden_taskbar_front()
        {
            return;
        }
        if let Some(previous) = self.press_active_now().previous {
            self.activate_window(previous, None);
        }
    }
}
