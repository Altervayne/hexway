//! The pointer in the settings window: what it rests on, a press and the
//! release that makes it a click, the wheel, the scroll thumb and a side panel
//! item being dragged. A target answers only within its own region, so never
//! through the title bar. A press away from a field applies what was typed.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::SettingsView;
use super::band_list::{BandDrag, LIFT_DISTANCE, drop_index};
use super::outcome::{SettingsAction, SettingsOutcome};
use super::rail_items::list_scroll_limit;
use super::ring_page::in_sheet;
use super::rows::RowId;
use super::target::Target;
use crate::render::{LogicalPoint, LogicalRect};
use crate::ui::start::{StartButton, StartPointerEvent};

/// How far one wheel notch scrolls.
const NOTCH: f32 = 64.0;

impl SettingsView {
    /// Fold one pointer event in.
    pub fn on_pointer(&mut self, event: StartPointerEvent, now: Instant) -> SettingsOutcome {
        let outcome = self.take_pointer(event, now);
        self.follow_dock_room_hover(now);
        outcome
    }

    fn take_pointer(&mut self, event: StartPointerEvent, now: Instant) -> SettingsOutcome {
        match event {
            StartPointerEvent::Moved { position } => self.pointer_moved(position, now),
            StartPointerEvent::Exited => {
                let changed = self.hover.take().is_some();
                SettingsOutcome::redraw(changed)
            }
            StartPointerEvent::Pressed { position, .. } if self.text_menu.is_some() && self.field.is_some() => {
                // A press outside the field's menu only closes it.
                self.pressed = self.text_menu_hit(position);
                if self.pressed.is_none() {
                    self.text_menu = None;
                }
                SettingsOutcome::redraw(true)
            }
            StartPointerEvent::Wheel { .. } if self.text_menu.is_some() => {
                // The wheel closes the field's menu, as Windows' does.
                self.text_menu = None;
                SettingsOutcome::redraw(true)
            }
            StartPointerEvent::Released { position, .. } if self.text_menu.is_some() && self.field.is_some() => {
                match (self.pressed.take(), self.text_menu_hit(position)) {
                    (Some(Target::TextMenuRow(row)), Some(Target::TextMenuRow(released))) if row == released => {
                        self.run_text_menu_row(row)
                    }
                    _ => SettingsOutcome::redraw(true),
                }
            }
            StartPointerEvent::Pressed {
                position,
                button: StartButton::Primary,
                modifiers,
                ..
            } => {
                if self.ring_second_click(position, now) {
                    self.pressed = None;
                    return SettingsOutcome::unchanged();
                }
                self.note_press_shift(modifiers.shift);
                self.modules_note_press(modifiers, position);
                if let Some(outcome) = self.modules_double_after_reflow(modifiers, now, position) {
                    return outcome;
                }
                match self.field_press(position, modifiers.shift, now) {
                    Some(outcome) => outcome,
                    None => self.pointer_pressed(position),
                }
            }
            StartPointerEvent::Released {
                position,
                button: StartButton::Secondary,
                ..
            } if self.is_modules_history() => self.modules_menu_at(position),
            StartPointerEvent::Released {
                position,
                button: StartButton::Secondary,
                ..
            } => self.field_menu_at(position, now),
            StartPointerEvent::Released {
                button: StartButton::Primary,
                ..
            } if self.text_pointer.release() => SettingsOutcome::unchanged(),
            StartPointerEvent::Released {
                position,
                button: StartButton::Primary,
                ..
            } => self.pointer_released(position, now),
            StartPointerEvent::Wheel { delta, .. } if self.is_converter() => self.converter_wheel(delta as f32 / 120.0),
            StartPointerEvent::Wheel { delta, .. } if self.is_modules_history() => self.modules_wheel(delta as f32 / 120.0),
            StartPointerEvent::Wheel { delta, .. } if self.ring_sheet_open() => self.scroll_ring_sheet(delta as f32 / 120.0),
            // The wheel scrolls the rail's list while the pointer is over it.
            StartPointerEvent::Wheel { delta, .. } if self.pointer_over(self.regions().rail) => {
                // How far the list goes, on the device pixels it was drawn on.
                let before = self.rail_scroll;
                let limit = list_scroll_limit(&self.listed_pages(), self.size.height).min(self.rail_limit);
                self.rail_scroll = (self.rail_scroll - delta as f32 / 120.0 * NOTCH).clamp(0.0, limit);
                SettingsOutcome::redraw(self.rail_scroll != before)
            }
            StartPointerEvent::Wheel { delta, .. } => {
                let before = self.scroll;
                self.scroll = (self.scroll - delta as f32 / 120.0 * NOTCH)
                    .clamp(0.0, self.scroll_limit())
                    .round();
                SettingsOutcome::redraw(self.scroll != before)
            }
            StartPointerEvent::CaptureLost => {
                self.band.drag = None;
                self.text_pointer.release();
                let changed = self.pressed.take().is_some() | self.ring_drag_cancel();
                self.seed_cancel()
                    .or_else(|| self.crop_cancel())
                    .unwrap_or(SettingsOutcome::redraw(changed))
            }
            _ => SettingsOutcome::unchanged(),
        }
    }

