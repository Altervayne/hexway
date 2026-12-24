//! Dragging a tray icon, from the bar or from the open overflow. A press on
//! an icon lifts it once the pointer moved 8 DIP; it then rides under the
//! pointer (above it on a Wide bar) in the drag window, and where it would
//! land is worked out on every move from where the tray's cells, its
//! chevron and the open overflow are now. Resting 500 ms on the chevron opens the overflow, without the focus,
//! so the icon can be dropped in it. A drop that changes the icon's place
//! makes the same move, as one step of the bar's history, as the icon's menu
//! does; one anywhere else, Esc, or the pointer lost sends it home. While it
//! is lifted, a line marks where it would land, on the bar or among the
//! hidden icons. A lifted icon's press never becomes a click.

// -- Crate Imports --
use super::super::AppState;
use super::super::timers::surface_timers::{TRAY_DRAG_REST, TRAY_DRAG_REST_TIMER};
use super::ghost_place::{ghost_place, ghost_rise};
use super::tray_pictures::tray_ink;
use crate::platform::{EscapeHotkey, MouseButton, MouseEvent, PhysicalPoint, ScreenRectangle, WindowHandle};
use crate::render::{DpiScale, LogicalPoint, LogicalRect};
use crate::tray::{DragGround, DropAim, ScreenBox, aim, drop_move, lifts, marker_slot};
use crate::ui::{StatusPanel, TrayShown, draw_lifted_tray_icon};

/// How far a press moves before its icon lifts, how far past the tray's
/// ends a drop still lands on the bar, and the lifted icon's box, in DIPs.
const LIFT: f32 = 8.0;
const REACH: f32 = 24.0;
const GHOST: f32 = 32.0;

/// A press on a tray icon, and the drag it may become.
pub(in crate::app::state) struct TrayDrag {
    id: u64,
    /// Where the press went down, in screen pixels, and the DPI it lifts at.
    start: (i32, i32),
    dpi: u32,
    lifted: bool,
    aim: DropAim,
    /// The overflow opened for this drag, by its rest on the chevron.
    opened_face: bool,
    /// Esc, held while the icon is lifted.
    escape: Option<EscapeHotkey>,
}

/// A point of `window`'s client area, in screen pixels.
pub(super) fn on_screen(window: WindowHandle, point: PhysicalPoint) -> (i32, i32) {
    let origin = window.screen_bounds();
    (origin.left + point.x, origin.top + point.y)
}

/// A rect of a window at `origin` and `dpi`, from its DIPs to screen pixels.
fn boxed(origin: ScreenRectangle, dpi: u32, rect: LogicalRect) -> ScreenBox {
    let scale = DpiScale::from_dots_per_inch(dpi);
    let pixel = |value: f32| scale.logical_to_physical(value);
    (origin.left + pixel(rect.left), origin.top + pixel(rect.top), origin.left + pixel(rect.right), origin.top + pixel(rect.bottom))
}

impl AppState {
    /// A left press went down on the tray icon `id` at `point`, on `window`
    /// (the bar or the overflow).
    pub(super) fn begin_tray_drag(&mut self, id: u64, window: WindowHandle, point: PhysicalPoint) {
        self.tray.drag = Some(TrayDrag {
            id,
            start: on_screen(window, point),
            dpi: window.dpi(),
            lifted: false,
            aim: DropAim::Nowhere,
            opened_face: false,
            escape: None,
        });
    }

    /// Whether a tray icon is lifted.
    pub(in crate::app::state) fn tray_dragging(&self) -> bool {
        self.tray.drag.as_ref().is_some_and(|drag| drag.lifted)
    }

    /// The pointer moved to `point`, in screen pixels, with the press held.
    pub(super) fn move_tray_drag(&mut self, point: (i32, i32)) {
        let Some(drag) = self.tray.drag.as_mut() else {
            return;
        };
        if !drag.lifted {
            let lift = DpiScale::from_dots_per_inch(drag.dpi).logical_to_physical(LIFT);
            if !lifts(drag.start, point, lift) {
                return;
            }
            drag.lifted = true;
            drag.escape = EscapeHotkey::register(self.host.handle()).ok();
            self.drop_hover_card();
        }
        let ground = self.drag_ground();
        let Some(drag) = self.tray.drag.as_mut() else {
            return;
        };
        let was = std::mem::replace(&mut drag.aim, aim(&ground, drag.id, point));
        let moved = was != drag.aim;
        let host = self.host.handle();
        match drag.aim {
            DropAim::Chevron if was != DropAim::Chevron && ground.face.is_none() => {
                let _ = host.start_interval_timer(TRAY_DRAG_REST_TIMER, TRAY_DRAG_REST);
            }
            DropAim::Chevron => {}
            _ => host.stop_timer(TRAY_DRAG_REST_TIMER),
        }
        if moved {
            self.refresh_tray();
        }
        self.show_tray_ghost(point);
    }

