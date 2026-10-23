//! What the side panel's items are and do: each one's name and glyph (a
//! Hexway action's own, or its quick command's or routine's record's), a
//! quick command's line, and whether Windows turned its action off (Lock,
//! Control Panel), which leaves it shown, dimmed and inert, a click saying
//! why. A click or Enter runs an item, never in edit mode; "+N" opens the
//! items with no room as a menu; an item's own menu offers what its target
//! offers as a tile. Where each control's hover veil sits, and what its tip
//! says, live here too.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::account::OffReason;
use super::account::account_words::off_note;
use super::commands::{SideSlot, SideTarget};
use super::edit::{MenuAction, MenuRow};
use super::side_panel::{SideLayout, icon_cell, side_layout};
use super::start_menu_copy::OPEN;
use super::{Start, StartAction, StartOutcome, StartRun, Target};
use crate::render::{Glyph, LogicalPoint, LogicalRect};
use crate::ui::copy::builtin_name;
use crate::ui::glyphs::glyph_edit;
use crate::ui::widget::QuickAction;

/// What a side panel target shows: its name, its glyph, a quick command's
/// line, and whether Windows turned it off.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SideFace {
    pub(super) label: String,
    pub(super) glyph: &'static Glyph,
    pub(super) line: Option<String>,
    pub(super) off: bool,
}

impl Start {
    /// The panel's items as this frame shows them.
    pub(super) fn side_layout(&self) -> SideLayout {
        side_layout(&self.runs.commands.side, self.size.height)
    }

    /// What `target` shows; `None` for a quick command or routine gone.
    pub(super) fn side_face(&self, target: &SideTarget) -> Option<SideFace> {
        Some(match target {
            SideTarget::Action { label, action } => SideFace {
                label: label.clone(),
                glyph: super::catalog::action_glyph(*action),
                line: None,
                off: self.action_off(*action),
            },
            SideTarget::Command(command) => {
                let command = self.runs.commands.find(command)?;
                SideFace {
                    label: command.name.clone(),
                    glyph: command.kind.glyph(),
                    line: (command.kind != super::CommandKind::Routine).then(|| command.line.clone()),
                    off: false,
                }
            }
        })
    }

    /// The target a side panel control names: an action row's, or an icon's.
    pub(super) fn side_target(&self, target: Target) -> Option<SideTarget> {
        match (target, &self.runs.commands.side) {
            (Target::SideItem(index), side) => match side.get(index)? {
                SideSlot::Action(target) => Some(target.clone()),
                _ => None,
            },
            (Target::SideIcon(index, entry), side) => match side.get(index)? {
                SideSlot::Icons(entries) => entries.get(entry).cloned(),
                _ => None,
            },
            _ => None,
        }
    }

    /// Whether a policy turns `action` off: Lock, and Control Panel.
    pub(super) fn action_off(&self, action: QuickAction) -> bool {
        let sessions = &self.account.view.sessions;
        match action {
            QuickAction::Lock => sessions.lock.is_some(),
            QuickAction::ControlPanel => sessions.control_panel.is_some(),
            _ => false,
        }
    }

    /// A click or Enter on an item: run it; an off one says why instead, and
    /// nothing runs in edit mode.
    pub(super) fn activate_side(&mut self, target: Target) -> StartOutcome {
        if self.arrange.editing {
            return StartOutcome::unchanged();
        }
        let Some(side) = self.side_target(target) else {
            return StartOutcome::unchanged();
        };
        if self.side_face(&side).is_some_and(|face| face.off) {
            self.say(self.text(off_note(OffReason::TurnedOff)).to_owned(), Instant::now());
            return StartOutcome::redraw(true);
        }
        match side {
            SideTarget::Action { action, .. } => StartOutcome::action(StartAction::Run(StartRun::Quick(action))),
            SideTarget::Command(command) => self.run_command(&command),
        }
    }

