//! The takeover's trial: its chip on the main bar, counting down on the
//! clock's tick with Keep and Bring it back, and running out into the
//! Windows taskbar.

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::{main_or_first, notice_part};
use super::super::run_chip::chip_pointer_event;
use super::super::screens::NoticeWindow;
use crate::app::takeover::{TakeoverPhase, TrialStep, WayBack};
use crate::platform::{MouseEvent, WindowHandle};
use crate::ui::settings_copy as copy;
use crate::ui::{NoticeButton, NoticeChip};

impl AppState {
    /// The clock ticked: the hold is checked, a give-back still due is
    /// looked at, and the trial counts down, or runs out.
    pub(in crate::app::state) fn tick_takeover(&mut self) {
        self.check_hold();
        self.finish_give_back();
        match self.takeover.phase.tick(self.takeover.clock()) {
            TrialStep::None => {}
            TrialStep::Countdown(_) => {
                self.show_takeover_chip();
                self.refresh_settings_window();
            }
            TrialStep::RanOut => {
                self.bring_taskbar_back(WayBack::TrialRanOut);
                self.refresh_settings_window();
            }
        }
    }

    /// Show the trial's line on the chip by the main bar, else any bar, by the
    /// top bar of a screen that has two.
    pub(super) fn show_takeover_chip(&mut self) {
        let TakeoverPhase::Trial { until, updated } = self.takeover.phase else {
            self.close_takeover_chip();
            return;
        };
        let seconds = until.saturating_sub(self.takeover.clock()).as_secs_f32().ceil() as u32;
        let catalog = self.catalog();
        let key = if updated { copy::REPLACE_UPDATE_TRIAL } else { copy::REPLACE_TRIAL };
        let line = catalog.fill(key, [&seconds.to_string()]);
        let Some(index) = main_or_first(&self.bars).map(|index| notice_part(&self.bars, index)) else {
            return;
        };
        let bar = &self.bars[index];
        if self.takeover.chip.as_ref().is_some_and(|chip| chip.bar != bar.handle) {
            self.takeover.chip = None;
        }
        let drawn = match self.takeover.chip.as_mut() {
            Some(chip) => {
                chip.chip.set_line(line);
                chip.place_and_draw(&self.render_device, &self.settings.palette, bar)
            }
            None => {
                let button = |key, accent| NoticeButton { label: catalog.text(key).to_owned(), accent };
                let buttons = vec![button(copy::KEEP_BUTTON, true), button(copy::BRING_BACK_BUTTON, false)];
                let chip = NoticeChip::new(line, buttons, self.settings.effective.look.bar_style);
                NoticeWindow::new(&self.render_device, chip, bar, self.motion_scale).and_then(|mut chip| {
                    chip.place_and_draw(&self.render_device, &self.settings.palette, bar)?;
                    self.takeover.chip = Some(chip);
                    Ok(())
                })
            }
        };
        if let Err(error) = drawn {
            self.note_render_failure("takeover chip failed", &error);
        }
    }

    pub(super) fn close_takeover_chip(&mut self) {
        let gone = self.takeover.chip.take();
        self.let_notice_go(gone);
    }

    /// A pointer event on the trial's chip, if `window` is it. Returns
    /// whether it was.
    pub(in crate::app::state) fn on_takeover_chip_mouse(&mut self, window: WindowHandle, event: MouseEvent) -> bool {
        let Some(chip) = self.takeover.chip.as_mut().filter(|chip| chip.handle == window) else {
            return false;
        };
        let Some(event) = chip_pointer_event(&chip.surface, event) else {
            return true;
        };
        match chip.chip.on_pointer(event) {
            (_, Some(0)) => self.act_on_taskbar_action(crate::ui::TaskbarAction::Keep),
            (_, Some(_)) => self.act_on_taskbar_action(crate::ui::TaskbarAction::BringBack),
            (true, None) => self.show_takeover_chip(),
            (false, None) => {}
        }
        true
    }

    /// Draw the trial's chip again, if `window` is it. Returns whether it was.
    pub(in crate::app::state) fn redraw_takeover_chip(&mut self, window: WindowHandle) -> bool {
        let is_chip = self.takeover.chip.as_ref().is_some_and(|chip| chip.handle == window);
        if is_chip {
            self.show_takeover_chip();
        }
        is_chip
    }
}
