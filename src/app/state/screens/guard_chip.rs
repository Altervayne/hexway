//! The keep or revert chip by the bar a change on trial affects, and the
//! countdown in the settings window: both say the seconds left, and both
//! keep or revert. The chip never takes the focus, and follows its screen's
//! bar when that bar is built again.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::{main_or_first, notice_part};
use super::super::run_chip::chip_pointer_event;
use super::notice_window::NoticeWindow;
use crate::platform::{MouseEvent, WindowHandle};
use crate::ui::settings_copy as copy;
use crate::ui::{NoticeButton, NoticeChip};

impl AppState {
    /// Say the countdown in the settings window and on the chip.
    pub(super) fn show_guard(&mut self) {
        let Some(guard) = self.screens.guard.as_ref() else {
            return;
        };
        let seconds = guard.seconds_left;
        let label = guard.label.clone();
        if let Some(instance) = self.settings_app.instance.as_mut() {
            instance.view.set_guard(Some((label, seconds)));
            instance.handle.invalidate_all();
        }
        let catalog = self.catalog();
        let line = catalog.fill(copy::GUARD_CHIP, [&seconds.to_string()]);
        let style = self.settings.effective.look.bar_style;
        // By the bar of the screen the change concerns, else the main bar,
        // else any bar: a countdown always has its chip. Of two bars on a
        // screen it is the top one.
        let Some(bar_index) = guard
            .device
            .as_ref()
            .and_then(|device| {
                self.bars
                    .iter()
                    .position(|item| item.monitor_device_name.eq_ignore_ascii_case(device))
            })
            .or_else(|| main_or_first(&self.bars))
            .map(|index| notice_part(&self.bars, index))
        else {
            return;
        };
        let guard = self.screens.guard.as_mut().expect("checked above");
        let bar = &self.bars[bar_index];
        if guard
            .chip
            .as_ref()
            .is_some_and(|chip| chip.bar != bar.handle)
        {
            guard.chip = None;
        }
        let drawn = match guard.chip.as_mut() {
            Some(chip) => {
                chip.chip.set_line(line);
                chip.place_and_draw(&self.render_device, &self.settings.palette, bar)
            }
            None => {
                let button = |key, accent| NoticeButton {
                    label: catalog.text(key).to_owned(),
                    accent,
                };
                let chip = NoticeChip::new(
                    line,
                    vec![
                        button(copy::GUARD_KEEP, true),
                        button(copy::GUARD_REVERT, false),
                    ],
                    style,
                );
                NoticeWindow::new(&self.render_device, chip, bar, self.motion_scale).and_then(|mut chip| {
                    chip.place_and_draw(&self.render_device, &self.settings.palette, bar)?;
                    guard.chip = Some(chip);
                    Ok(())
                })
            }
        };
        if let Err(error) = drawn {
            self.note_render_failure("keep or revert chip failed", &error);
        }
    }

    /// A pointer event on the keep or revert chip, if `window` is it.
    /// Returns whether it was.
    pub(super) fn on_guard_chip_mouse(&mut self, window: WindowHandle, event: MouseEvent) -> bool {
        let Some(chip) = self
            .screens
            .guard
            .as_mut()
            .and_then(|guard| guard.chip.as_mut())
            .filter(|chip| chip.handle == window)
        else {
            return false;
        };
        let Some(event) = chip_pointer_event(&chip.surface, event) else {
            return true;
        };
        match chip.chip.on_pointer(event) {
            (_, Some(0)) => self.keep_guarded(),
            (_, Some(_)) => self.revert_guarded(),
            (true, None) => self.show_guard(),
            (false, None) => {}
        }
        true
    }

    /// Draw the keep or revert chip again, if `window` is it. Returns whether
    /// it was.
    pub(super) fn redraw_guard_chip(&mut self, window: WindowHandle) -> bool {
        let is_chip = self
            .screens
            .guard
            .as_ref()
            .and_then(|guard| guard.chip.as_ref())
            .is_some_and(|chip| chip.handle == window);
        if is_chip {
            self.show_guard();
        }
        is_chip
    }
}