    /// Where a lifted icon would land, as markers: among the bar's icons in
    /// `shown`, and among its hidden ones; none where the drop moves nothing.
    pub(super) fn drop_markers(&self, shown: &TrayShown) -> (Option<usize>, Option<usize>) {
        let Some(drag) = self.tray.drag.as_ref().filter(|drag| drag.lifted) else {
            return (None, None);
        };
        let on_bar = shown.on_bar.iter().position(|cell| cell.id == drag.id);
        let hidden = shown.hidden.iter().position(|cell| cell.id == drag.id);
        let from = on_bar.map(|index| (true, index)).or(hidden.map(|index| (false, index)));
        if from.and_then(|from| drop_move(drag.aim, from)).is_none() {
            return (None, None);
        }
        match drag.aim {
            DropAim::Bar(at) => (Some(marker_slot(at, on_bar)), None),
            DropAim::Hidden(at) => (None, Some(marker_slot(at, hidden))),
            DropAim::Chevron | DropAim::Nowhere => (None, None),
        }
    }

    /// The press ended at `point`, in screen pixels. A lifted icon drops
    /// where it is aimed, and its press is no click. Returns whether one was
    /// lifted.
    pub(super) fn end_tray_drag(&mut self, point: (i32, i32)) -> bool {
        let Some(drag) = self.tray.drag.take() else {
            return false;
        };
        if !drag.lifted {
            return false;
        }
        let ground = self.drag_ground();
        self.tray.press = None;
        self.end_tray_ghost(&drag);
        let (shown, _, _) = self.tray_shown();
        let from_bar = shown.on_bar.iter().position(|cell| cell.id == drag.id).map(|index| (true, index));
        let from = from_bar.or_else(|| shown.hidden.iter().position(|cell| cell.id == drag.id).map(|index| (false, index)));
        let moved = from.and_then(|from| drop_move(aim(&ground, drag.id, point), from));
        if let Some((place, at)) = moved {
            // The person's own drop lands at once, whatever the pointer rests on.
            let tray_bar = self.tray_bar();
            let hold = |state: &mut Self, released: bool| {
                if let Some(bar) = tray_bar.and_then(|index| state.bars.get_mut(index)) {
                    bar.bar.release_tray_hold(released);
                }
            };
            hold(self, true);
            self.move_tray_icon(drag.id, place, at);
            hold(self, false);
        }
        true
    }

    /// Esc, or the pointer lost: a lifted icon goes home. Returns whether one
    /// was lifted.
    pub(in crate::app::state) fn cancel_tray_drag(&mut self) -> bool {
        let Some(drag) = self.tray.drag.take() else {
            return false;
        };
        if drag.lifted {
            self.tray.press = None;
            self.end_tray_ghost(&drag);
        }
        drag.lifted
    }

    /// The icon rested on the chevron long enough: the overflow opens, without
    /// the focus, for the drop.
    pub(in crate::app::state) fn on_tray_drag_rest(&mut self) {
        self.host.handle().stop_timer(TRAY_DRAG_REST_TIMER);
        let resting = self.tray.drag.as_ref().is_some_and(|drag| drag.lifted && drag.aim == DropAim::Chevron);
        let Some(index) = self.tray_bar().filter(|_| resting && !self.tray_panel_open()) else {
            return;
        };
        let (bar, anchor) = (self.bars[index].handle, self.bars[index].bar.tray_anchor());
        if let Some(anchor) = anchor {
            self.open_tray_panel(bar, anchor, None, (true, false));
        }
        let opened = self.tray_panel_open();
        if let Some(drag) = self.tray.drag.as_mut() {
            drag.opened_face = opened;
        }
    }

    /// A left press, a move or a release on the open overflow, for a drag of
    /// one of its icons; the face's own press of a lifted icon is forgotten,
    /// so it is no click. Returns whether the event ended a lifted drag.
    pub(in crate::app::state) fn on_face_drag(&mut self, event: MouseEvent, local: &dyn Fn(PhysicalPoint) -> LogicalPoint) -> bool {
        let face = self.status_flyout.handle;
        match event {
            MouseEvent::Pressed { button: MouseButton::Left, position, .. } => {
                let id = match self.status_flyout.panel.as_ref() {
                    Some(StatusPanel::Tray(panel)) => panel.icon_at(local(position)),
                    _ => None,
                };
                if let Some(id) = id {
                    self.begin_tray_drag(id, face, position);
                }
                false
            }
            MouseEvent::Moved { position } => {
                self.move_tray_drag(on_screen(face, position));
                false
            }
            MouseEvent::Released { button: MouseButton::Left, position, .. } => {
                let lifted = self.end_tray_drag(on_screen(face, position));
                if let (true, Some(StatusPanel::Tray(panel))) = (lifted, self.status_flyout.panel.as_mut()) {
                    panel.forget_press();
                }
                lifted
            }
            MouseEvent::CaptureLost => {
                self.cancel_tray_drag();
                false
            }
            _ => false,
        }
    }

