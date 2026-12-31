//! The run chip's menu: a right click on the chip while a run is under way
//! opens it on the window list surface, off the chip on its side away from
//! the bar, the chip held meanwhile. Stop, then Edit routine..., while the
//! run goes; Retry, Skip, Stop, then Edit routine..., on a pause, the editor
//! then opening on the paused step. It follows the run: its rows change when
//! the run pauses or goes on, and it closes when the run ends. The chip never
//! takes the focus, so the pointer opens the menu; once open, it takes the
//! keys as any menu does. A press on the chip closes it, as a press on a bar
//! closes the bar's menus.

// -- Crate Imports --
use super::super::AppState;
use super::super::chip_place::chip_plate;
use super::super::settings_lifecycle::SettingsOpening;
use crate::app::windows::menu_capture::MenuCapture;
use crate::locale::TextKey;
use crate::platform::{MouseButton, MouseEvent, ScreenRectangle, WindowHandle};
use crate::render::DpiScale;
use crate::ui::settings_copy::{RETRY_BUTTON, SKIP_BUTTON, STOP_BUTTON};
use crate::ui::{
    FlyoutKind, FlyoutRow, MenuAction, RecordOpen, RecordRequest, RunChip, RunChipAction,
    WindowButtonHit, WindowFlyout,
};

/// What the chip's menu opens for: no button on the bar, so every button
/// still answers as itself while it is open.
const RUN_CHIP_MENU_KEY: u64 = 0x5255_4E43_4849_504D;
const RUN_CHIP_MENU_HIT: WindowButtonHit = WindowButtonHit::Slot(RUN_CHIP_MENU_KEY);

/// The tiles' edit row's words; Start keeps its own menu's keys to itself.
const EDIT_ROUTINE: TextKey = TextKey::new("start.menu.edit_routine");

/// Whether the surface, `visible` or not and opened for `opened_for`, is the
/// chip's menu: the one state the chip's held frame follows.
fn chip_menu_shows(visible: bool, opened_for: Option<WindowButtonHit>) -> bool {
    visible && opened_for == Some(RUN_CHIP_MENU_HIT)
}

/// The menu's rows for a run that is `paused` or going on: each row's
/// action, its words (the pause notice's own buttons'), and whether a line
/// parts it from the row above.
fn chip_menu_entries(paused: bool) -> Vec<(MenuAction, TextKey, bool)> {
    let mut entries = Vec::new();
    if paused {
        entries.push((MenuAction::AnswerRun(RunChipAction::Retry), RETRY_BUTTON, false));
        entries.push((MenuAction::AnswerRun(RunChipAction::Skip), SKIP_BUTTON, false));
    }
    entries.push((MenuAction::AnswerRun(RunChipAction::Stop), STOP_BUTTON, false));
    entries.push((MenuAction::EditRunRoutine, EDIT_ROUTINE, true));
    entries
}

impl AppState {
    /// The menu's rows for the run under way; `None` without one.
    fn chip_menu_rows(&self) -> Option<Vec<FlyoutRow>> {
        let catalog = self.catalog();
        let run = self.runs.runner.editor_run(catalog).filter(|run| run.running)?;
        let rows = chip_menu_entries(run.paused.is_some())
            .into_iter()
            .map(|(action, label, separated)| FlyoutRow::Action {
                action,
                label: catalog.text(label).to_owned(),
                note: None,
                separated,
                confirm: None,
                access: None,
            })
            .collect();
        Some(rows)
    }

    /// Whether the open surface is the chip's menu.
    pub(super) fn chip_menu_open(&self) -> bool {
        chip_menu_shows(self.flyout.visible, self.flyout.opened_for.map(|(_, hit)| hit))
    }

    /// The chip's plate on screen, when `hit` is the chip's menu's and the
    /// chip shows: what the menu opens off. `scale` is the chip's bar's.
    pub(in crate::app::state) fn chip_menu_anchor(&self, hit: WindowButtonHit, scale: DpiScale) -> Option<ScreenRectangle> {
        let chip = self.runs.chip.bounds().filter(|_| hit == RUN_CHIP_MENU_HIT)?;
        Some(chip_plate(chip, scale.logical_to_physical(RunChip::PLATE_MARGIN)))
    }

    /// A press or release on the chip: any press closes its open menu, a
    /// right press any open surface, as on a bar; a right press and release
    /// both on the plate open the menu. Returns whether the event was the
    /// right button's.
    pub(super) fn on_chip_menu_button(&mut self, event: MouseEvent) -> bool {
        let (button, position, pressed) = match event {
            MouseEvent::Pressed { button, position, .. } => (button, position, true),
            MouseEvent::Released { button, position, .. } => (button, position, false),
            _ => return false,
        };
        if pressed && (button == MouseButton::Right || self.chip_menu_open()) {
            self.close_flyout(true);
        }
        if button != MouseButton::Right {
            return false;
        }
        let chip = &self.runs.chip;
        let on_plate = chip.chip.on_plate(chip.surface.to_bar_local(position));
        if pressed {
            self.runs.chip.menu_press = on_plate;
        } else if std::mem::take(&mut self.runs.chip.menu_press) && on_plate {
            self.open_run_chip_menu();
        }
        true
    }

