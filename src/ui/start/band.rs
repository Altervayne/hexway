//! The band: the chips under the search row, in the order the settings give
//! them. A chip is a Hexway action or a quick command or routine; a routine's
//! chip carries the sequence glyph. A chip whose command is gone is left out.

// -- Crate Imports --
use super::commands::BandItem;
use super::{Start, StartAction, StartOutcome, StartRun};
use crate::config::TileTarget;
use crate::render::Glyph;

/// What a chip runs.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum ChipRun {
    Quick(crate::ui::widget::QuickAction),
    Command(TileTarget),
}

/// One chip as drawn.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct BandChip {
    pub(super) label: String,
    pub(super) glyph: &'static Glyph,
    pub(super) run: ChipRun,
}

impl Start {
    /// The band's chips, in order.
    pub(super) fn band_chips(&self) -> Vec<BandChip> {
        self.runs
            .commands
            .band
            .iter()
            .filter_map(|item| match item {
                BandItem::Action { label, action } => Some(BandChip {
                    label: label.clone(),
                    glyph: super::catalog::action_glyph(*action),
                    run: ChipRun::Quick(*action),
                }),
                BandItem::Command(target) => {
                    let command = self.runs.commands.find(target)?;
                    Some(BandChip {
                        label: command.name.clone(),
                        glyph: command.kind.glyph(),
                        run: ChipRun::Command(target.clone()),
                    })
                }
            })
            .collect()
    }

    /// A click or Enter on the chip at `index`.
    pub(super) fn activate_chip(&mut self, index: usize) -> StartOutcome {
        match self
            .band_chips()
            .into_iter()
            .nth(index)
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
