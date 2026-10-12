//! The calendar in the status window: opened from a bar's clock, placed on
//! that bar's inner side with its screen's DPI applied before the first
//! frame (a move inside a handler loses the nested DPI change), fed the
//! moment, the agenda and the world clocks, and fed again on each minute,
//! or each second while its header shows seconds. Opening it reads the
//! calendar files when any is set.

// -- Crate Imports --
use super::super::AppState;
use super::super::calendar::local_moment;
use super::StatusKind;
use super::placement::{Margins, panel_placement};
use crate::config::DockEdge;
use crate::platform::{ForeignWindow, PhysicalSize, ScreenRectangle, WindowHandle};
use crate::render::{Color, DpiScale, MotionScale, Presence};
use crate::ui::{CalendarNow, CalendarPanel, PANEL_MARGIN, PanelFrame, StartAnchor};

impl AppState {
    /// Open the calendar from the clock of `bar`, anchored at `anchor`, the
    /// focus to go back to `return_to` when it closes.
    pub(in crate::app::state) fn open_calendar(
        &mut self,
        bar: WindowHandle,
        anchor: StartAnchor,
        return_to: Option<ForeignWindow>,
        in_place: bool,
    ) {
        let Some((now, _)) = local_moment() else {
            return;
        };
        if self.start.visible {
            self.hide_start_now();
        }
        self.close_flyout(false);
        if self.settings.effective.calendar_agenda {
            self.request_agenda();
        }
        let feed = self.calendar_feed(now);
        let style = self.settings.effective.look.start_style;
        let catalog = self.catalog();
        let previous = self.status_flyout.opened_for.replace((bar, StatusKind::Calendar));
        if let Some((previous_bar, _)) = previous.filter(|(previous_bar, _)| *previous_bar != bar) {
            self.mark_calendar_open_on(previous_bar, false);
        }
        let instance = &mut self.status_flyout;
        instance.panel = Some(CalendarPanel::new(feed, catalog, style));
        instance.anchor = Some(anchor);
        if !in_place {
            instance.return_to = return_to;
        }
        instance.toggle.opened((bar, StatusKind::Calendar));
        self.show_bar_for_start(bar);
        let presence = Presence::Rest(1.0);
        let _ = self.status_flyout.surface.set_presence(presence, MotionScale::Off);
        self.place_and_draw_status();
        if !self.status_flyout.visible {
            return;
        }
        self.mark_calendar_open_on(bar, true);
        if in_place {
            return;
        }
        let instance = &mut self.status_flyout;
        instance.handle.set_activatable(true);
        instance.window.show_activated();
        instance.handle.take_keyboard_focus();
        // A top-most surface without the focus would swallow clicks and never
        // hear Esc: it stays closed instead.
        if !instance.handle.is_foreground() {
            self.close_status_flyout(false);
            eprintln!("hexway: the calendar could not take the focus, so it stays closed");
            return;
        }
        if let Some(panel) = self.status_flyout.panel.as_mut() {
            panel.set_frame(PanelFrame {
                focused: true,
                ..frame_of(panel)
            });
        }
        self.place_and_draw_status();
        self.refresh_window_lists();
    }

