//! Where the window list surface sits, and drawing it there: beside the
//! button it was opened from, off the bar, and past the run chip when the two
//! would overlap; the chip's own menu sits off the chip instead, on its side
//! away from the bar, and the Quick Link menu and the one under a top bar's
//! app name on their cell's leading edge, within the screen's height. The
//! icons its rows draw are asked for at its bar's scale, apart from the bars'
//! own.

// -- Crate Imports --
use super::super::AppState;
use super::super::chip_place::{chip_menu_placement, chip_placement, clear_of_chip};
use super::flyout_frame::FlyoutFrame;
use super::leading_place::leading_placement;
use crate::config::BarPart;
use crate::platform::{PhysicalSize, ScreenRectangle};
use crate::render::{DpiScale, LogicalRect};
use crate::tray::FaceOrder;
use crate::ui::{FlyoutKind, WindowFlyout};

/// How far a menu opened from Start stands off it, and what of its screen's
/// height it leaves, past which it scrolls.
const OFF_START: f32 = 8.0;
/// How far the menu of the window a top bar names stands off its bar.
const OFF_NAME: f32 = 4.0;
const MENU_ROOM: f32 = 16.0;

impl AppState {
    /// Place the surface beside its button and draw it; hide it when the bar
    /// or the button is gone.
    pub(in crate::app::state) fn place_and_draw_flyout(&mut self) {
        let Some((bar_window, hit)) = self.flyout.opened_for else {
            return;
        };
        if let Some(flyout) = self.flyout.flyout.as_mut() {
            let measure = self.render_device.text_core().measure_context();
            flyout.fit_text(&|text, style| measure.measure_text(text, style).width);
            flyout.fit_name(&|text, style| measure.caret_stops(text, style));
        }
        let bar = self.bars.iter().find(|bar| bar.handle == bar_window);
        let (Some(bar), Some(_)) = (bar, &self.flyout.flyout) else {
            self.close_flyout(false);
            return;
        };
        let (dpi, edge, bar_bounds) = (bar.dpi, bar.spec.edge, bar.handle.screen_bounds());
        let stand = bar.stand_among(&self.bars);
        let work_area = stand.work_area;
        let scale = DpiScale::from_dots_per_inch(dpi);
        let anchor = self.flyout.anchor.or_else(|| self.button_under_flyout(bar, hit));
        let button = anchor.unwrap_or_default();
        let beside = if self.follows_drawn_icon(bar) { bar.stand_over(button).bounds } else { stand.bounds };
        self.flyout.placed_on = anchor;
        // A menu hanging from its cell keeps to its screen's room, scrolling past it.
        let hanging = self.flyout.flyout.as_mut().filter(|flyout| flyout.kind().hangs_from_cell());
        if let Some(flyout) = hanging {
            flyout.fit_room(Some(scale.physical_to_logical(work_area.bottom - work_area.top) - MENU_ROOM));
        }
        // Captured first: a card showing a minimized window grows the panel.
        self.capture_flyout_windows(dpi);
        let Some(flyout) = &self.flyout.flyout else {
            return;
        };
        let size = flyout.size();
        let (width, height) = (scale.logical_to_physical(size.width), scale.logical_to_physical(size.height));
        let cell = flyout.kind().hangs_from_cell().then(|| ScreenRectangle {
            left: bar_bounds.left + scale.logical_to_physical(button.left),
            top: bar_bounds.top + scale.logical_to_physical(button.top),
            right: bar_bounds.left + scale.logical_to_physical(button.right),
            bottom: bar_bounds.top + scale.logical_to_physical(button.bottom),
        });
        // The double arrow's menu ends at its cell.
        let panel = width - 2 * scale.logical_to_physical(WindowFlyout::shadow_margin());
        let cell = cell.map(|cell| if self.rest_menu_open() { ScreenRectangle { left: cell.right - panel, ..cell } } else { cell });
        let gap = if flyout.kind() == FlyoutKind::AppMenu { OFF_NAME } else { OFF_START };
        let spacing = (scale.logical_to_physical(WindowFlyout::shadow_margin()), scale.logical_to_physical(gap));
        let placement = match (cell, self.chip_menu_anchor(hit, scale)) {
            (Some(cell), _) => leading_placement(edge, cell, work_area, (width, height), spacing),
            (None, Some(plate)) => chip_menu_placement(edge, plate, work_area, (width, height)),
            (None, None) => {
                let center = (
                    bar_bounds.left + scale.logical_to_physical((button.left + button.right) / 2.0),
                    bar_bounds.top + scale.logical_to_physical((button.top + button.bottom) / 2.0),
                );
                let beside = chip_placement(edge, beside, center, work_area, (width, height));
                clear_of_chip(edge, beside, self.runs.chip.bounds(), work_area)
            }
        };
        let wanted = flyout.wanted_icons(scale);
        self.request_icons(wanted);
        let stood = !self.glass.studio.has_failed();
        let frame = FlyoutFrame::new((&self.render_device, self.motion_scale), &self.settings, &self.glass);
        let instance = &mut self.flyout;
        // Once up, the surface rises no more, so a card over it stays over it.
        match FaceOrder::Topmost.placed(instance.visible) {
            FaceOrder::Topmost => instance.handle.move_to(placement),
            _ => instance.handle.move_keeping_order(placement),
        }
        let physical = PhysicalSize {
            width: width.max(1) as u32,
            height: height.max(1) as u32,
        };
        let Some(flyout) = &mut instance.flyout else {
            return;
        };
        let drawn = frame.draw(flyout, (&mut instance.surface, &mut instance.glass), (physical, dpi));
        match drawn {
            Ok(()) => instance.visible = true,
            Err(error) => self.note_render_failure("window list surface draw failed", &error),
        }
        self.after_panel_frame(stood);
        self.place_and_draw_submenu();
        self.sync_thumbnails();
        // Shown, with every thumbnail registered or refused: the cards keep
        // their widths from here on.
        if let (true, Some(flyout)) = (self.flyout.visible, self.flyout.flyout.as_mut()) {
            flyout.hold_card_widths();
        }
        self.sync_run_chip_hold();
    }

