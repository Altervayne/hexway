//! What the side panel's items are and do: each one's name and glyph (a
//! Hexway action's own, or its quick command's or routine's record's), a
//! quick command's line, and whether Windows turned its action off (Lock,
//! Control Panel), which leaves it shown, dimmed and inert, a click saying
//! why. While a recording runs, the Snip item carries a red dot and its tip
//! says its click stops it. A click or Enter runs an item, never in edit
//! mode; "+N" opens the items with no room as a menu. Where each control's
//! hover veil sits, and what its tip says, live here too.

// -- Std Imports --
use std::time::Instant;

// -- Crate Imports --
use super::account::OffReason;
use super::account_head::HeadGeometry;
use super::account::account_words::off_note;
use super::commands::{SideSlot, SideTarget};
use super::edit::{MenuAction, MenuRow};
use super::side_panel::{SideLayout, icon_cell, side_layout};
use super::{Start, StartAction, StartOutcome, StartRun, Target};
use crate::render::{Glyph, LogicalPoint, LogicalRect};
use crate::ui::copy::RECORD_CLICK_TO_STOP;
use crate::ui::widget::QuickAction;

/// What a side panel target shows: its name, its glyph, a quick command's
/// line, whether Windows turned it off, and, on the Snip item, whether a
/// recording runs, which its red dot shows and its click stops.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct SideFace {
    pub(super) label: String,
    pub(super) glyph: &'static Glyph,
    pub(super) line: Option<String>,
    pub(super) off: bool,
    pub(super) recording: bool,
}

impl Start {
    /// Whether a recording runs, for the Snip item's red dot. Reports
    /// whether that changed.
    pub fn set_recording(&mut self, recording: bool) -> bool {
        let changed = recording != self.runs.recording;
        self.runs.recording = recording;
        changed
    }

    /// The panel's items as this frame shows them.
    pub(super) fn side_layout(&self) -> SideLayout {
        side_layout(&self.runs.commands.side, self.size.height, self.account_head().items_top)
    }

    /// The account head's geometry for the layout drawn.
    pub(super) fn account_head(&self) -> HeadGeometry {
        let side_left = self.geometry().side.left;
        HeadGeometry::of(self.account.layout, self.account.notch_size, side_left, self.size.height)
    }

    /// What `target` shows; `None` for a quick command or routine gone.
    pub(super) fn side_face(&self, target: &SideTarget) -> Option<SideFace> {
        Some(match target {
            SideTarget::Action { label, action } => SideFace {
                label: label.clone(),
                glyph: super::catalog::action_glyph(*action),
                line: None,
                off: self.action_off(*action),
                recording: *action == QuickAction::Snip && self.runs.recording,
            },
            SideTarget::Command(command) => {
                let command = self.runs.commands.find(command)?;
                SideFace {
                    label: command.name.clone(),
                    glyph: self.runs.commands.glyph(command),
                    line: (command.kind != super::CommandKind::Routine).then(|| command.line.clone()),
                    off: false,
                    recording: false,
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

    /// A click or Enter on an item: run it; an off one says why instead. In
    /// edit mode nothing runs: a click takes the focus to it.
    pub(super) fn activate_side(&mut self, target: Target) -> StartOutcome {
        if self.arrange.editing {
            self.focus = Some(target);
            return StartOutcome::redraw(true);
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

    /// "+N": the items with no room, as menu rows, an icon row's one by one;
    /// in edit mode each opens its own item's menu, and none runs.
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
                if self.arrange.editing {
                    rows.push(MenuRow::new(&face.label, Some(face.glyph), MenuAction::ItemMenu(control)));
                    continue;
                }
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
            Target::SideItem(_) | Target::SideMore | Target::SideAdd | Target::Account | Target::Gear | Target::Power => {
                Some(self.hits.iter().find(|(_, hit)| *hit == target)?.0)
            }
            _ => None,
        }
    }

    /// What a tip over a side panel control says: an icon's name, an action
    /// row's whole name when it is trimmed, a quick command's line, an off
    /// item's reason; the Snip item, while a recording runs, that its click
    /// stops it.
    pub(super) fn side_tip_lines(&self, control: Target) -> Option<Vec<String>> {
        let face = self.side_face(&self.side_target(control)?)?;
        if face.recording {
            return Some(vec![self.text(RECORD_CLICK_TO_STOP).to_owned()]);
        }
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use crate::ui::QuickAction;
    use crate::ui::start::commands::{SideSlot, SideTarget};
    use crate::ui::start::start_tests::opened;
    use crate::ui::start::{StartAction, StartRun, Target};

    #[test]
    fn the_snip_item_carries_the_red_dot_while_a_recording_runs_and_its_click_stops_it() {
        let mut start = opened(Vec::new());
        let snip = SideTarget::Action { label: "Snip".to_owned(), action: QuickAction::Snip };
        let lock = SideTarget::Action { label: "Lock".to_owned(), action: QuickAction::Lock };
        start.runs.commands.side = vec![SideSlot::Icons(vec![lock.clone(), snip.clone()]), SideSlot::Action(snip.clone())];
        assert!(!start.side_face(&snip).expect("a face").recording);
        assert_eq!(start.side_tip_lines(Target::SideIcon(0, 1)), Some(vec!["Snip".to_owned()]));
        assert!(start.set_recording(true), "a change");
        assert!(!start.set_recording(true), "no change");
        assert!(start.side_face(&snip).expect("a face").recording);
        assert!(!start.side_face(&lock).expect("a face").recording, "only the Snip item");
        for control in [Target::SideIcon(0, 1), Target::SideItem(1)] {
            assert_eq!(start.side_tip_lines(control), Some(vec!["Recording. Click to stop.".to_owned()]), "{control:?}");
            let clicked = start.activate_side(control);
            assert_eq!(clicked.action, StartAction::Run(StartRun::Quick(QuickAction::Snip)), "the click goes to Hexsnap, which stops it");
        }
        assert!(start.set_recording(false));
        assert!(!start.side_face(&snip).expect("a face").recording, "the dot goes with the recording");
    }
}
