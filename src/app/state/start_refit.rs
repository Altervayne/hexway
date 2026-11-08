//! Where Start goes, for an open and again while it is open. An app in
//! exclusive fullscreen leaves that mode as Start takes the focus from it,
//! and a display change follows when the app ran another mode than the
//! desktop's. Begun soon after such an open, that change places Start again
//! for the screen as it is now, its query, page and focus kept, rather than
//! hiding it; any other display change still hides Start.

// -- Std Imports --
use std::time::Duration;

// -- Crate Imports --
use super::AppState;
use super::start_frame::StartFrame;
use super::start_lifecycle::{StartSource, physical_size};
use super::start_scale::start_width_on_bar;
use crate::config::DockEdge;
use crate::error::Error;
use crate::platform::WindowHandle;
use crate::ui::{StartPlacement, StartSeam};

/// How long after Start opens over an app in exclusive fullscreen a display
/// change that begins still counts as that app leaving exclusive mode.
pub(super) const EXCLUSIVE_LEAVE_WINDOW: Duration = Duration::from_secs(3);

/// Whether the display change beginning now keeps Start open: it begins
/// within `EXCLUSIVE_LEAVE_WINDOW` of Start's open (`since_open`) while Start
/// shows `over_exclusive`, or a change earlier in the same burst (`settling`)
/// did (`kept`).
pub(super) fn settle_keeps_start(over_exclusive: bool, since_open: Option<Duration>, settling: bool, kept: bool) -> bool {
    let fresh = over_exclusive && since_open.is_some_and(|since| since <= EXCLUSIVE_LEAVE_WINDOW);
    fresh || (settling && kept)
}

/// Where Start goes: its frame, its seam and the edge it sits flush on at a
/// bar's Start button, and that bar with its edge.
pub(super) struct StartSpot {
    pub(super) frame: StartFrame,
    pub(super) seam: Option<StartSeam>,
    pub(super) flush_edge: Option<DockEdge>,
    pub(super) opened_from: Option<WindowHandle>,
    pub(super) edge: Option<DockEdge>,
}

impl AppState {
    /// Where Start goes from `source`: at a bar's Start button, or centred on
    /// the hotkey's screen without one. `None` when that bar or screen is gone.
    pub(super) fn start_frame_for(&self, source: Option<StartSource>) -> Option<StartSpot> {
        match source {
            Some(StartSource::Bar { window, anchor }) => {
                let bar = self.bars.iter().find(|bar| bar.handle == window)?;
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
                let flush_edge = anchor.seam_center.map(|_| edge);
                Some(StartSpot { frame, seam, flush_edge, opened_from: Some(window), edge: Some(edge) })
            }
            _ => {
                let monitor = self.hotkey_monitor()?;
                let frame = StartFrame::centred(monitor.work_area, monitor.dpi, self.start.main_rows);
                Some(StartSpot { frame, seam: None, flush_edge: None, opened_from: None, edge: None })
            }
        }
    }

    /// Place Start again where the displays now put it: at the Start button
    /// of the bar it opened from, or centred where the hotkey opens it when it
    /// opened from none, then draw it there with no entry. It hides when that
    /// button or screen is gone, or the draw fails.
    pub(super) fn refit_start(&mut self) {
        if !self.start.visible || self.start.closing || self.render_device_lost {
            return;
        }
        let source = match self.start.opened_from {
            Some(window) => {
                let anchor = self.bars.iter().find(|bar| bar.handle == window).and_then(|bar| bar.bar.start_button_anchor());
                // Placed elsewhere, Start would still mark that bar's button as its own.
                let Some(anchor) = anchor else {
                    return self.hide_start_now();
                };
                Some(StartSource::Bar { window, anchor })
            }
            None => None,
        };
        let Some(StartSpot { frame, seam, flush_edge, .. }) = self.start_frame_for(source) else {
            return self.hide_start_now();
        };
        self.start.start.place_again(StartPlacement { size: frame.size(), seam, flush_edge });
        let StartFrame { placement, shadow, dpi, .. } = frame;
        let instance = &mut self.start;
        // Start's scale before the move: any resize the move reports takes it.
        instance.dpi = dpi;
        instance.handle.move_to(placement);
        instance.shadow_panel = frame.panel_in_shadow();
        instance.shadow_handle.place_beneath(instance.handle, shadow);
        let resized = instance
            .surface
            .resize(physical_size(placement), dpi)
            .and_then(|()| instance.shadow_surface.resize(physical_size(shadow), dpi));
        let (palette, style) = (self.settings.palette, self.settings.effective.look.start_style);
        let drawn = resized
            .map_err(Error::from)
            .and_then(|()| self.start.draw_shadow(&self.render_device, &palette, style))
            .and_then(|()| self.start.draw(&self.render_device, &palette, self.motion_scale));
        if let Err(error) = drawn {
            self.note_render_failure("Start draw failed", &error);
            self.hide_start_now();
        }
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::super::settings_effects::{StartFate, display_cause, start_fate};
    use super::settle_keeps_start;
    use std::time::Duration;

    fn after(seconds: f64) -> Option<Duration> {
        Some(Duration::from_secs_f64(seconds))
    }

    #[test]
    fn a_display_change_keeps_start_only_over_exclusive_fullscreen_and_soon_after_it_opened() {
        assert!(settle_keeps_start(true, after(0.0), false, false), "at once");
        assert!(settle_keeps_start(true, after(3.0), false, false), "at the window's end");
        assert!(!settle_keeps_start(true, after(3.1), false, false), "past it");
        assert!(!settle_keeps_start(false, after(0.5), false, false), "Start opened over no exclusive app");
        assert!(!settle_keeps_start(true, None, false, false), "Start never opened");
    }

    #[test]
    fn a_further_change_in_the_burst_keeps_start_and_a_later_burst_decides_again() {
        assert!(settle_keeps_start(true, after(4.5), true, true), "a second change in the burst");
        assert!(settle_keeps_start(true, after(1.0), true, false), "in a burst begun before Start opened");
        assert!(!settle_keeps_start(true, after(4.5), true, false), "a burst that did not keep it");
        assert!(!settle_keeps_start(true, after(6.0), false, true), "a later change ends it");
    }

    #[test]
    fn start_is_placed_again_for_a_change_inside_the_window_and_hidden_for_one_outside() {
        let fate = |seconds| {
            let keeps = settle_keeps_start(true, after(seconds), false, false);
            start_fate(display_cause(true, keeps), false, false, false)
        };
        assert_eq!(fate(0.0), StartFate::Refit);
        assert_eq!(fate(3.0), StartFate::Refit);
        assert_eq!(fate(3.1), StartFate::Hide);
    }
}
