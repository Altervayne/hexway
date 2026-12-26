//! Showing a panel in the status window: the panel takes the window, the
//! element that opened it shows as open on its bar, and the window is placed
//! on that bar's inner side with its screen's DPI applied before the first
//! frame (a move inside a handler loses the nested DPI change), then takes
//! the foreground so its keys arrive here. A panel shown in place of another
//! keeps the window and the focus; a panel opening comes in from the bar, and
//! one opened again mid-exit turns back, or, another kind, ends the exit
//! first. A window that cannot take the foreground stays closed: a top-most
//! surface without the focus would swallow clicks and never hear Esc.

// -- Crate Imports --
use super::super::AppState;
use super::super::glass::{panel_glass, swap_in};
use super::super::start_close::StartClose;
use super::super::start_lifecycle::toward_bar;
use super::super::surface_exit::SurfaceId;
use super::StatusKind;
use super::placement::{Margins, centred_panel_placement, panel_placement};
use crate::config::DockEdge;
use crate::platform::{ForeignWindow, PhysicalSize, ScreenRectangle, WindowHandle, trace_click};
use crate::render::{Color, DpiScale, Presence};
use crate::tray::FaceOrder;
use crate::ui::motion::PANEL;
use crate::ui::{PANEL_MARGIN, PanelFrame, StartAnchor, StatusPanel};

impl AppState {
    /// Show `panel`, of `kind`, opened from `bar` at `anchor`; the focus goes
    /// back to `return_to` when it closes. `in_place` keeps the window and
    /// the focus a panel already holds.
    pub(in crate::app::state) fn show_status_panel(
        &mut self,
        (bar, kind): (WindowHandle, StatusKind),
        panel: StatusPanel,
        anchor: StartAnchor,
        return_to: Option<ForeignWindow>,
        in_place: bool,
    ) {
        self.end_board_leave();
        trace_click(|| format!("status panel {kind:?} opens on bar {:?}, in place {in_place}", self.bar_index(bar)));
        self.close_start(StartClose::HandOver);
        self.close_flyout(false);
        self.drop_hover_card();
        self.settle_exit(SurfaceId::Status, (self.status_flyout.leaving, kind), true);
        let entering = !self.status_flyout.visible;
        let previous = self.status_flyout.opened_for.replace((bar, kind));
        if let Some((previous_bar, previous_kind)) = previous.filter(|opened| *opened != (bar, kind)) {
            self.mark_panel_open_on(previous_bar, previous_kind, false);
            self.view_closed(previous_kind);
        }
        let instance = &mut self.status_flyout;
        let focused = in_place && instance.panel.as_ref().is_some_and(|held| held.frame().focused);
        instance.panel = Some(panel);
        instance.anchor = Some(anchor);
        if !in_place {
            instance.return_to = return_to;
        }
        instance.toggle.opened((bar, kind));
        self.show_bar_for_start(bar);
        // A panel up already swaps in place; one opening, or turning back
        // mid-exit, comes in from the bar.
        let (presence, motion) = match entering {
            true => self.panel_arrival(Presence::ShowFrom {
                offset: toward_bar(self.bar_edge(bar), PANEL.enter_distance()),
                timing: PANEL.enter,
            }),
            false => swap_in(&self.status_flyout.surface, self.motion_scale),
        };
        let _ = self.status_flyout.surface.set_presence(presence, motion);
        self.set_panel_focused(focused);
        self.place_and_draw_status();
        if !self.status_flyout.visible {
            return;
        }
        self.mark_panel_open_on(bar, kind, true);
        self.request_panel_images();
        if in_place {
            return;
        }
        let instance = &mut self.status_flyout;
        instance.handle.set_activatable(true);
        instance.window.show_activated();
        instance.handle.take_keyboard_focus();
        if !instance.handle.is_foreground() {
            self.close_status_flyout(false);
            eprintln!("hexway: a status panel could not take the focus, so it stays closed");
            return;
        }
        self.set_panel_focused(true);
        self.place_and_draw_status();
        self.refresh_window_lists();
    }

    /// Mark whether the panel holds the focus.
    fn set_panel_focused(&mut self, focused: bool) {
        if let Some(panel) = self.status_flyout.panel.as_mut() {
            panel.set_frame(PanelFrame {
                focused,
                ..panel.frame()
            });
        }
    }

