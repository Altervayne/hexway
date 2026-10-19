//! The band: the chips under the search row, in the order the settings give
//! them. A chip is a Hexway action or a quick command or routine; a routine's
//! chip carries the sequence glyph. A chip whose command is gone is left out,
//! and the chips with no room sit behind a "+N" chip that opens them as a
//! menu, so none is ever dropped. Lock and Control Panel stay where a policy
//! turns them off, dimmed and inert, the reason in a tip.

// -- Crate Imports --
use super::commands::BandItem;
use super::edit::{MenuAction, MenuRow};
use super::{Start, StartAction, StartOutcome, StartRun, Target};
use crate::config::TileTarget;
use super::account::OffReason;
use super::account::account_words::off_note;
use crate::render::{Glyph, LogicalPoint};
use crate::ui::widget::QuickAction;

/// What a chip runs.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ChipRun {
    Quick(crate::ui::widget::QuickAction),
    Command(TileTarget),
}

/// One chip as drawn, with its place among the entries the settings hold.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BandChip {
    pub(super) label: String,
    pub(super) glyph: &'static Glyph,
    pub(super) run: ChipRun,
    pub(super) entry: usize,
    /// Windows turned its action off.
    pub(super) off: bool,
}

impl Start {
    /// The band's chips, in order.
    pub(super) fn band_chips(&self) -> Vec<BandChip> {
        self.runs
            .commands
            .band
            .iter()
            .filter_map(|slot| match &slot.item {
                BandItem::Action { label, action } => Some(BandChip {
                    label: label.clone(),
                    glyph: super::catalog::action_glyph(*action),
                    run: ChipRun::Quick(*action),
                    entry: slot.entry,
                    off: self.action_off(*action),
                }),
                BandItem::Command(target) => {
                    let command = self.runs.commands.find(target)?;
                    Some(BandChip {
                        label: command.name.clone(),
                        glyph: command.kind.glyph(),
                        run: ChipRun::Command(target.clone()),
                        entry: slot.entry,
                        off: false,
                    })
                }
            })
            .collect()
    }

    /// How many chips the band shows; before its first frame, all of them.
    pub(super) fn band_shown(&self) -> usize {
        let count = self.band_chips().len();
        self.runs.band_shown.map_or(count, |shown| shown.min(count))
    }

    /// The chips with no room on the band, as menu rows.
    pub(super) fn band_more_rows(&self) -> Vec<MenuRow> {
        self.band_chips()
            .into_iter()
            .enumerate()
            .skip(self.band_shown())
            .map(|(index, chip)| {
                let row = MenuRow::new(&chip.label, Some(chip.glyph), MenuAction::Activate(Target::Chip(index)));
                match chip.off {
                    true => MenuRow {
                        action: None,
                        note: Some(self.text(off_note(OffReason::TurnedOff)).to_owned()),
                        ..row
                    },
                    false => row,
                }
            })
            .collect()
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

    /// Whether the chip at `index` is one Windows turned off.
    pub(super) fn chip_off(&self, index: usize) -> bool {
        self.band_chips().get(index).is_some_and(|chip| chip.off)
    }

    /// The "+N" chip: open the rest of the band under it.
    pub(super) fn open_band_more(&mut self) -> StartOutcome {
        let anchor = self
            .hits
            .iter()
            .find(|(_, hit)| *hit == Target::ChipMore)
            .map_or(LogicalPoint { x: 0.0, y: 0.0 }, |(bounds, _)| {
                LogicalPoint {
                    x: bounds.left,
                    y: bounds.bottom,
                }
            });
        self.open_menu_on(Some(Target::ChipMore), anchor)
    }

    /// A click or Enter on the chip at `index`.
    pub(super) fn activate_chip(&mut self, index: usize) -> StartOutcome {
        match self
            .band_chips()
            .into_iter()
            .nth(index)
            .filter(|chip| !chip.off)
            .map(|chip| chip.run)
        {
            Some(ChipRun::Quick(action)) => {
                StartOutcome::action(StartAction::Run(StartRun::Quick(action)))
            }
            Some(ChipRun::Command(target)) => self.run_command(&target),
            None => StartOutcome::unchanged(),
        }
    }
}
