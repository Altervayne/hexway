//! Opening Start. An open places Start while it is still hidden,
//! activates it first so keys typed from now on land in it, checks the system
//! granted the foreground (an unfocused Start could not hear Esc, so it hides
//! again at once), then draws its first frame and reveals it in that same
//! commit. Opened while it leaves, Start turns back from where its exit is,
//! taking clicks and keys again at once.

// -- Crate Imports --
use super::AppState;
use super::start_frame::StartFrame;
use super::start_scale::start_width_on_bar;
use super::surface_exit::{ReopenPlan, SurfaceId, reopen_plan};
use crate::config::DockEdge;
use crate::platform::{PhysicalSize, ScreenRectangle, WindowHandle, double_click_time, forget_hotkey_chord};
use crate::render::{LogicalPoint, Presence};
use crate::ui::motion::PANEL;
use crate::ui::{StartAnchor, StartPlacement, StartSeam};

/// What opened Start.
pub(super) enum StartSource {
    /// A bar's Start button, and where it asked Start to open from.
    Bar {
        window: WindowHandle,
        anchor: StartAnchor,
    },
    Hotkey,
    /// The Windows key's Win+T chord: Start opens on its Windows section.
    WinTaskbar,
}

impl AppState {
    /// Open Start, or reopen it where it is during its close fade.
    pub(super) fn open_start(&mut self, source: StartSource) {
        if self.render_device_lost || self.runs.dialog_open.get() {
            return;
        }
        self.end_screen_tool_for_start();
        self.click_check_saw_start();
        self.drop_hover_card();
        if !self.start.visible {
            self.start.return_to = self.return_window(self.press_active_now().previous);
        }
        // Only one of Start, the window list surface and a status panel is
        // open; Start takes the foreground at once, so none gives it back.
        self.close_status_flyout(false);
        // No preview stays up over Start, however Start opens.
        self.cancel_preview_wait();
        if self.preview_showing().is_some() {
            self.close_flyout(false);
        }
        // Keys reach Start through the hotkey's held modifiers only when the
        // hotkey opened it.
        if !matches!(source, StartSource::Hotkey) {
            forget_hotkey_chord();
        }
        let windows_view = matches!(source, StartSource::WinTaskbar);
        let source = match source {
            StartSource::Hotkey | StartSource::WinTaskbar => self.hotkey_source(),
            bar => Some(bar),
        };
        // Over a fullscreen app the bars rejoin the topmost band now, so they
        // sit beneath Start's shadow, not above it.
        self.follow_fullscreen_for_hexway();
        if let Some(StartSource::Bar { window, .. }) = source {
            self.show_bar_for_start(window);
        }
        let (frame, seam, flush_edge, opened_from, edge) = match source {
            Some(StartSource::Bar { window, anchor }) => {
                let Some(bar) = self.bars.iter().find(|bar| bar.handle == window) else {
                    self.follow_fullscreen();
                    return;
                };
                let (dpi, edge) = (bar.dpi, bar.spec.edge);
                let work_area = window.monitor_work_area().unwrap_or(bar.monitor_bounds);
                let bar_bounds = window.screen_bounds();
                let rows = self.start.main_rows;
                // Start drawn smaller than its bar is shorter on it, which moves
                // where a centred bar centres it.
                let anchor = start_width_on_bar(work_area, dpi, rows)
                    .and_then(|width| bar.bar.start_button_anchor_for(width))
                    .unwrap_or(anchor);
                let frame = StartFrame::anchored(anchor.rect, bar_bounds, (dpi, edge), work_area, rows);
                let seam = anchor.seam_center.map(|center| StartSeam {
                    edge,
                    center: frame.seam_center(center, bar_bounds, (dpi, edge)),
                });
                let flush = anchor.seam_center.map(|_| edge);
                (
                    frame,
                    seam,
                    flush,
                    Some(window),
                    Some(edge),
                )
            }
            _ => {
                let Some(monitor) = self.hotkey_monitor() else {
                    self.follow_fullscreen();
                    return;
                };
                let frame = StartFrame::centred(monitor.work_area, monitor.dpi, self.start.main_rows);
                (frame, None, None, None, None)
            }
        };
        // Opened again while leaving: it turns back from where it is, live at once.
        let reopening = self.start.closing;
        if reopening {
            match reopen_plan(SurfaceId::Start, SurfaceId::Start) {
                ReopenPlan::Reverse => self.cancel_exit(SurfaceId::Start, true),
                ReopenPlan::FinishThenOpen => self.finish_exit(SurfaceId::Start),
            }
        }
        if let Some(previous) = self.start.opened_from.take() {
            self.mark_start_open_on(previous, false);
        }
        self.drain_work_results();
        self.refresh_stale_app_list();
        self.reconcile_windows();

        let content = self.start_content();
        let open_tabs = self.screens.state.open_tabs.entries.clone();
        let instance = &mut self.start;
        if !instance.visible || reopening {
            instance.start.prepare_open(
                content,
                StartPlacement {
                    size: frame.size(),
                    seam,
                    flush_edge,
                },
            );
            instance.start.set_open_tabs(open_tabs);
            if windows_view {
                instance.start.show_windows_view();
            }
        }
        instance
            .start
            .set_motion(self.motion_scale, self.caret_blink, double_click_time());
        instance
            .start
            .set_history(self.start_history.can_undo(), self.start_history.can_redo());
        instance.closing = false;

        // Place both windows while still hidden.
        let StartFrame {
            placement,
            shadow,
            dpi,
            ..
        } = frame;
        // Start's scale before the move: any resize the move reports takes it.
        instance.dpi = dpi;
        instance.handle.move_to(placement);
        instance.shadow_panel = frame.panel_in_shadow();
        let resized = instance
            .surface
            .resize(physical_size(placement), dpi)
            .and_then(|()| instance.shadow_surface.resize(physical_size(shadow), dpi));
        self.show_start_badges();
        if let Err(error) = resized {
            self.note_render_failure("Start surface resize failed", &error);
            self.hide_start_now();
            self.follow_fullscreen();
            return;
        }

        // Activate first: from here, typed keys queue for Start.
        let instance = &mut self.start;
        instance.window.show_activated();
        instance.handle.take_keyboard_focus();
        if !instance.handle.is_foreground() {
            self.hide_start_now();
            self.follow_fullscreen();
            eprintln!("hexway: Windows did not let Start take the foreground, so it stays closed");
            // Start never opens without the keyboard (WK-3): say so where the
            // press that asked for it can be seen.
            self.say_taskbar_line(crate::ui::settings_copy::WIN_KEY_NO_KEYBOARD, None);
            return;
        }
        instance.shadow_window.show();
        instance
            .shadow_handle
            .place_beneath(instance.handle, shadow);

        // The shadow's frame commits while still invisible; the reveal of both
        // lands with Start's first frame, in one commit.
        let style = self.settings.effective.look.start_style;
        let palette = self.settings.palette;
        let motion = self.motion_scale;
        let offset = slide_offset(edge);
        let revealed = self
            .start
            .draw_shadow(&self.render_device, &palette, style)
            .and_then(|()| {
                let instance = &mut self.start;
                let presence = Presence::ShowFrom {
                    offset,
                    timing: PANEL.enter,
                };
                instance.shadow_surface.set_presence(presence, motion)?;
                instance.surface.set_presence(presence, motion)?;
                Ok(())
            })
            .and_then(|()| self.start.draw(&self.render_device, &palette, motion));
        if let Err(error) = revealed {
            self.note_render_failure("Start draw failed", &error);
            self.hide_start_now();
            self.follow_fullscreen();
            return;
        }
        self.start.visible = true;
        self.start.opened_from = opened_from;
        self.start.opened_at = Some(std::time::Instant::now());
        if let Some(window) = opened_from {
            self.mark_start_open_on(window, true);
        }
        self.probe_start_paths();
        self.request_program_names(false);
        self.check_account();
        // Whether the person presents may have changed since the lists came.
        self.hand_jump_lists_to_start();
        self.request_wanted_icons();
        // No button shows as active while Start is in front.
        self.refresh_window_lists();
    }
}

fn physical_size(rectangle: ScreenRectangle) -> PhysicalSize {
    PhysicalSize {
        width: rectangle.width().max(1) as u32,
        height: rectangle.height().max(1) as u32,
    }
}

/// Where Start slides in from: the bar's side, or from below.
pub(super) fn slide_offset(edge: Option<DockEdge>) -> LogicalPoint {
    toward_bar(edge, PANEL.enter_distance())
}

/// `distance` DIPs toward the bar on `edge`, or down without one.
pub(super) fn toward_bar(edge: Option<DockEdge>, distance: f32) -> LogicalPoint {
    match edge {
        Some(DockEdge::Top) => LogicalPoint { x: 0.0, y: -distance },
        Some(DockEdge::Left) => LogicalPoint { x: -distance, y: 0.0 },
        Some(DockEdge::Right) => LogicalPoint { x: distance, y: 0.0 },
        _ => LogicalPoint { x: 0.0, y: distance },
    }
}
