//! Move bar's chip by the bar that waits to be dragged: "Drag the bar to
//! any edge. Esc cancels." with Cancel, or, when another app holds Esc, a
//! line saying to use Cancel. It never takes the focus.

// -- Crate Imports --
use super::super::AppState;
use super::super::run_chip::chip_pointer_event;
use super::move_steps::MoveInput;
use super::notice_window::NoticeWindow;
use crate::platform::{MouseEvent, WindowHandle};
use crate::ui::settings_copy as copy;
use crate::ui::{NoticeButton, NoticeChip};

impl AppState {
    /// Show Move bar's chip by the bar at `index`; `escape` says whether
    /// Esc ends the move.
    pub(super) fn move_bar_chip(&mut self, index: usize, escape: bool) -> Option<NoticeWindow> {
        let catalog = self.catalog();
        let line = if escape {
            copy::MOVE_BAR_LINE
        } else {
            copy::MOVE_BAR_LINE_NO_ESCAPE
        };
        let chip = NoticeChip::new(
            catalog.text(line).to_owned(),
            vec![NoticeButton {
                label: catalog.text(copy::MOVE_BAR_CANCEL).to_owned(),
                accent: false,
            }],
            self.settings.effective.look.bar_style,
        );
        let instance = &self.bars[index];
        let shown = NoticeWindow::new(&self.render_device, chip, instance, self.motion_scale).and_then(|mut chip| {
            chip.place_and_draw(&self.render_device, &self.settings.palette, instance)?;
            Ok(chip)
        });
        match shown {
            Ok(chip) => Some(chip),
            Err(error) => {
                self.note_render_failure("move bar chip failed", &error);
                None
            }
        }
    }

    /// A pointer event on Move bar's chip, if `window` is it. Returns
    /// whether it was.
    pub(in crate::app::state) fn on_move_bar_chip_mouse(
        &mut self,
        window: WindowHandle,
        event: MouseEvent,
    ) -> bool {
        let Some(chip) = self
            .screens
            .moving
            .as_mut()
            .and_then(|moving| moving.chip.as_mut())
            .filter(|chip| chip.handle == window)
        else {
            return false;
        };
        let Some(event) = chip_pointer_event(&chip.surface, event) else {
            return true;
        };
        match chip.chip.on_pointer(event) {
            (_, Some(_)) => self.step_moving_bar(MoveInput::Cancel),
            (true, None) => {
                self.redraw_move_bar_chip(window);
            }
            (false, None) => {}
        }
        true
    }

    /// Draw Move bar's chip again, if `window` is it. Returns whether it was.
    pub(in crate::app::state) fn redraw_move_bar_chip(&mut self, window: WindowHandle) -> bool {
        let Some(moving) = self.screens.moving.as_mut() else {
            return false;
        };
        let Some(chip) = moving.chip.as_mut().filter(|chip| chip.handle == window) else {
            return false;
        };
        let Some(instance) = self
            .bars
            .iter()
            .find(|instance| instance.handle == moving.bar)
        else {
            return true;
        };
        if let Err(error) =
            chip.place_and_draw(&self.render_device, &self.settings.palette, instance)
        {
            self.note_render_failure("move bar chip draw failed", &error);
        }
        true
    }
}