    /// Open the chip's menu, while a run is under way.
    fn open_run_chip_menu(&mut self) {
        let (Some(rows), Some(bar)) = (self.chip_menu_rows(), self.chip_home()) else {
            return;
        };
        let style = self.settings.effective.look.start_style;
        let flyout = WindowFlyout::new(FlyoutKind::BarMenu, rows, style, None, self.catalog());
        self.flyout.captured = MenuCapture::default();
        self.flyout.anchor = None;
        let return_to = self.windows.model.active().map(|entry| entry.window());
        self.open_flyout(bar, RUN_CHIP_MENU_HIT, flyout, return_to);
    }

    /// The chip's menu follows the run: new rows when the run pauses or
    /// goes on, closed once it ends.
    pub(super) fn follow_run_in_chip_menu(&mut self) {
        if !self.chip_menu_open() {
            return;
        }
        let Some(rows) = self.chip_menu_rows() else {
            self.close_flyout(true);
            return;
        };
        let Some(flyout) = self.flyout.flyout.as_mut() else {
            return;
        };
        if flyout.rows() != rows.as_slice() {
            flyout.set_rows(rows);
            self.place_and_draw_flyout();
        }
    }

    /// The chip wears its held frame exactly while the surface is its menu:
    /// asked after every draw of the surface and on its close, so a surface
    /// that takes the menu's place lets the chip go too.
    pub(in crate::app::state) fn sync_run_chip_hold(&mut self) {
        let held = self.chip_menu_open();
        if self.runs.chip.chip.set_held(held) {
            self.redraw_run_chip();
        }
    }

    /// Run a choice from the chip's menu, opened on `bar`. Returns whether it
    /// was one.
    pub(in crate::app::state) fn run_chip_menu_choice(&mut self, choice: MenuAction, bar: WindowHandle) -> bool {
        match choice {
            MenuAction::AnswerRun(action) => {
                self.close_flyout(true);
                self.answer_run(action);
            }
            MenuAction::EditRunRoutine => {
                let run = self.runs.runner.editor_run(self.catalog());
                self.close_flyout(true);
                if let Some(run) = run {
                    let request = RecordRequest {
                        step: run.paused.is_some().then_some(run.at),
                        ..RecordRequest::of(RecordOpen::Record(run.routine))
                    };
                    self.open_record_window(request, SettingsOpening::FromBar(bar));
                }
            }
            _ => return false,
        }
        true
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{
        EDIT_ROUTINE, RETRY_BUTTON, RUN_CHIP_MENU_HIT, SKIP_BUTTON, STOP_BUTTON, chip_menu_entries,
        chip_menu_shows,
    };
    use crate::locale::Catalog;
    use crate::ui::{MenuAction, RunChipAction, WindowButtonHit};

    #[test]
    fn a_running_routine_offers_stop_then_edit_past_a_line() {
        let entries = chip_menu_entries(false);
        assert_eq!(
            entries,
            [
                (MenuAction::AnswerRun(RunChipAction::Stop), STOP_BUTTON, false),
                (MenuAction::EditRunRoutine, EDIT_ROUTINE, true),
            ]
        );
    }

    #[test]
    fn a_pause_offers_retry_skip_and_stop_then_edit_past_a_line() {
        let entries = chip_menu_entries(true);
        assert_eq!(
            entries,
            [
                (MenuAction::AnswerRun(RunChipAction::Retry), RETRY_BUTTON, false),
                (MenuAction::AnswerRun(RunChipAction::Skip), SKIP_BUTTON, false),
                (MenuAction::AnswerRun(RunChipAction::Stop), STOP_BUTTON, false),
                (MenuAction::EditRunRoutine, EDIT_ROUTINE, true),
            ]
        );
    }

    #[test]
    fn the_chip_is_held_only_while_the_surface_is_its_menu() {
        assert!(chip_menu_shows(true, Some(RUN_CHIP_MENU_HIT)));
        assert!(
            !chip_menu_shows(true, Some(WindowButtonHit::Slot(7))),
            "a picker took the menu's place without a close"
        );
        assert!(!chip_menu_shows(true, Some(WindowButtonHit::Overflow)), "the overflow list did");
        assert!(!chip_menu_shows(false, Some(RUN_CHIP_MENU_HIT)), "the menu closed");
        assert!(!chip_menu_shows(false, None));
    }

    #[test]
    fn the_menu_says_what_the_chip_and_the_tiles_say() {
        let english = Catalog::english();
        let words: Vec<&str> = chip_menu_entries(true).iter().map(|(_, key, _)| english.text(*key)).collect();
        assert_eq!(words, ["Retry", "Skip", "Stop", "Edit routine..."]);
    }
}