    /// "+N": the items with no room, as menu rows, an icon row's one by one.
    pub(super) fn side_more_rows(&self) -> Vec<MenuRow> {
        let Some(more) = self.side_layout().more else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for (index, item) in self.runs.commands.side.iter().enumerate().skip(more.from) {
            let targets: Vec<(Target, &SideTarget)> = match item {
                SideSlot::Action(target) => vec![(Target::SideItem(index), target)],
                SideSlot::Icons(entries) => entries
                    .iter()
                    .enumerate()
                    .map(|(entry, target)| (Target::SideIcon(index, entry), target))
                    .collect(),
                SideSlot::Divider => Vec::new(),
            };
            for (control, target) in targets {
                let Some(face) = self.side_face(target) else {
                    continue;
                };
                let row = MenuRow::new(&face.label, Some(face.glyph), MenuAction::Activate(control));
                rows.push(match face.off {
                    true => MenuRow {
                        action: None,
                        note: Some(self.text(off_note(OffReason::TurnedOff)).to_owned()),
                        ..row
                    },
                    false => row,
                });
            }
        }
        rows
    }

    /// Open "+N"'s menu at its row.
    pub(super) fn open_side_more(&mut self) -> StartOutcome {
        let anchor = self
            .hits
            .iter()
            .find(|(_, hit)| *hit == Target::SideMore)
            .map_or(LogicalPoint { x: 0.0, y: 0.0 }, |(bounds, _)| LogicalPoint {
                x: bounds.left,
                y: bounds.bottom,
            });
        self.open_menu_on(Some(Target::SideMore), anchor)
    }

    /// An item's own menu: a routine's or quick command's rows (Run, Stop
    /// routine while it runs, its editor); a Hexway action's Open, and
    /// Terminal's run as administrator.
    pub(super) fn side_item_rows(&self, control: Target) -> Vec<MenuRow> {
        let Some(target) = self.side_target(control) else {
            return Vec::new();
        };
        if self.side_face(&target).is_none_or(|face| face.off) {
            return Vec::new();
        }
        let mut rows = match &target {
            SideTarget::Command(command) => self.record_rows(command, MenuAction::Activate(control)),
            SideTarget::Action { action, .. } => {
                let mut rows = vec![MenuRow::new(self.text(OPEN), Some(&glyph_edit::EXTERNAL), MenuAction::Activate(control))];
                if *action == QuickAction::Terminal {
                    let admin = QuickAction::TerminalAdmin;
                    let label = self.catalog.text(builtin_name("terminal_admin").unwrap_or(OPEN));
                    let run = MenuAction::Run(StartRun::Quick(admin));
                    rows.push(MenuRow::new(label, Some(super::catalog::action_glyph(admin)), run));
                }
                rows
            }
        };
        rows.iter_mut().for_each(|row| row.separated = false);
        rows
    }

    /// Where a side panel control's veil goes: an item's row, an icon's 40
    /// cell (its hit is the whole 48 slot), the account's plate, Gear and
    /// Power; none for an item Windows turned off, which is inert.
    pub(super) fn side_veil(&self, target: Target) -> Option<LogicalRect> {
        let left = self.geometry().side.left;
        match target {
            Target::SideIcon(index, entry) => {
                let off = self.side_face(&self.side_target(target)?)?.off;
                let place = self.side_layout().slots.into_iter().find(|slot| slot.index == index)?;
                let cell = icon_cell(place.top, entry);
                (!off).then_some(LogicalRect {
                    left: left + cell.left,
                    right: left + cell.right,
                    ..cell
                })
            }
            Target::SideItem(_) if self.side_face(&self.side_target(target)?)?.off => None,
            Target::SideItem(_) | Target::SideMore | Target::Account | Target::Gear | Target::Power => {
                Some(self.hits.iter().find(|(_, hit)| *hit == target)?.0)
            }
            _ => None,
        }
    }

    /// What a tip over a side panel control says: an icon's name, an action
    /// row's whole name when it is trimmed, a quick command's line, an off
    /// item's reason.
    pub(super) fn side_tip_lines(&self, control: Target) -> Option<Vec<String>> {
        let face = self.side_face(&self.side_target(control)?)?;
        let trimmed = self.side_trimmed.contains(&control);
        let wanted = matches!(control, Target::SideIcon(..)) || trimmed || face.line.is_some() || face.off;
        if !wanted {
            return None;
        }
        let mut lines = vec![face.label];
        lines.extend(face.line);
        if face.off {
            lines.push(self.text(off_note(OffReason::TurnedOff)).to_owned());
        }
        Some(lines)
    }
}