    /// Whether the pointer last moved inside `region`.
    fn pointer_over(&self, region: LogicalRect) -> bool {
        self.pointer_at.is_some_and(|at| region.contains(at))
    }

    /// The target under `point`, read only in the region the point is in.
    pub(in crate::ui) fn hit_at(&self, point: LogicalPoint) -> Option<Target> {
        if let Some(target) = self.text_menu_hit(point) {
            return Some(target);
        }
        let regions = self.regions();
        let in_region = |target: &Target| {
            let region = match target {
                Target::Caption(_) | Target::Back | Target::Undo | Target::Redo => regions.title,
                Target::History(crate::ui::hexpick::HistoryTarget::Pin) => regions.title,
                Target::History(history) if !history.in_list() => {
                    LogicalRect { left: 0.0, top: 0.0, right: self.size.width, bottom: self.size.height }
                }
                target if in_sheet(*target) => LogicalRect { left: 0.0, top: 0.0, right: self.size.width, bottom: self.size.height },
                Target::Update(_) if self.is_update_window() => regions.status,
                Target::Search | Target::Nav(_) | Target::Fold(_) => regions.rail,
                Target::Crumb(_) | Target::HeaderAction => regions.header,
                Target::StatusAction | Target::GuardKeep | Target::GuardRevert | Target::TrialKeep | Target::Done => {
                    regions.status
                }
                _ => regions.viewport,
            };
            region.contains(point)
        };
        self.hits
            .iter()
            .find(|(bounds, target)| bounds.contains(point) && in_region(target))
            .map(|(_, target)| *target)
    }

    fn pointer_moved(&mut self, position: LogicalPoint, now: Instant) -> SettingsOutcome {
        self.pointer_at = Some(position);
        if let Some(outcome) = self.ring_drag_move(position, now).or_else(|| self.field_drag(position)) {
            return outcome;
        }
        if let Some(outcome) = self.converter_thumb_drag(position) {
            return outcome;
        }
        if let Some(outcome) = self.modules_thumb_drag(position) {
            return outcome;
        }
        if self.pressed == Some(Target::Scrollbar) {
            self.scroll = self.thumb_drag_scroll(position.y);
            return SettingsOutcome::redraw(true);
        }
        if self.colours.drag.is_some() {
            return self.seed_follow(position).unwrap_or(SettingsOutcome::unchanged());
        }
        if self.colours.start_button.drag.is_some() {
            return self.crop_follow(position).unwrap_or(SettingsOutcome::unchanged());
        }
        if let Some(drag) = self.band.drag.as_mut() {
            drag.y = position.y;
            if !drag.lifted && (drag.y - drag.pressed_y).abs() >= LIFT_DISTANCE {
                drag.lifted = true;
            }
            return SettingsOutcome::redraw(drag.lifted);
        }
        let hover = self.hit_at(position);
        let changed = hover != self.hover;
        self.hover = hover;
        SettingsOutcome::redraw(changed)
    }

