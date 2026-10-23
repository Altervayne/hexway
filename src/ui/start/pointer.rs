//! Start's pointer: hover follows the pointer (and in Results and All apps
//! moves the one selection the keys move too), a click is a press and a
//! release on the same control, a secondary click opens that control's menu,
//! a press outside an open menu or the power menu only closes it (the
//! account and the power button are inside their own menus), and the
//! wheel flips one page per notch on Home (never over the side panel) or
//! scrolls a list. A primary press on a tile arms a drag (`pointer_drag`),
//! which then takes the moves and the release; one on a field's text places
//! its caret (`field_input`). Hit-testing reads what was drawn last frame.

// -- Std Imports --
use std::time::{Duration, Instant};

// -- Crate Imports --
use super::{Start, StartAction, StartButton, StartOutcome, StartPointerEvent, Target};
use crate::render::LogicalPoint;

/// One wheel notch flips one page, then the wheel rests this long.
const WHEEL_PAGE_LOCK: Duration = Duration::from_millis(300);
/// Rows one wheel notch scrolls the results.
const WHEEL_ROWS: f32 = 3.0;

impl Start {
    /// Fold one pointer event into Start.
    pub fn on_pointer(&mut self, event: StartPointerEvent) -> StartOutcome {
        self.on_pointer_at(event, Instant::now())
    }

    /// Fold one pointer event into Start at `now`.
    pub(super) fn on_pointer_at(&mut self, event: StartPointerEvent, now: Instant) -> StartOutcome {
        if self.closing {
            return StartOutcome::unchanged();
        }
        if self.picker.open.is_some() {
            if let Some(outcome) = self.picker_pointer(&event) {
                return outcome;
            }
        }
        if let Some(outcome) = self.field_pointer(&event, now) {
            return outcome;
        }
        match event {
            StartPointerEvent::Moved { position }
                if self.arrange.drag.is_some() || self.arrange.press.is_some() || self.arrange.tab_drag.is_some() =>
            {
                if let Some(outcome) = self.drag_moved(position, now) {
                    if self.arrange.drag.is_some() || self.arrange.tab_drag.is_some() {
                        return outcome;
                    }
                }
            }
            StartPointerEvent::Released {
                button: StartButton::Primary,
                ..
            } if self.arrange.tab_drag.is_some() => {
                self.pressed = None;
                self.arrange.press = None;
                return match self.tab_drag_released() {
                    Some(edit) => StartOutcome::action(StartAction::Edit(edit)),
                    None => StartOutcome::redraw(true),
                };
            }
            StartPointerEvent::Released {
                position,
                button: StartButton::Primary,
                ..
            } if self.arrange.drag.is_some() => {
                self.pressed = None;
                return self
                    .drag_released(position, now)
                    .unwrap_or_else(StartOutcome::unchanged);
            }
            StartPointerEvent::CaptureLost if self.arrange.drag.is_some() => {
                self.cancel_drag(now);
                self.pressed = None;
                return StartOutcome {
                    redraw: true,
                    action: StartAction::None,
                    deadline: self.deadline(),
                };
            }
            _ => {}
        }
        let before = (self.hover, self.pressed, self.selected, self.scroll);
        let mut outcome = StartOutcome::unchanged();
        match event {
            StartPointerEvent::Moved { position } => self.hover_at(position),
            StartPointerEvent::Exited => self.hover = None,
            StartPointerEvent::CaptureLost => {
                self.pressed = None;
                self.press_began = None;
                self.hover = None;
                self.arrange.press = None;
                self.arrange.tab_drag = None;
            }
            StartPointerEvent::Pressed {
                position,
                button,
                modifiers,
                touch,
            } => {
                outcome = self.pressed_at(
                    position,
                    button,
                    modifiers.shift,
                    modifiers.control,
                    touch,
                    now,
                );
            }
            StartPointerEvent::Released {
                position,
                button,
                modifiers,
            } => {
                let hit = self.hit_test(position);
                let pressed = self.pressed.take();
                let began = self.press_began.take().unwrap_or(now);
                let press = self.arrange.press.take();
                let held = press.is_some_and(|press| press.held);
                let clicks = match hit {
                    Some(
                        Target::Tile(_)
                        | Target::Label(_)
                        | Target::AppRow(_)
                        | Target::Row(_)
                        | Target::FolderItem(_)
                        | Target::Pill(..)
                        | Target::Inner(..)
                        | Target::Account
                        | Target::NameField
                        | Target::Query,
                    ) => true,
                    _ => button == StartButton::Primary,
                };
                if clicks && !held && hit.is_some() && hit == pressed {
                    if let Some(target) = hit {
                        outcome = match button {
                            StartButton::Secondary => self.open_menu_on(Some(target), position),
                            _ if modifiers.control && self.arrange.editing => {
                                self.toggle_pick(target)
                            }
                            _ => self.activate_target(target, began),
                        };
                    }
                } else if button == StartButton::Secondary
                    && hit.is_none_or(|target| target == Target::Grid)
                    && pressed == hit
                {
                    outcome = self.open_menu_on(Some(Target::Grid), position);
                }
            }
            StartPointerEvent::Wheel { delta, .. } => outcome = self.wheel(delta, now),
        }
        let after = (self.hover, self.pressed, self.selected, self.scroll);
        if before.0 != after.0 {
            self.follow_tip(now);
        }
        if before != after {
            outcome.redraw = true;
            if self.power_menu_open || self.arrange.menu.is_some() {
                self.motion.menu_repaint();
            }
            if self.arrange.folder.is_some() {
                self.motion.overlay_changed(false);
            }
            if self.style == crate::config::BarStyle::Console || self.arrange.editing {
                self.motion.page_changed_in_place();
            }
        }
        if outcome.deadline.is_none() {
            outcome.deadline = self.deadline();
        }
        outcome
    }

