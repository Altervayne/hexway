//! The side panel as the settings window lists it: its items as lines, each
//! entry named with what it runs, and what "+ Add" offers in each cascade,
//! Windows' places and the tools, then the quick commands and routines, each
//! one the panel does not hold. An action that ends the session never lists
//! as runnable, and a record gone (an Undo in Start can take one the list
//! still names) is named "Unavailable", never by its id: Start leaves both
//! off, and Remove takes them out.

// -- Crate Imports --
use super::super::AppState;
use super::super::command_content::builtin_label;
use super::super::routines::plan::action_named;
use super::{SIDE_PLACES, SIDE_TOOLS};
use crate::config::{BandEntry, TileTarget, ends_session};
use crate::locale::TextKey;
use crate::ui::{BandCascade, BandChoice, BandLine, BandOffer, SideTarget, band_lines};

/// What a quick command or routine the panel names, gone from the settings,
/// is called: as a tile whose target went.
const GONE: TextKey = TextKey::new("name.unavailable");

impl AppState {
    /// The side panel's lines and what "+ Add" offers, for the settings
    /// window.
    pub(in crate::app::state) fn settings_side(&self) -> (Vec<BandLine>, Vec<BandOffer>) {
        let items = &self.settings.effective.start_side_items;
        let lines = band_lines(items, &|entry| self.band_choice(entry));
        let records = self.settings.session.store().start();
        let builtins = [(BandCascade::Places, &SIDE_PLACES[..]), (BandCascade::Tools, &SIDE_TOOLS[..])]
            .into_iter()
            .flat_map(|(cascade, tokens)| {
                tokens.iter().map(move |token| (cascade, BandEntry::Builtin((*token).to_owned())))
            })
            .filter(|(_, entry)| self.is_offered(entry) && self.side_target(entry).is_some());
        let commands = records
            .commands()
            .iter()
            .map(|command| (BandCascade::QuickCommands, BandEntry::Command(command.id.clone())));
        let routines = records
            .routines()
            .iter()
            .map(|routine| (BandCascade::Routines, BandEntry::Routine(routine.id.clone())));
        let held = |entry: &BandEntry| items.iter().any(|item| item.entries().contains(entry));
        let offers = builtins
            .chain(commands)
            .chain(routines)
            .filter(|(_, entry)| !held(entry))
            .map(|(cascade, entry)| BandOffer {
                cascade,
                choice: self.band_choice(&entry),
            })
            .collect();
        (lines, offers)
    }

    /// A side panel entry as the settings window lists it.
    fn band_choice(&self, entry: &BandEntry) -> BandChoice {
        let records = self.settings.session.store().start();
        let copy_label = match entry {
            BandEntry::Builtin(token) if action_named(token).is_some() => {
                builtin_label(token).map(|(name, _)| name)
            }
            _ => None,
        };
        let gone = (self.catalog().text(GONE).to_owned(), None);
        let (label, item) = match entry {
            // An action that ends the session is never an item: it lists as
            // one this build cannot run.
            BandEntry::Builtin(token) if ends_session(token) => (entry.text(), None),
            BandEntry::Builtin(token) => match (action_named(token), copy_label) {
                (Some(action), Some(name)) => {
                    let label = self.catalog().text(name).to_owned();
                    let item = SideTarget::Action {
                        label: label.clone(),
                        action,
                    };
                    (label, Some(item))
                }
                _ => (entry.text(), None),
            },
            BandEntry::Command(id) => {
                match records.commands().iter().find(|command| command.id == *id) {
                    Some(command) => (
                        command.name.clone(),
                        Some(SideTarget::Command(TileTarget::Command(id.clone()))),
                    ),
                    None => gone,
                }
            }
            BandEntry::Routine(id) => {
                match records.routines().iter().find(|routine| routine.id == *id) {
                    Some(routine) => (
                        routine.name.clone(),
                        Some(SideTarget::Command(TileTarget::Routine(id.clone()))),
                    ),
                    None => gone,
                }
            }
            BandEntry::Unreadable(text) => (text.clone(), None),
        };
        // A record gone is named as a tile whose target went: never its id.
        let gone_record = matches!(entry, BandEntry::Command(_) | BandEntry::Routine(_)) && item.is_none();
        BandChoice {
            entry: entry.clone(),
            label,
            copy_label: if gone_record { Some(GONE) } else { copy_label },
            item,
        }
    }
}
