//! What the quick ring items a setup file carries open, for a review to name:
//! read back from the records as they are written, never from what they were
//! made of.

// -- Crate Imports --
use crate::config::hives::HiveRecord;
use crate::config::ring::RingTarget;
use crate::config::settings::SettingsStore;
use crate::config::start::{Runnable, TileTarget};

/// What one item opens.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RingOpens {
    /// The name the item shows, empty when it goes by what it opens.
    pub label: String,
    pub target: RingTarget,
    /// The program an app's item runs once the app is gone.
    pub target_path: Option<String>,
    /// The name of the command, the routine or the hive it opens.
    pub named: Option<String>,
    /// The Hexway action its command runs, by its token.
    pub action: Option<String>,
}

/// What the items of `written` whose section is `wanted` open, a hive named
/// from `hives`.
pub(super) fn ring_opens(written: &SettingsStore, hives: &[HiveRecord], wanted: &dyn Fn(&str) -> bool) -> Vec<RingOpens> {
    let start = written.start();
    let name_of = |target: &RingTarget| match target {
        RingTarget::Tile(TileTarget::Command(id)) => {
            start.commands().iter().find(|command| command.id == *id).map(|command| command.name.clone())
        }
        RingTarget::Tile(TileTarget::Routine(id)) => {
            start.routines().iter().find(|routine| routine.id == *id).map(|routine| routine.name.clone())
        }
        RingTarget::Hive(id) => hives.iter().find(|hive| hive.id == *id).and_then(|hive| hive.name.clone()),
        RingTarget::Tile(_) => None,
    };
    let action_of = |target: &RingTarget| match target {
        RingTarget::Tile(TileTarget::Command(id)) => {
            start.commands().iter().find(|command| command.id == *id).and_then(|command| match &command.run {
                Runnable::Action(token) => Some(token.clone()),
                _ => None,
            })
        }
        _ => None,
    };
    let picks = written.ring().picks().filter(|(section, _)| wanted(section));
    picks
        .filter_map(|(_, pick)| {
            let target = pick.target.clone()?;
            Some(RingOpens {
                label: pick.label.clone().unwrap_or_default(),
                named: name_of(&target),
                action: action_of(&target),
                target,
                target_path: pick.target_path.clone(),
            })
        })
        .collect()
}
