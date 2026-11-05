//! Opening and closing the settings window, and drawing it and the editor
//! window. A window opens centred on the screen the request came from, at
//! that screen's scale, created there so no move sends it a scale change it
//! would miss; its first frame draws before it shows, and it asks for the
//! foreground the request gave Hexway. Opened again, the settings window
//! comes forward, restored when minimized. Size and show changes made inside
//! a handler lose their own `WM_SIZE`, so the client size is read back after
//! each. Opening says what reading the Start layout moved, if anything.
//! Closing drops it, after applying any typing.

// -- Crate Imports --
use super::AppState;
use super::settings_instance::SettingsInstance;
use super::settings_windows::centred_client;
use super::settings_window::Pane;
use super::start_close::StartClose;
use crate::config::{BarStyle, resolve_start_layout};
use crate::platform::{
    CaptionButton, CaptionHitMap, ScreenRectangle, SystemCommand, WindowHandle,
};
use crate::render::{DpiScale, LogicalRect};
use crate::ui::{RecordRequest, SettingsOutcome, layout_notice_words};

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
    /// Open the settings window, or bring it forward when it is open.
    pub(super) fn open_settings(&mut self, opening: SettingsOpening) {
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
        let start = self.settings.session.store().start();
        let notice = resolve_start_layout(start, &self.settings.effective.launcher.entries).notice;
        self.start.layout_notice = notice;
        if let Some(words) = layout_notice_words(&notice) {
            self.announce_in_settings(words, None);
        }
        self.show_pane(Pane::Settings);
    }

    /// A window built from the settings window's parts, hidden, on the
    /// screen `opening` names: the editor window holding what `record`
    /// names, or the settings window.
    pub(super) fn create_pane(
        &mut self,
        opening: SettingsOpening,
        record: Option<(RecordRequest, bool)>,
    ) -> Option<SettingsInstance> {
        let monitor = self.settings_monitor(opening)?;
        let size = match record {
            Some(_) => crate::ui::RECORD_SIZE,
            None => crate::ui::SETTINGS_SIZE,
        };
        let client = centred_client(&monitor, size);
        let model = self.settings_model();
        let style = self.settings.effective.look.start_style;
        let made = SettingsInstance::new(&self.render_device, (client, monitor.dpi), (model, style), self.catalog(), record);
        let mut instance = match made {
            Ok(instance) => instance,
            Err(error) => {
                eprintln!("hexway: the settings window could not open: {error}");
                return None;
            }
        };
        self.frame_pane(&mut instance);
        Some(instance)
    }

    /// Give a new window its frame's look and its own icon.
    pub(super) fn frame_pane(&self, instance: &mut SettingsInstance) {
        let style = self.settings.effective.look.start_style;
        let border = self.settings.palette.stroke_subtle;
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
        instance.handle.set_frame_look(
            (channel(border.red) << 16) | (channel(border.green) << 8) | channel(border.blue),
            style == BarStyle::Premium,
        );
        instance.follow_own_icon(&self.render_device);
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
        }
        self.settings_app.instance = None;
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

    /// Draw the settings window now.
    pub(super) fn draw_settings_now(&mut self) {
        self.draw_pane(Pane::Settings);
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
            // The colour history window has no top band that sizes it.
            resize_band: if instance.view.is_colour_history() { 0 } else { scale.logical_to_physical(4.0) },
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
        if pane == Pane::Converter { self.follow_converter_tip(); }
    }

    /// A settings or editor window gained or lost the foreground: a shortcut
    /// being recorded in one that lost it ends, and the Print Screen switch
    /// and Windows' option are read again.
    pub(super) fn on_settings_activation_changed(&mut self) {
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
        if self.settings_app.acting == Pane::Converter { self.follow_converter_tip(); }
    }
}

/// Bring a window forward, restored when minimized.
pub(super) fn bring_forward(handle: WindowHandle) {
    handle.request_foreground();
    if handle.is_minimized() {
        handle.post_system_command(SystemCommand::Restore);
    }
}
