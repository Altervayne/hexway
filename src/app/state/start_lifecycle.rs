//! Opening Start. An open places Start while it is still hidden,
//! activates it first so keys typed from now on land in it, checks the system
//! granted the foreground (an unfocused Start could not hear Esc, so it hides
//! again at once), then draws its first frame and reveals it in that same
//! commit.

// -- Crate Imports --
use super::AppState;
use super::start_frame::StartFrame;
use super::timers::START_CLOSE_TIMER;
use crate::config::DockEdge;
use crate::platform::{
    PhysicalSize, ScreenRectangle, WindowHandle, active_monitor, forget_hotkey_chord,
};
use crate::render::{DpiScale, Easing, LogicalPoint, Presence, Timing};
use crate::ui::{StartAnchor, StartPlacement, StartSeam};

/// The open motion.
const OPEN_TIMING: Timing = Timing::new(200, Easing::Decelerate);
/// How far Start slides in from the bar's side.
const OPEN_SLIDE: f32 = 8.0;

/// What opened Start.
pub(super) enum StartSource {
    /// A bar's Start button, and where it asked Start to open from.
    Bar {
        window: WindowHandle,
        anchor: StartAnchor,
    },
    Hotkey,
}

impl AppState {
    /// Open Start, or reopen it where it is during its close fade.
    pub(super) fn open_start(&mut self, source: StartSource) {
        if self.render_device_lost || self.runs.dialog_open.get() {
            return;
        }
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
        let source = match source {
            StartSource::Hotkey => self.hotkey_source(),
            bar => Some(bar),
        };
        let (frame, seam, flush_edge, opened_from, device_name, edge) = match source {
            Some(StartSource::Bar { window, anchor }) => {
                let Some(bar) = self.bars.iter().find(|bar| bar.handle == window) else {
                    return;
                };
                let (dpi, edge) = (bar.dpi, bar.spec.edge);
                let work_area = window.monitor_work_area().unwrap_or(bar.monitor_bounds);
                let bar_bounds = window.screen_bounds();
                let frame = StartFrame::anchored(anchor.rect, bar_bounds, dpi, edge, work_area);
                let seam = anchor.seam_center.map(|center| StartSeam {
                    edge,
                    center: seam_center_on_start(center, bar_bounds, frame.placement, dpi, edge),
                });
                let flush = anchor.seam_center.map(|_| edge);
                (
                    frame,
                    seam,
                    flush,
                    Some(window),
                    Some(bar.monitor_device_name.clone()),
                    Some(edge),
                )
            }
            _ => {
                let Some(monitor) = active_monitor() else {
                    return;
                };
                let frame = StartFrame::centred(monitor.work_area, monitor.dpi);
                (frame, None, None, None, Some(monitor.device_name), None)
            }
        };
        self.host.handle().stop_timer(START_CLOSE_TIMER);
        if let Some(previous) = self.start.opened_from.take() {
            self.mark_start_open_on(previous, false);
        }
        self.drain_work_results();
        self.refresh_stale_app_list();
        self.reconcile_windows();

        let content = self.start_content(device_name.as_deref());
        let instance = &mut self.start;
        if !instance.visible || instance.closing {
            instance.start.prepare_open(
                content,
                StartPlacement {
                    size: frame.size(),
                    seam,
                    flush_edge,
                },
            );
        }
        instance
            .start
            .set_motion(self.motion_scale, self.caret_blink);
        instance
            .start
            .set_history(self.start_history.can_undo(), self.start_history.can_redo());
        instance.closing = false;

        // Place both windows while still hidden.
        let StartFrame {
            placement,
            shadow,
            dpi,
        } = frame;
        instance.handle.move_to(placement);
        instance.shadow_panel = frame.panel_in_shadow();
        let resized = instance
            .surface
            .resize(physical_size(placement), dpi)
            .and_then(|()| instance.shadow_surface.resize(physical_size(shadow), dpi));
        instance.dpi = dpi;
        if let Err(error) = resized {
            self.note_render_failure("Start surface resize failed", &error);
            self.hide_start_now();
            return;
        }

        // Activate first: from here, typed keys queue for Start.
        let instance = &mut self.start;
        instance.window.show_activated();
        instance.handle.take_keyboard_focus();
        if !instance.handle.is_foreground() {
            self.hide_start_now();
            eprintln!("hexway: Windows did not let Start take the foreground, so it stays closed");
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
                    timing: OPEN_TIMING,
                };
                instance.shadow_surface.set_presence(presence, motion)?;
                instance.surface.set_presence(presence, motion)?;
                Ok(())
            })
            .and_then(|()| self.start.draw(&self.render_device, &palette, motion));
        if let Err(error) = revealed {
            self.note_render_failure("Start draw failed", &error);
            self.hide_start_now();
            return;
        }
        self.start.visible = true;
        self.start.opened_from = opened_from;
        if let Some(window) = opened_from {
            self.mark_start_open_on(window, true);
        }
        let paths = self.start.start.tile_paths();
        self.request_probe(paths);
        self.request_wanted_icons();
        // No button shows as active while Start is in front.
        self.refresh_window_lists();
    }

    /// Where the hotkey opens Start: at the Start button of the bar on the
    /// screen the person works on, or centred when that screen has no bar.
    fn hotkey_source(&self) -> Option<StartSource> {
        let monitor = active_monitor()?;
        let bar = self.bars.iter().find(|bar| {
            bar.monitor_device_name
                .eq_ignore_ascii_case(&monitor.device_name)
        })?;
        let anchor = bar.bar.start_button_anchor()?;
        Some(StartSource::Bar {
            window: bar.handle,
            anchor,
        })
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
    match edge {
        Some(DockEdge::Top) => LogicalPoint {
            x: 0.0,
            y: -OPEN_SLIDE,
        },
        Some(DockEdge::Left) => LogicalPoint {
            x: -OPEN_SLIDE,
            y: 0.0,
        },
        Some(DockEdge::Right) => LogicalPoint {
            x: OPEN_SLIDE,
            y: 0.0,
        },
        _ => LogicalPoint {
            x: 0.0,
            y: OPEN_SLIDE,
        },
    }
}

/// Where along Start's bar-facing edge the mark's centre falls, in Start-local
/// DIPs: the bar-local centre taken to the screen, then into Start.
fn seam_center_on_start(
    center: LogicalPoint,
    bar_screen_bounds: ScreenRectangle,
    placement: ScreenRectangle,
    dpi: u32,
    edge: DockEdge,
) -> f32 {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let physical = if edge.is_horizontal() {
        bar_screen_bounds.left + scale.logical_to_physical(center.x) - placement.left
    } else {
        bar_screen_bounds.top + scale.logical_to_physical(center.y) - placement.top
    };
    scale.physical_to_logical(physical)
}