    /// After a frame of bar `index`, whose window list lands at once: a
    /// surface opened from one of its buttons follows the button to where it
    /// is now, or closes once the button is gone (closed, or folded into
    /// "+N"); a card on one of its elements goes when the element moved, or on
    /// a dock follows it.
    pub(in crate::app::state) fn follow_list_anchors(&mut self, index: usize) {
        let Some(bar) = self.bars.get(index) else {
            return;
        };
        let handle = bar.handle;
        let scale = DpiScale::from_dots_per_inch(bar.dpi);
        let opened = self.flyout.opened_for.filter(|(on, _)| self.flyout.visible && *on == handle && self.flyout.anchor.is_none());
        if let Some((_, hit)) = opened.filter(|(_, hit)| self.chip_menu_anchor(*hit, scale).is_none()) {
            let slides = self.follows_drawn_icon(bar);
            let on_dock = bar.spec.part == BarPart::Dock;
            match follow_of(self.flyout.placed_on, self.button_under_flyout(bar, hit), on_dock) {
                Follow::Stay => {}
                Follow::Move if slides => self.slide_preview(),
                Follow::Move => self.place_and_draw_flyout(),
                // A menu that held the focus hands it back, as any close does.
                Follow::Close => {
                    let focused = self.flyout.handle.is_foreground();
                    self.close_flyout(focused);
                }
            }
        }
        self.follow_app_name(index);
        self.follow_card_anchor(handle);
    }

    /// The image keys the open surface's rows draw, at its bar's scale; none
    /// while it is closed.
    pub(in crate::app::state) fn open_flyout_icon_keys(&self) -> Vec<u64> {
        let (true, Some(flyout), Some((opened_on, _))) = (self.flyout.visible, &self.flyout.flyout, self.flyout.opened_for) else {
            return Vec::new();
        };
        let Some(bar) = self.bars.iter().find(|bar| bar.handle == opened_on) else {
            return Vec::new();
        };
        let scale = DpiScale::from_dots_per_inch(bar.dpi);
        flyout.wanted_icons(scale).into_iter().map(|request| request.key).collect()
    }
}

/// What a surface opened from a button does after a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Follow {
    Stay,
    Move,
    Close,
}

/// A surface placed beside `placed` follows its button, now at `now`: it
/// stays where the button stayed, moves with it, and closes once it is gone.
/// An icon `on_dock` goes along its row and nowhere else: one that only rose or
/// sank did so with a plate that spreads, and what is open over it stays.
fn follow_of(placed: Option<LogicalRect>, now: Option<LogicalRect>, on_dock: bool) -> Follow {
    let stayed = |rect: LogicalRect| {
        placed.is_some_and(|placed| rect == placed || (on_dock && (rect.left, rect.right) == (placed.left, placed.right)))
    };
    match now {
        None => Follow::Close,
        Some(rect) if stayed(rect) => Follow::Stay,
        Some(_) => Follow::Move,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{Follow, follow_of};
    use crate::render::LogicalRect;

    fn at(left: f32) -> LogicalRect {
        LogicalRect { left, top: 0.0, right: left + 40.0, bottom: 40.0 }
    }

    #[test]
    fn a_surface_follows_its_button_and_closes_when_the_button_is_gone() {
        for on_dock in [false, true] {
            assert_eq!(follow_of(Some(at(100.0)), Some(at(100.0)), on_dock), Follow::Stay);
            assert_eq!(follow_of(Some(at(100.0)), Some(at(144.0)), on_dock), Follow::Move, "a window opened before it");
            assert_eq!(follow_of(Some(at(100.0)), None, on_dock), Follow::Close, "its button closed or folded");
        }
        let sunk = LogicalRect { top: 8.0, bottom: 48.0, ..at(100.0) };
        assert_eq!(follow_of(Some(at(100.0)), Some(sunk), true), Follow::Stay, "the dock spread under it");
        assert_eq!(follow_of(Some(at(100.0)), Some(sunk), false), Follow::Move, "a side bar's buttons go up and down");
    }
}
