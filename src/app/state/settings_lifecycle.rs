//! Opening and closing the settings window. It opens centred on the screen
//! the request came from, at that screen's scale, created there so no move
//! sends it a scale change it would miss; its first frame draws before it
//! shows, and it asks for the foreground the request gave Hexway. Opened
//! again, it comes forward, restored when minimized. Size and show changes
//! made inside a handler lose their own `WM_SIZE`, so the client size is
//! read back after each. Opening says what reading the Start layout moved,
//! if anything. Closing drops it, after applying any typing.

// -- Crate Imports --
use super::AppState;
use super::settings_instance::SettingsInstance;
use super::settings_placement::centred_client;
use crate::config::{BarStyle, resolve_start_layout};
use crate::platform::{
    CaptionButton, CaptionHitMap, Monitor, ScreenRectangle, SystemCommand, WindowHandle,
    active_monitor, enumerate_monitors,
};
use crate::render::{DpiScale, LogicalRect};
use crate::ui::{SettingsOutcome, layout_notice_words};

/// Where a request to open the settings came from.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum SettingsOpening {
    /// Start, a built-in action, or another launch of Hexway: the screen of
    /// the window in front.
    Requested,
    /// A bar's menu: that bar's screen.
    FromBar(WindowHandle),
}

impl AppState {
    /// Open the settings window, or bring it forward when it is open.
    pub(super) fn open_settings(&mut self, opening: SettingsOpening) {
        self.hide_start_now();
        self.drop_hover_card();
        if let Some(instance) = &self.settings_app.instance {
            let handle = instance.handle;
            handle.request_foreground();
            if handle.is_minimized() {
                handle.post_system_command(SystemCommand::Restore);
            }
            return;
        }
        let Some(monitor) = self.settings_monitor(opening) else {
            return;
        };
        let client = centred_client(&monitor);
        let model = self.settings_model();
        let style = self.settings.effective.look.start_style;
        let mut instance = match SettingsInstance::new(
            &self.render_device,
            client,
            monitor.dpi,
            (model, style),
            self.catalog(),
        ) {
            Ok(instance) => instance,
            Err(error) => {
                eprintln!("hexway: the settings window could not open: {error}");
                return;
            }
        };
        let border = self.settings.palette.stroke_subtle;
        let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u32;
        instance.handle.set_frame_look(
            (channel(border.red) << 16) | (channel(border.green) << 8) | channel(border.blue),
            style == BarStyle::Premium,
        );
        instance.follow_own_icon(&self.render_device, &self.settings.palette);
        self.settings_app.instance = Some(instance);
        let start = self.settings.session.store().start();
        let notice = resolve_start_layout(start, &self.settings.effective.launcher.entries).notice;
        self.start.layout_notice = notice;
        if let Some(words) = layout_notice_words(&notice) {
            self.announce_in_settings(words, None);
        }
        self.draw_settings_now();
        if let Some(instance) = &self.settings_app.instance {
            instance.handle.show_normal();
            instance.handle.request_foreground();
        }
        self.sync_settings_window();
        self.refresh_window_lists();
    }

    /// The screen the settings open on.
    fn settings_monitor(&self, opening: SettingsOpening) -> Option<Monitor> {
        if let SettingsOpening::FromBar(window) = opening {
            let device = self
                .bars
                .iter()
                .find(|bar| bar.handle == window)
                .map(|bar| bar.monitor_device_name.clone());
            let monitors = enumerate_monitors().unwrap_or_default();
            let found = monitors.into_iter().find(|monitor| {
                device
                    .as_deref()
                    .is_some_and(|name| name.eq_ignore_ascii_case(&monitor.device_name))
            });
            if found.is_some() {
                return found;
            }
        }
        active_monitor()
    }

    /// Close the settings window: apply what a field holds, stop recording a
    /// shortcut, and drop the window.
    pub(super) fn close_settings(&mut self) {
        // Dropping the Open dialog's owner would strand the dialog.
        if self.runs.dialog_open.get() {
            return;
        }
        if self.settings_app.instance.is_none() {
            return;
        }
        self.finish_get_started();
        let Some(instance) = self.settings_app.instance.as_mut() else {
            return;
        };
        let typed = instance.view.apply_typing();
        if let Some(outcome) = typed {
            self.act_on_settings_outcome(outcome);
        }
        self.stop_shortcut_capture();
        if let Some(instance) = &self.settings_app.instance {
            instance.handle.place_system_caret(None);
        }
        self.settings_app.instance = None;
        self.takeover.keys_refused = None;
        self.refresh_window_lists();
    }

    /// Follow the window's client size and scale as it reports them now, then
    /// hand the caption's places to the hit test and draw.
    pub(super) fn sync_settings_window(&mut self) {
        let Some(instance) = self.settings_app.instance.as_mut() else {
            return;
        };
        let resized = instance.sync_size();
        instance.follow_own_icon(&self.render_device, &self.settings.palette);
        if let Err(error) = resized {
            self.note_render_failure("settings resize failed", &error);
        }
        self.draw_settings_now();
    }

    /// Draw the settings window now, then hand the caption's places to the
    /// hit test, laid out by that frame.
    pub(super) fn draw_settings_now(&mut self) {
        if self.render_device_lost {
            return;
        }
        let Some(instance) = self.settings_app.instance.as_mut() else {
            return;
        };
        let maximized = instance.handle.is_maximized();
        let active = instance.handle.is_foreground();
        instance.view.set_window_state(active, maximized);
        instance
            .view
            .set_motion(self.motion_scale, self.caret_blink, crate::platform::double_click_time());
        let drawn = instance.draw(
            &self.render_device,
            &self.settings.palette,
            self.motion_scale,
        );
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
            resize_band: scale.logical_to_physical(4.0),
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
    }

    /// The settings window gained or lost the foreground.
    pub(super) fn on_settings_activation_changed(&mut self) {
        let Some(instance) = self.settings_app.instance.as_mut() else {
            return;
        };
        let active = instance.handle.is_foreground();
        if !active && instance.view.capturing() {
            let outcome = instance.view.end_capture();
            self.act_on_settings_outcome(outcome);
        }
        self.draw_settings_now();
        self.refresh_window_lists();
    }

    /// The settings window's outcome when it is open, for a closure that
    /// works on its view.
    pub(super) fn with_settings_view(
        &mut self,
        act: impl FnOnce(&mut crate::ui::SettingsView) -> SettingsOutcome,
    ) {
        let Some(instance) = self.settings_app.instance.as_mut() else {
            return;
        };
        let outcome = act(&mut instance.view);
        self.act_on_settings_outcome(outcome);
    }
}