    fn pointer_pressed(&mut self, position: LogicalPoint) -> SettingsOutcome {
        self.fresh = false;
        let target = self.hit_at(position);
        self.focus_visible = false;
        self.pressed = target;
        if target == Some(Target::Scrollbar) {
            self.thumb_grab_at(position.y);
        }
        // A city the place field narrows to keeps the field and what it
        // holds until the click lands, so the city pressed stays in place.
        let on_field = matches!(target, Some(Target::Search | Target::Field(_) | Target::Line(RowId::WorldCities, _)));
        let applied = if on_field { None } else { self.leave_field() };
        self.ring_drag_press(target, position);
        if let Some(Target::BandRow(index)) = target {
            // An item's line lifts; an icon moves with its tools.
            let lifts = matches!(self.model.band.get(index), Some(line) if line.place().is_some_and(|(_, icon)| icon.is_none()));
            if lifts && !self.band_locked() {
                self.band.drag = Some(BandDrag {
                    from: index,
                    pressed_y: position.y,
                    y: position.y,
                    lifted: false,
                });
            }
        }
        if target.is_some_and(Target::takes_focus) {
            self.focus = target;
        }
        self.converter_settle_press_focus();
        self.modules_settle_press_focus();
        let in_menu = matches!(
            target,
            Some(
                Target::BandAdd
                    | Target::BandChoice(_)
                    | Target::BandPath(_)
                    | Target::BandCascade(_)
                    | Target::BandInsert(_)
                    | Target::BandNew(_)
            )
        );
        if self.band.menu && !in_menu {
            self.close_band_menu();
        }
        if applied.is_none() {
            if let Some(outcome) = self
                .seed_press(target, position)
                .or_else(|| self.crop_press(target, position))
            {
                return outcome;
            }
        }
        match applied {
            Some(outcome) => outcome,
            None => SettingsOutcome::redraw(true),
        }
    }

    fn pointer_released(&mut self, position: LogicalPoint, now: Instant) -> SettingsOutcome {
        let pressed = self.pressed.take();
        if let Some(outcome) = self.seed_release().or_else(|| self.crop_release()).or_else(|| self.ring_drag_release(position)) {
            return outcome;
        }
        if let Some(drag) = self.band.drag.take() {
            if drag.lifted {
                return self.drop_band_drag(drag);
            }
        }
        let released = self.hit_at(position);
        match (pressed, released) {
            (Some(pressed), Some(released)) if pressed == released => self.ring_release(pressed, position, now),
            _ => SettingsOutcome::redraw(pressed.is_some()),
        }
    }

    /// A lifted line lands where it was let go.
    fn drop_band_drag(&mut self, drag: BandDrag) -> SettingsOutcome {
        let top = self
            .layout
            .row(RowId::Band)
            .map(|row| row.control.top + self.regions().viewport.top - self.scroll)
            .unwrap_or_default();
        let onto = drop_index(top, drag.y, self.model.band.len());
        match self.drop_band_line(drag.from, onto) {
            outcome if outcome.action == SettingsAction::None => SettingsOutcome::redraw(true),
            outcome => outcome,
        }
    }

    /// Scroll so `bounds` (content coordinates) shows clear of the pinned
    /// scope band, its top 80 below the viewport's top when it has to move.
    pub(in crate::ui) fn scroll_into_view(&mut self, bounds: LogicalRect) {
        let viewport = self.regions().viewport;
        let visible_top = self.scroll + self.scope_cover(bounds.top);
        let visible_bottom = self.scroll + viewport.height();
        if bounds.top < visible_top || bounds.bottom > visible_bottom {
            self.scroll = (bounds.top - 80.0).max(0.0).round();
        }
    }
}