    /// Place the status window beside its element and draw it; close it
    /// when its bar is gone.
    pub(in crate::app::state) fn place_and_draw_status(&mut self) {
        if matches!(self.status_flyout.opened_for, Some((_, StatusKind::Hexboard))) {
            return self.place_and_draw_board();
        }
        let (Some((bar_window, _)), Some(anchor)) = (self.status_flyout.opened_for, self.status_flyout.anchor) else {
            return;
        };
        let Some(bar) = self.bars.iter().find(|bar| bar.handle == bar_window) else {
            self.close_status_flyout(false);
            return;
        };
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let docked = bar.spec.form == crate::config::BarForm::Docked;
        let work_area = bar.stand_among(&self.bars).work_area;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let to_screen = |rect: crate::render::LogicalRect| ScreenRectangle {
            left: bar_bounds.left + scale.logical_to_physical(rect.left),
            top: bar_bounds.top + scale.logical_to_physical(rect.top),
            right: bar_bounds.left + scale.logical_to_physical(rect.right),
            bottom: bar_bounds.top + scale.logical_to_physical(rect.bottom),
        };
        let anchor_rect = to_screen(anchor.rect);
        let tray = matches!(self.status_flyout.opened_for, Some((_, StatusKind::Tray)));
        let rects = bar.bar.tray_rects();
        let element_rect = rects.chevron.or(rects.first).filter(|_| tray).map_or(anchor_rect, to_screen);
        let measure = self.render_device.text_core().measure_context();
        let Some(panel) = self.status_flyout.panel.as_mut() else {
            return;
        };
        let focused = panel.frame().focused;
        let flush = docked.then_some(edge);
        panel.set_frame(PanelFrame {
            flush,
            seam: None,
            focused,
            ..panel.frame()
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
        let placed = if tray {
            centred_panel_placement(edge, anchor_rect, element_rect, panel_size, margins, work_area)
        } else {
            panel_placement(edge, anchor_rect, anchor_rect, panel_size, margins, work_area)
        };
        let seam = placed.seam.filter(|_| docked).map(|seam| scale.physical_to_logical(seam));
        panel.set_frame(PanelFrame { flush, seam, focused, ..panel.frame() });
        let window = super::super::chip_place::clear_of_chip(edge, placed.window, self.runs.chip.bounds(), work_area);
        self.draw_status_at(window, dpi);
    }

    pub(in crate::app::state) fn draw_status_at(&mut self, window: ScreenRectangle, dpi: u32) {
        let stood = !self.glass.studio.has_failed();
        let (palette, glass) = (&self.settings.palette, panel_glass(&self.settings, &self.glass));
        // Held open for an app's menu, the face never rises above that menu;
        // once up, the window rises no more, so a card over it stays over it.
        let instance = &mut self.status_flyout;
        let order = self.tray.face_menu.order(std::time::Instant::now()).placed(instance.visible);
        match order {
            FaceOrder::Topmost => instance.handle.move_to(window),
            FaceOrder::Keep => instance.handle.move_keeping_order(window),
            FaceOrder::Below(above) => {
                instance.handle.move_keeping_order(window);
                instance.handle.place_below(above);
            }
        }
        let physical = PhysicalSize {
            width: window.width().max(1) as u32,
            height: window.height().max(1) as u32,
        };
        let Some(panel) = &mut instance.panel else {
            return;
        };
        let glass = glass.filter(|_| panel.takes_glass());
        let (device, motion) = (&self.render_device, self.motion_scale);
        let drawn = instance.glass.draw(&mut instance.surface, glass.map(|(_, studio)| studio), |surface, on| {
            surface.resize(physical, dpi)?;
            panel.set_glass(glass.filter(|_| on).map(|(look, _)| look.clone()));
            surface.draw_with_layers(device, Color::TRANSPARENT, motion, panel.painter(palette).as_mut())?;
            Ok(panel.glass_plate())
        });
        match drawn {
            Ok(()) => instance.visible = true,
            Err(error) => self.note_render_failure("status surface draw failed", &error),
        }
        self.after_panel_frame(stood);
    }

    /// The bars changed: their world clocks and a recording's red dot follow,
    /// an open panel moves with its bar, or closes with it, and the workers
    /// follow the modules shown.
    pub(in crate::app::state) fn after_bars_changed(&mut self) {
        self.drop_hover_card();
        self.refresh_world_clocks();
        self.follow_status_modules();
        self.refresh_bar_status();
        self.refresh_status_feed();
        self.refresh_tray();
        self.follow_recording_on_bars();
        if self.status_flyout.visible {
            self.place_and_draw_status();
            // A bar of another scale needs other pixels for its pictures.
            self.refresh_history_panel(false);
        }
    }
}