    /// Place the status window beside its element and draw it; close it
    /// when its bar is gone.
    pub(in crate::app::state) fn place_and_draw_status(&mut self) {
        let (Some((bar_window, _)), Some(anchor)) = (self.status_flyout.opened_for, self.status_flyout.anchor) else {
            return;
        };
        let Some(bar) = self.bars.iter().find(|bar| bar.handle == bar_window) else {
            self.close_status_flyout(false);
            return;
        };
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let docked = bar.spec.form == crate::config::BarForm::Docked;
        let work_area = bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds);
        let scale = DpiScale::from_dots_per_inch(dpi);
        let to_screen = |rect: crate::render::LogicalRect| ScreenRectangle {
            left: bar_bounds.left + scale.logical_to_physical(rect.left),
            top: bar_bounds.top + scale.logical_to_physical(rect.top),
            right: bar_bounds.left + scale.logical_to_physical(rect.right),
            bottom: bar_bounds.top + scale.logical_to_physical(rect.bottom),
        };
        let anchor_rect = to_screen(anchor.rect);
        let measure = self.render_device.text_core().measure_context();
        let Some(panel) = self.status_flyout.panel.as_mut() else {
            return;
        };
        let focused = frame_of(panel).focused;
        let flush = docked.then_some(edge);
        panel.set_frame(PanelFrame {
            flush,
            seam: None,
            focused,
        });
        let most = scale.physical_to_logical(work_area.height()) - 16.0;
        panel.fit_height(most);
        panel.fit_text(&|text, style| measure.measure_text(text, style).width);
        let window_size = panel.size();
        let margin = |side: DockEdge| {
            if flush == Some(side) { 0 } else { scale.logical_to_physical(PANEL_MARGIN) }
        };
        let margins = Margins {
            left: margin(DockEdge::Left),
            top: margin(DockEdge::Top),
            right: margin(DockEdge::Right),
            bottom: margin(DockEdge::Bottom),
        };
        let panel_size = (
            scale.logical_to_physical(window_size.width) - margins.left - margins.right,
            scale.logical_to_physical(window_size.height) - margins.top - margins.bottom,
        );
        let placed = panel_placement(edge, anchor_rect, anchor_rect, panel_size, margins, work_area);
        let seam = placed.seam.filter(|_| docked).map(|seam| scale.physical_to_logical(seam));
        panel.set_frame(PanelFrame { flush, seam, focused });
        let window = super::super::chip_place::clear_of_chip(
            edge,
            placed.window,
            self.runs.chip.bounds(),
            work_area,
        );
        self.draw_status_at(window, dpi);
    }

    fn draw_status_at(&mut self, window: ScreenRectangle, dpi: u32) {
        let palette = self.settings.palette;
        let instance = &mut self.status_flyout;
        instance.handle.move_to(window);
        let physical = PhysicalSize {
            width: window.width().max(1) as u32,
            height: window.height().max(1) as u32,
        };
        let drawn = instance.surface.resize(physical, dpi).and_then(|()| {
            let Some(panel) = &instance.panel else {
                return Ok(());
            };
            let mut painter = panel.painter(&palette);
            let (device, motion) = (&self.render_device, self.motion_scale);
            instance.surface.draw_with_layers(device, Color::TRANSPARENT, motion, &mut painter)
        });
        match drawn {
            Ok(()) => instance.visible = true,
            Err(error) => self.note_render_failure("status surface draw failed", &error),
        }
    }

    /// The bars changed: their world clocks follow, and an open panel moves
    /// with its bar, or closes with it.
    pub(in crate::app::state) fn after_bars_changed(&mut self) {
        self.refresh_world_clocks();
        if self.status_flyout.visible {
            self.place_and_draw_status();
        }
    }

    /// The agenda, the region or the world clocks changed: the open panel
    /// takes them.
    pub(in crate::app::state) fn refresh_status_panel(&mut self) {
        if !self.status_flyout.visible {
            return;
        }
        let Some(now) = self.status_flyout.panel.as_ref().map(CalendarPanel::now) else {
            return;
        };
        let now = local_moment().map_or(now, |(now, _)| now);
        let feed = self.calendar_feed(now);
        if let Some(panel) = self.status_flyout.panel.as_mut() {
            panel.set_feed(feed);
        }
        self.place_and_draw_status();
    }

    /// The clock ticked: the open panel repaints when what it shows moved, a
    /// minute, or a second while its header shows seconds.
    pub(in crate::app::state) fn tick_status_panel(&mut self, now: CalendarNow) {
        let Some(panel) = self.status_flyout.panel.as_ref().filter(|_| self.status_flyout.visible) else {
            return;
        };
        let shown = panel.now();
        let seconds = self.settings.effective.look.start_style == crate::config::BarStyle::Console;
        let moved = if seconds {
            shown != now
        } else {
            shown.today != now.today || shown.second / 60 != now.second / 60
        };
        if moved {
            self.refresh_status_panel();
        }
    }
}

/// The frame a panel holds now.
fn frame_of(panel: &CalendarPanel) -> PanelFrame {
    panel.frame()
}