    /// Where everything a drag lands on is now: the main bar's tray, and the
    /// overflow when it is open, its hidden icons only.
    fn drag_ground(&self) -> DragGround {
        let Some(bar) = self.tray_bar().and_then(|index| self.bars.get(index)) else {
            return DragGround::default();
        };
        let (origin, dpi, horizontal) = (bar.handle.screen_bounds(), bar.dpi, bar.spec.edge.is_horizontal());
        let rects = bar.bar.tray_rects();
        let cells: Vec<(u64, ScreenBox)> = rects.cells.iter().map(|(id, rect)| (*id, boxed(origin, dpi, *rect))).collect();
        let chevron = rects.chevron.map(|rect| boxed(origin, dpi, rect));
        let reach = DpiScale::from_dots_per_inch(dpi).logical_to_physical(REACH);
        let parts: Vec<ScreenBox> = chevron.into_iter().chain(cells.iter().map(|(_, cell)| *cell)).collect();
        let tray = parts.iter().copied().reduce(|one, two| (one.0.min(two.0), one.1.min(two.1), one.2.max(two.2), one.3.max(two.3)));
        let band = bar.band();
        let tray = tray.map(|(left, top, right, bottom)| match horizontal {
            true => (left - reach, band.top, right + reach, band.bottom),
            false => (band.left, top - reach, band.right, bottom + reach),
        });
        let mut ground = DragGround { horizontal, grid: bar.spec.ui_spec().has_tray_grid(), tray, cells, chevron, ..DragGround::default() };
        if let Some(StatusPanel::Tray(panel)) = self.status_flyout.panel.as_ref().filter(|_| self.tray_panel_open()) {
            let (face, face_dpi) = (self.status_flyout.handle.screen_bounds(), self.status_flyout.handle.dpi());
            let (shown, _, _) = self.tray_shown();
            let hidden = |id: &u64| shown.hidden.iter().any(|cell| cell.id == *id);
            ground.face = Some((face.left, face.top, face.right, face.bottom));
            ground.face_cells = panel.icon_cells().into_iter().filter(|(id, _)| hidden(id)).map(|(id, rect)| (id, boxed(face, face_dpi, rect))).collect();
        }
        ground
    }

    /// The lifted icon under the pointer at `point`, in the drag window.
    fn show_tray_ghost(&mut self, point: (i32, i32)) {
        let Some(id) = self.tray.drag.as_ref().map(|drag| drag.id) else {
            return;
        };
        let bar = self.tray_bar().map(|index| &self.bars[index]);
        let dpi = bar.map_or(96, |bar| bar.dpi);
        let side = DpiScale::from_dots_per_inch(dpi).logical_to_physical(GHOST);
        // On a grid the icon rides above the pointer, clear of the marker in the pointer's row.
        let rise = ghost_rise(bar.is_some_and(|bar| bar.spec.ui_spec().has_tray_grid()), dpi);
        let area = bar.map(|bar| bar.handle.monitor_work_area().unwrap_or(bar.monitor_bounds));
        let screen = ScreenRectangle { left: i32::MIN / 2, top: i32::MIN / 2, right: i32::MAX / 2, bottom: i32::MAX / 2 };
        let placement = ghost_place(point, side, rise, area.unwrap_or(screen));
        let (shown, _, _) = self.tray_shown();
        let picture = shown.on_bar.iter().chain(&shown.hidden).find(|cell| cell.id == id).and_then(|cell| cell.picture);
        let (palette, style) = (self.settings.palette, self.settings.effective.look.start_style);
        let ink = tray_ink(&palette);
        let device = &self.render_device;
        let drawn = self.drag_window.show_ghost(device, placement, dpi, |context| {
            draw_lifted_tray_icon(context, &palette, style, picture.map(|picture| (picture, ink)))
        });
        if let Err(error) = drawn {
            self.note_render_failure("tray drag draw failed", &error);
        }
    }

    /// The drag ended: its icon leaves the drag window, its Esc and its rest
    /// end, and an overflow it opened closes.
    fn end_tray_ghost(&mut self, drag: &TrayDrag) {
        self.host.handle().stop_timer(TRAY_DRAG_REST_TIMER);
        if let Err(error) = self.drag_window.hide_ghost() {
            self.note_render_failure("tray drag hide failed", &error);
        }
        if drag.opened_face {
            self.close_tray_panel();
        }
        self.refresh_tray();
    }
}