    /// A press at `position`: close what it lands outside of, or press the
    /// control under it, arming a drag on a tile.
    fn pressed_at(
        &mut self,
        position: LogicalPoint,
        button: StartButton,
        shift: bool,
        control: bool,
        touch: bool,
        now: Instant,
    ) -> StartOutcome {
        let hit = self.hit_test(position);
        self.account.tip = None;
        let account_menu = self.arrange.menu.as_ref().and_then(|menu| menu.account);
        let in_context_menu = matches!(
            hit,
            Some(
                Target::ContextRow(_)
                    | Target::ContextPlate
                    | Target::ConfirmYes
                    | Target::ConfirmNo
            )
        ) || (account_menu.is_some() && hit == Some(Target::Account));
        if self.arrange.menu.is_some() && !in_context_menu {
            self.close_menu();
            if account_menu == Some(true) {
                self.focus = Some(Target::Account);
            }
            return StartOutcome::redraw(true);
        }
        let mut renamed = None;
        if self.arrange.name.is_some() && hit != Some(Target::NameField) && !in_context_menu {
            renamed = self.commit_name();
            // A size handle pressed with the field open keeps the name and
            // still sizes, in that same press.
            let sizing = matches!(hit, Some(Target::ResizeHandle(_) | Target::InnerHandle(..)));
            if let Some(action) = renamed.take_if(|_| !(sizing && button == StartButton::Primary)) {
                return StartOutcome::action(action);
            }
        }
        let in_power_menu = matches!(
            hit,
            Some(Target::MenuRow(_) | Target::ConfirmYes | Target::ConfirmNo | Target::Power)
        );
        if self.power_menu_open && !in_power_menu {
            self.power_menu_open = false;
            self.confirm = None;
            self.motion.menu_changed();
            self.pressed = None;
            return StartOutcome::redraw(true);
        }
        self.pressed = hit;
        self.press_began = Some(now);
        if button == StartButton::Primary {
            if let Some(target) = hit.filter(|_| !self.in_results()) {
                self.arm_press(target, position, touch, shift, control, now);
            }
        }
        renamed.map_or(StartOutcome::redraw(false), StartOutcome::action)
    }

    fn hover_at(&mut self, position: LogicalPoint) {
        self.pointer = Some(position);
        self.hover = self.hit_test(position);
        if let Some(Target::Row(index)) = self.hover {
            let confirming_elsewhere = self.confirm.is_some() && self.selected != Some(index);
            if !confirming_elsewhere {
                self.selected = Some(index);
            }
        }
        if let (Some(Target::ContextRow(row)), Some(menu)) =
            (self.hover, self.arrange.menu.as_mut())
        {
            menu.selected = Some(row);
        }
        self.hover_app_row();
    }

    /// The control under `position` in the last frame. The last one drawn
    /// wins, so a menu above the page answers first.
    pub(super) fn hit_test(&self, position: LogicalPoint) -> Option<Target> {
        self.hits
            .iter()
            .rev()
            .find(|(bounds, target)| match target {
                Target::RemoveBadge(_) | Target::InnerRemove(..) => super::draw::on_badge(self.style, *bounds, position),
                _ => bounds.contains(position),
            })
            .map(|(_, target)| *target)
    }

    fn wheel(&mut self, delta: i32, now: Instant) -> StartOutcome {
        // The wheel closes a field's menu, as Windows' does.
        if self.arrange.menu.as_ref().is_some_and(|menu| menu.field.is_some()) {
            self.close_menu();
            return StartOutcome::redraw(true);
        }
        if self.runs.ask.is_some() {
            return self.wheel_ask(delta);
        }
        if self.in_results() {
            let step = delta as f32 / 120.0 * WHEEL_ROWS * super::catalog::ROW_HEIGHT;
            self.scroll = (self.scroll - step).clamp(0.0, self.maximum_scroll());
            return StartOutcome::redraw(false);
        }
        if self.arrange.all_apps.is_some() {
            return self.scroll_all_apps(delta);
        }
        if self.arrange.folder.is_some() {
            return self.scroll_folder(delta);
        }
        // The side panel is not paged: the wheel over it turns nothing.
        if self.pointer.is_some_and(|at| self.geometry().side.contains(at)) {
            return StartOutcome::unchanged();
        }
        let resting = self.last_wheel.is_some_and(|last| now < last + WHEEL_PAGE_LOCK);
        if resting || delta == 0 {
            return StartOutcome::unchanged();
        }
        self.last_wheel = Some(now);
        self.flip_page(if delta < 0 { 1 } else { -1 })
    }
}
