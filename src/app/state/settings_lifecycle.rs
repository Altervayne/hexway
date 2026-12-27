//! Opening and closing the settings window, and drawing it and the editor
//! window. A window opens centred on the screen the request came from, at
//! that screen's scale, created there so no move sends it a scale change it
//! would miss; its first frame draws before it shows, and it asks for the
//! foreground the request gave Hexway. Opened again, the settings window
//! comes forward, restored when minimized. Size and show changes made inside
//! a handler lose their own `WM_SIZE`, so the client size is read back after
//! each. Opening says what reading the Start layout moved, if anything.
//! Closing drops it, after applying any typing. A module's own program
//! opens no settings window. The window itself is built in `settings_panes`.

// -- Crate Imports --
use super::AppState;
use super::settings_surface::PICTURE_TIMER;
use super::settings_window::Pane;
use super::start_close::StartClose;
use crate::config::resolve_start_layout;
use crate::platform::{
    CaptionButton, CaptionHitMap, ScreenRectangle, SystemCommand, WindowHandle,
};
use crate::render::{DpiScale, LogicalRect};
use crate::ui::{SettingsOutcome, layout_notice_words};

/// Where a request to open the settings came from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsOpening {
    /// A built-in action, another launch of Hexway, or Start: the screen of
    /// the window in front, or of Start while it shows.
    Requested,
    /// A bar's menu: that bar's screen.
    FromBar(WindowHandle),
    /// Start or a window of Hexway's: its screen.
    FromWindow(WindowHandle),
}

impl AppState {
    /// Open the settings window, or bring it forward when it is open. Every
    /// way to the settings comes here; a module's own program opens none,
    /// as it never saves Hexway's file.
    pub(super) fn open_settings(&mut self, opening: SettingsOpening) {
        if self.role.is_module() {
            return;
        }
        let opening = self.asked_from(opening);
        self.close_start(StartClose::HandOver);
        self.drop_hover_card();
        if let Some(instance) = &self.settings_app.instance {
            bring_forward(instance.handle);
            return;
        }
        let Some(instance) = self.create_pane(opening, None) else {
            return;
        };
        self.settings_app.instance = Some(instance);
        self.settings_app.acting = Pane::Settings;
        // The microphone's row takes a fresh read when it lands.
        self.look_at_sound();
        self.read_start_with_windows();
        let start = self.settings.session.store().start();
        let notice = resolve_start_layout(start, &self.settings.effective.launcher.entries).notice;
        self.start.layout_notice = notice;
        if let Some(words) = layout_notice_words(&notice) {
            self.announce_in_settings(words, None);
        }
        self.show_pane(Pane::Settings);
        self.follow_history_space_page();
        self.follow_board_page();
    }

    /// Draw `pane`'s new window, show it in front, and give it its button.
    pub(super) fn show_pane(&mut self, pane: Pane) {
        self.draw_pane(pane);
        if let Some(instance) = self.settings_app.pane(pane) {
            instance.handle.show_normal();
            instance.handle.request_foreground();
        }
        self.sync_pane(pane);
        self.refresh_window_lists();
    }

    /// Close the settings window: apply what a field holds, stop recording a
    /// shortcut, and drop the window.
    pub(super) fn close_settings(&mut self) {
        // Dropping the Open dialog's owner would strand the dialog.
        if self.dialog_owned_by(Pane::Settings) || self.settings_app.instance.is_none() {
            return;
        }
        self.leave_settings_window();
        if let Some(instance) = &self.settings_app.instance {
            instance.handle.place_system_caret(None);
            self.render_device.drop_images(&instance.view.picture_keys());
        }
        self.settings_app.instance = None;
        self.follow_history_space_page();
        self.follow_board_page();
        self.takeover.keys_refused = None;
        self.refresh_window_lists();
    }

    /// What leaving the settings window does: Get started finished, what a
    /// field holds applied, a shortcut being recorded stopped.
    pub(super) fn leave_settings_window(&mut self) {
        self.finish_get_started();
        self.settings_app.acting = Pane::Settings;
        let typed = self.settings_app.instance.as_mut().and_then(|instance| instance.view.apply_typing());
        if let Some(outcome) = typed {
            self.act_on_settings_outcome(outcome);
        }
        self.stop_shortcut_capture();
    }

    /// Follow the settings window's client size and scale as it reports them
    /// now, then hand the caption's places to the hit test and draw.
    pub(super) fn sync_settings_window(&mut self) {
        self.sync_pane(Pane::Settings);
    }

