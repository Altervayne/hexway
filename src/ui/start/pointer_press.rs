//! Start's pointer press: a press at a point closes what it lands outside of
//! (a menu, a name being typed, the power menu), or presses the control under
//! it, arming a drag on a tile.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::{Start, StartButton, StartOutcome, Target};
use crate::render::LogicalPoint;

impl Start {
    /// A press at `position`: close what it lands outside of, or press the
    /// control under it, arming a drag on a tile.
    pub(super) fn pressed_at(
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
                    | Target::CascadeRow(_)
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
}
