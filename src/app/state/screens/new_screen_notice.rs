//! The notice a screen gets the first time Hexway gives it a bar of its own:
//! "Added a bar to this screen." with Settings and Close, on that bar, never
//! focused, for a few seconds. Once the person answers it, it never shows
//! again: the answer is written to `state.ini`, and nothing is written while
//! it is merely shown. Unanswered, it shows once per run.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::super::AppState;
use super::super::bar_parts::notice_part;
use super::super::run_chip::chip_pointer_event;
use super::super::settings_lifecycle::SettingsOpening;
use super::super::timers::NOTICE_TIMER;
use super::move_steps::MoveInput;
use super::notice_window::NoticeWindow;
use crate::config::NOTICE_NEW_SCREEN;
use crate::platform::{MouseEvent, WindowHandle};
use crate::ui::settings_copy as copy;
use crate::ui::{NoticeButton, NoticeChip};

/// How long the notice stays when nobody answers it.
const SHOWN_FOR: Duration = Duration::from_secs(8);

impl AppState {
    /// Say on the first bar Hexway gave a screen of its own, unasked, that it
    /// did, unless the person answered that before or it was said this run.
    pub(in crate::app::state) fn offer_new_screen_notice(&mut self) {
        if self.screens.new_screen_offered
            || self.screens.state.dismissed(NOTICE_NEW_SCREEN)
            || self.render_device_lost
        {
            return;
        }
        let new_bar = self.bars.iter().position(|bar| {
            let index = self.settings.screens.iter().position(|screen| {
                screen
                    .monitor
                    .device_name
                    .eq_ignore_ascii_case(&bar.monitor_device_name)
            });
            let effective = index.and_then(|index| self.settings.effective.screen_bars.get(index));
            let section = self
                .settings
                .config_file
                .screen_section(&bar.monitor_device_name);
            effective.is_some_and(|effective| {
                !effective.is_main && !effective.recorded && section.is_none()
            })
        });
        let Some(index) = new_bar.map(|index| notice_part(&self.bars, index)) else {
            return;
        };
        let catalog = self.catalog();
        let button = |key| NoticeButton {
            label: catalog.text(key).to_owned(),
            accent: false,
        };
        let chip = NoticeChip::new(
            catalog.text(copy::NEW_SCREEN_LINE).to_owned(),
            vec![button(copy::NOTICE_SETTINGS), button(copy::NOTICE_CLOSE)],
            self.settings.effective.look.bar_style,
        );
        let bar = &self.bars[index];
        let shown = NoticeWindow::new(&self.render_device, chip, bar, self.motion_scale).and_then(|mut notice| {
            notice.place_and_draw(&self.render_device, &self.settings.palette, bar)?;
            Ok(notice)
        });
        match shown {
            Ok(notice) => {
                self.screens.new_screen_offered = true;
                self.screens.new_screen_notice = Some(notice);
                let _ = self
                    .host
                    .handle()
                    .start_interval_timer(NOTICE_TIMER, SHOWN_FOR);
            }
            Err(error) => self.note_render_failure("new screen notice failed", &error),
        }
    }

    /// The notice has had its time: it goes, unanswered.
    pub(in crate::app::state) fn on_notice_timer(&mut self) {
        self.host.handle().stop_timer(NOTICE_TIMER);
        let gone = self.screens.new_screen_notice.take();
        self.let_notice_go(gone);
    }

    /// A pointer event on a notice's window, if `window` is one. Returns
    /// whether it was.
    pub(in crate::app::state) fn on_notice_mouse(
        &mut self,
        window: WindowHandle,
        event: MouseEvent,
    ) -> bool {
        if self.on_guard_chip_mouse(window, event)
            || self.on_move_bar_chip_mouse(window, event)
            || self.on_takeover_chip_mouse(window, event)
            || self.on_banner_mouse(window, event)
            || self.on_update_mouse(window, event)
        {
            return true;
        }
        let Some(notice) = self
            .screens
            .new_screen_notice
            .as_mut()
            .filter(|notice| notice.handle == window)
        else {
            return false;
        };
        let Some(event) = chip_pointer_event(&notice.surface, event) else {
            return true;
        };
        let (redraw, chosen) = notice.chip.on_pointer(event);
        match chosen {
            Some(answer) => {
                let screen = notice.bar;
                self.on_notice_timer();
                self.dismiss_notice(NOTICE_NEW_SCREEN.to_owned());
                if answer == 0 {
                    self.open_settings_on_screen(screen);
                }
            }
            None if redraw => {
                self.redraw_notice(window);
            }
            None => {}
        }
        true
    }

    /// Draw a notice again where it is, if `window` is one. Returns whether
    /// it was.
    pub(in crate::app::state) fn redraw_notice(&mut self, window: WindowHandle) -> bool {
        let redrawn = self.redraw_guard_chip(window) || self.redraw_move_bar_chip(window) || self.redraw_takeover_chip(window);
        if redrawn || self.redraw_update_window(window) {
            return true;
        }
        let Some(notice) = self
            .screens
            .new_screen_notice
            .as_mut()
            .filter(|notice| notice.handle == window)
        else {
            return false;
        };
        let Some(bar) = self.bars.iter().find(|bar| bar.handle == notice.bar) else {
            self.screens.new_screen_notice = None;
            return true;
        };
        if let Err(error) = notice.place_and_draw(&self.render_device, &self.settings.palette, bar) {
            self.note_render_failure("notice draw failed", &error);
        }
        true
    }

    /// A notice whose bar went goes with it.
    pub(in crate::app::state) fn follow_notice_bars(&mut self) {
        self.follow_pop_out_line();
        let moved_gone = self
            .screens
            .moving
            .as_ref()
            .is_some_and(|moving| !self.bars.iter().any(|bar| bar.handle == moving.bar));
        if moved_gone {
            self.step_moving_bar(MoveInput::BarGone);
        }
        let gone = self
            .screens
            .new_screen_notice
            .as_ref()
            .is_some_and(|notice| !self.bars.iter().any(|bar| bar.handle == notice.bar));
        if gone {
            self.on_notice_timer();
        }
    }

    /// The person answered `notice`: it is written as dismissed, so it never
    /// shows again.
    pub(in crate::app::state) fn dismiss_notice(&mut self, notice: String) {
        self.screens.state.dismiss(&notice);
        match (&self.workers.settings_writer, &self.screens.state_path) {
            (Some(writer), Some(path)) => writer.dismiss(path.clone(), notice),
            _ => eprintln!("hexway: state.ini is not saved; the notice may show again"),
        }
    }

    /// Open the settings window on the Screens page, the screen of `bar`
    /// selected.
    fn open_settings_on_screen(&mut self, bar: WindowHandle) {
        let device = self
            .bars
            .iter()
            .find(|instance| instance.handle == bar)
            .map(|instance| instance.monitor_device_name.clone());
        self.open_settings(SettingsOpening::Requested);
        if let (Some(instance), Some(device)) = (self.settings_app.instance.as_mut(), device) {
            instance.view.show_screen(&device);
            instance.handle.invalidate_all();
        }
    }
}