    /// Follow `pane`'s client size and scale, then draw.
    pub(super) fn sync_pane(&mut self, pane: Pane) {
        let Some(instance) = self.settings_app.pane_mut(pane) else {
            return;
        };
        let resized = instance.sync_size();
        instance.follow_own_icon(&self.render_device);
        if let Err(error) = resized {
            self.note_render_failure("settings resize failed", &error);
        }
        self.draw_pane(pane);
    }

    /// Draw `pane` now, then hand the caption's places to the hit test, laid
    /// out by that frame.
    pub(super) fn draw_pane(&mut self, pane: Pane) {
        if self.render_device_lost {
            return;
        }
        let (motion, blink) = (self.motion_scale, self.caret_blink);
        let Some(instance) = self.settings_app.pane_mut(pane) else {
            return;
        };
        let maximized = instance.handle.is_maximized();
        let active = instance.handle.is_foreground();
        instance.view.set_window_state(active, maximized);
        instance.view.set_motion(motion, blink, crate::platform::double_click_time());
        let drawn = instance.draw(&self.render_device, &self.settings.palette, motion);
        if let Err(error) = drawn {
            self.note_render_failure("settings draw failed", &error);
            return;
        }
        if let Some(wait) = instance.view.picture_frame(std::time::Instant::now()) {
            let _ = instance.handle.start_interval_timer(PICTURE_TIMER, wait);
        }
        let scale = DpiScale::from_dots_per_inch(instance.dpi);
        let layout = instance.view.caption_layout();
        let physical = |rect: LogicalRect| ScreenRectangle {
            left: scale.logical_to_physical(rect.left),
            top: scale.logical_to_physical(rect.top),
            right: scale.logical_to_physical(rect.right),
            bottom: scale.logical_to_physical(rect.bottom),
        };
        let [minimize, maximize, close] = layout.buttons;
        instance.handle.set_caption_hit_map(CaptionHitMap {
            caption_bottom: scale.logical_to_physical(layout.height),
            // A window of a fixed size has no top band that sizes it.
            resize_band: if instance.view.is_colour_history() || instance.view.is_update_window() { 0 } else { scale.logical_to_physical(4.0) },
            buttons: vec![
                (CaptionButton::Minimize, physical(minimize)),
                (CaptionButton::Maximize, physical(maximize)),
                (CaptionButton::Close, physical(close)),
            ],
            controls: layout.controls.into_iter().map(physical).collect(),
        });
        let pictures = instance.view.wanted_pictures();
        self.request_icons(pictures);
        self.place_system_caret();
        // Each frame says whether the window is in front: its tip follows.
        if matches!(pane, Pane::Converter | Pane::ModulesHistory) { self.follow_converter_tip(); }
        if pane == Pane::ModulesHistory { self.follow_modules_history(); self.show_history_toast(); }
    }

    /// A settings or editor window gained or lost the foreground: a shortcut
    /// being recorded in one that lost it ends, the Print Screen switch
    /// and Windows' option are read again, and the history window that came
    /// forward reads the history again.
    pub(super) fn on_settings_activation_changed(&mut self) {
        self.modules_history_activated();
        for pane in Pane::ALL {
            let Some(instance) = self.settings_app.pane_mut(pane) else {
                continue;
            };
            if !instance.handle.is_foreground() && instance.view.capturing() {
                let outcome = instance.view.end_capture();
                self.settings_app.acting = pane;
                self.act_on_settings_outcome(outcome);
            }
            self.draw_pane(pane);
        }
        self.follow_snap_editors_front();
        self.refresh_window_lists();
        self.sync_print_screen_key();
    }

    /// The acting window's outcome when it is open, for a closure that works
    /// on its view.
    pub(super) fn with_settings_view(
        &mut self,
        act: impl FnOnce(&mut crate::ui::SettingsView) -> SettingsOutcome,
    ) {
        let Some(instance) = self.settings_app.acting_mut() else {
            return;
        };
        let outcome = act(&mut instance.view);
        self.act_on_settings_outcome(outcome);
        if matches!(self.settings_app.acting, Pane::Converter | Pane::ModulesHistory) { self.follow_converter_tip(); }
        self.follow_start_with_windows_page();
        self.follow_history_space_page();
        self.follow_board_page();
    }
}

/// Bring a window forward, restored when minimized.
pub(super) fn bring_forward(handle: WindowHandle) {
    handle.request_foreground();
    if handle.is_minimized() {
        handle.post_system_command(SystemCommand::Restore);
    }
}
