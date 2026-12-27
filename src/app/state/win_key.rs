//! The Windows key chords the hook took, on the UI thread: keeping the hook
//! in step with the takeover, the switches and the exclusion list; a solo tap
//! toggling Start with the keyboard; Win+number driving the main bar's buttons
//! as Windows' own taskbar does; Win+T opening Start's Windows section; Win+B
//! the tray's keyboard panel; Win+X the Quick Link menu, while a bar shows a
//! Start button; Win+V Hexboard, while its switch is on; and the keyboard handed back when Explorer's hidden taskbar
//! took it (WK-6).

// -- Crate Imports --
use super::AppState;
use super::bar_parts::{main_or_first, part_showing};
use super::own_window_keys::own_window;
use super::start_close::StartClose;
use super::start_lifecycle::StartSource;
use crate::app::windows::request_follow::ArrangeAct;
use crate::app::windows::win_number::{WinNumberAct, WinNumberInput, win_number_plan};
use crate::config::{BarLineup, BarModule, ShellWinKeys, WinKeyOwner};
use crate::platform::{
    WinChord, WinChordMods, WinKeyConfig, WinKeyMaskChord, hidden_taskbar_front, longest_repeat_wait, set_win_key_config,
    start_win_key_hook, take_pressed_win_chords,
};
use crate::ui::settings_copy as copy;

impl AppState {
    /// The switches as they stand on this PC: `state.ini`'s keys for this
    /// installation, unless `config.ini` locks one off.
    pub(in crate::app::state) fn effective_win_keys(&self) -> ShellWinKeys {
        let chosen = self.chosen_win_keys();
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
        // A module's own program hooks no key.
        if self.role.is_module() {
            return;
        }
        let keys = self.effective_win_keys();
        let shortcuts = keys.shortcuts == WinKeyOwner::Hexway;
        let config = WinKeyConfig {
            open_start: keys.win_key == WinKeyOwner::Hexway,
            shortcuts,
            quick_link: quick_link_gate(shortcuts, self.bars.iter().map(|bar| &bar.spec.lineup)),
            clipboard: shortcuts && self.board_wants_win_v(),
            repeat_wait: longest_repeat_wait(),
            exclusions: self.settings.effective.keys.win_key_exclusions.clone(),
        };
        if !self.takeover.phase.holds() || !config.takes_anything() {
            self.win_key = None;
            return;
        }
        if let Some((hook, _)) = &self.win_key {
            set_win_key_config(hook, config);
            return;
        }
        let mask = match WinKeyMaskChord::register(self.host.handle()) {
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
            Some(hook) => self.win_key = Some((hook, mask)),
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
                WinChord::QuickLink => self.toggle_quick_link_by_keyboard(),
                WinChord::ClipboardHistory => self.toggle_board(),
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

    /// Win+number: the main bar's `number`th window button in visual order.
    pub(super) fn on_win_number(&mut self, number: u8, mods: WinChordMods) {
        self.close_start(StartClose::GiveBack);
        let Some((bar, slots)) = self.main_bar_slots() else {
            return;
        };
        let Some(slot) = slots.iter().filter(|slot| own_window(slot.key).is_none()).nth(usize::from(number) - 1) else {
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
        let now = std::time::Instant::now();
        let just_launched = self.windows.starting.just_launched(slot.key, now, crate::platform::double_click_time());
        let plan = win_number_plan(
            &slot.windows,
            just_launched,
            press,
            WinNumberInput { shift: mods.shift, control: mods.control, alt: mods.alt },
            front,
            recent,
        );
        let (slot, plain) = (slot.clone(), !mods.shift && !mods.control && !mods.alt);
        match plan {
            WinNumberAct::Nothing => {}
            WinNumberAct::Menu => self.open_window_menu(bar, slot.key, press.previous),
            WinNumberAct::LaunchNew { .. } if plain && self.fallback_starting(slot.key) => {}
            WinNumberAct::LaunchNew { elevated } => {
                self.close_flyout(false);
                self.launch_slot(&slot, elevated, mods.shift);
            }
            WinNumberAct::Activate(bits) => self.activate_checked(bar, &slot, bits, plain),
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
        let bar = &self.bars[part_showing(&self.bars, main_or_first(&self.bars)?, BarModule::Windows)];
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
            self.check_keyboard_back();
        }
    }
}

/// Whether Win+X opens the Quick Link menu: Hexway takes the shortcuts and a
/// bar of `lineups` shows a Start button.
fn quick_link_gate<'a>(shortcuts: bool, mut lineups: impl Iterator<Item = &'a BarLineup>) -> bool {
    shortcuts && lineups.any(|lineup| lineup.contains(BarModule::StartButton))
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::quick_link_gate;
    use crate::config::{BarLineup, BarModule, BarModules};

    #[test]
    fn win_x_is_hexways_only_with_the_shortcuts_and_a_start_button_shown() {
        let start = BarLineup::home(BarModules::of(&[BarModule::StartButton, BarModule::Clock]));
        let clock = BarLineup::home(BarModules::of(&[BarModule::Clock]));
        assert!(quick_link_gate(true, [&clock, &start].into_iter()), "a Start button on some bar");
        assert!(!quick_link_gate(true, [&clock, &clock].into_iter()), "no Start button on any bar");
        assert!(!quick_link_gate(true, std::iter::empty()));
        assert!(!quick_link_gate(false, [&start].into_iter()), "the shortcuts Windows'");
    }
}
