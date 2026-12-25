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
use super::bar_stand::clear_of_docks;
use super::start_frame::StartFrame;
use super::start_lifecycle::StartSource;
use super::start_scale::start_width_on_bar;
use crate::config::{AccountLayout, DockEdge, drawn_layout};
use crate::error::Error;
use crate::platform::WindowHandle;
use crate::ui::{StartPlacement, StartSeam, head_overhang};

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
/// bar's Start button, that bar with its edge, and the account layout drawn
/// there.
pub(super) struct StartSpot {
    pub(super) frame: StartFrame,
    pub(super) seam: Option<StartSeam>,
    pub(super) flush_edge: Option<DockEdge>,
    pub(super) opened_from: Option<WindowHandle>,
    pub(super) edge: Option<DockEdge>,
    pub(super) account_layout: AccountLayout,
}

impl AppState {
    /// How far the notch hangs over Start's top edge, at its chosen size, when
    /// the bar on `edge` allows the chosen layout one, else zero; a hotkey
    /// open has no bar, so no edge.
    fn notch_overhang(&self, edge: Option<DockEdge>) -> f32 {
        let account = &self.settings.effective.account;
        head_overhang(drawn_layout(account.layout, edge, true), account.notch_size)
    }

    /// The chosen account layout as the bar on `edge` and the room `frame`
    /// found allow it: the notch only where the frame kept its overhang.
    fn account_layout_in(&self, edge: Option<DockEdge>, frame: &StartFrame) -> AccountLayout {
        drawn_layout(self.settings.effective.account.layout, edge, frame.overhang > 0.0)
    }

    /// Where Start goes from `source`: at a bar's Start button, or centred on
    /// the hotkey's screen without one. `None` when that bar or screen is gone.
    pub(super) fn start_frame_for(&self, source: Option<StartSource>) -> Option<StartSpot> {
        match source {
            Some(StartSource::Bar { window, anchor }) => {
                let bar = self.bars.iter().find(|bar| bar.handle == window)?;
                let (dpi, edge) = (bar.dpi, bar.spec.edge);
                let work_area = bar.stand_among(&self.bars).work_area;
                let bar_bounds = window.screen_bounds();
                let rows = self.start.main_rows;
                // Start drawn smaller than its bar is shorter on it, which moves
                // where a centred bar centres it.
                let anchor = start_width_on_bar(work_area, dpi, rows)
                    .and_then(|width| bar.bar.start_button_anchor_for(width))
                    .unwrap_or(anchor);
                let overhang = self.notch_overhang(Some(edge));
                let frame = StartFrame::anchored(anchor.rect, bar_bounds, (dpi, edge), work_area, (rows, overhang));
                let seam = anchor.seam_center.map(|center| StartSeam {
                    edge,
                    center: frame.seam_center(center, bar_bounds, (dpi, edge)),
                });
                let flush_edge = anchor.seam_center.map(|_| edge);
                let account_layout = self.account_layout_in(Some(edge), &frame);
                Some(StartSpot { frame, seam, flush_edge, opened_from: Some(window), edge: Some(edge), account_layout })
            }
            _ => {
                let monitor = self.hotkey_monitor()?;
                let rows = (self.start.main_rows, self.notch_overhang(None));
                let work_area = clear_of_docks(&self.bars, monitor.bounds, monitor.work_area);
                let frame = StartFrame::centred(work_area, monitor.dpi, rows);
                let account_layout = self.account_layout_in(None, &frame);
                Some(StartSpot { frame, seam: None, flush_edge: None, opened_from: None, edge: None, account_layout })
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
        let Some(StartSpot { frame, seam, flush_edge, account_layout, .. }) = self.start_frame_for(source) else {
            return self.hide_start_now();
        };
        let notch_size = self.settings.effective.account.notch_size;
        self.start.start.place_again(StartPlacement { size: frame.size(), seam, flush_edge, account_layout, notch_size });
        let instance = &mut self.start;
        let resized = instance.place_on(&frame);
        instance.shadow_handle.place_beneath(instance.handle, frame.shadow);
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
