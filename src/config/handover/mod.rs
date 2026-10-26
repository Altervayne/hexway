//! Handing `config.ini` over to Hexway's own settings: every key it sets with
//! a valid value is copied into `settings.ini` as written, and each launcher's
//! tile becomes an ordinary tile opening the same path, where it shows, with
//! the launcher it came from noted. One step; the file is renamed only after
//! the step is saved (`file_names`), and only when the result looks the same
//! (`same_settings`, `same_start`). A `config.ini` that sets a screen's own bar is
//! not handed over: those settings stay with their file. A launcher a tile
//! already notes it came from was handed over before (a handover whose
//! rename never ran): it is not copied twice, and its locked tile, where the
//! file holds one, goes in the step.

// Submodules.
mod file_names;
#[cfg(test)]
mod handover_tests;
mod same;

// -- Crate Imports --
use super::config_file::ConfigFile;
use super::lock_lines::LockLine;
use super::settings::{SettingsStore, StoreOperation, older_name_removal};
use super::start::{IdSource, launcher_tile_operations};

pub use file_names::{BEFORE_HANDOVER, dated_name, numbered_name};
pub use same::{same_settings, same_start};

/// What a handover copies, as operations, and what it counts.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handover {
    pub operations: Vec<StoreOperation>,
    /// The keys copied into `settings.ini`.
    pub keys: usize,
    /// The launchers whose tiles became ordinary tiles, by tile section.
    pub tiles: Vec<String>,
    /// The launchers handed over before, by section in lower case.
    pub already: Vec<String>,
}

/// Why a handover was not offered or made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandoverRefusal {
    /// `config.ini` sets nothing that could move.
    NothingToHand,
    /// `config.ini` sets a screen's own bar.
    ScreenSections,
}

/// What handing `config_file` over writes into `store`: each of `locks`, the
/// keys `config.ini` sets with a valid value, and each launcher's tile.
pub fn plan_handover(
    store: &SettingsStore,
    config_file: &ConfigFile,
    locks: &[LockLine],
    source: &mut dyn IdSource,
    held_ids: &[String],
) -> Result<Handover, HandoverRefusal> {
    if !config_file.screens.is_empty() {
        return Err(HandoverRefusal::ScreenSections);
    }
    let launchers = &config_file.launcher.entries;
    if locks.is_empty() && launchers.is_empty() {
        return Err(HandoverRefusal::NothingToHand);
    }
    // Each lock is written under the key's name now, its older name taken out.
    let mut operations: Vec<StoreOperation> = locks
        .iter()
        .flat_map(|lock| {
            let set = StoreOperation::SetKey {
                section: lock.key.section().to_owned(),
                key: lock.key.name().to_owned(),
                value: lock.value.clone(),
            };
            std::iter::once(set).chain(older_name_removal(lock.key))
        })
        .collect();
    let already = handed_over(store);
    let fresh: Vec<_> = launchers
        .iter()
        .filter(|launcher| !already.contains(&launcher.section_name.to_ascii_lowercase()))
        .cloned()
        .collect();
    let (tile_operations, tiles) =
        launcher_tile_operations(store.start(), &fresh, source, held_ids);
    operations.extend(tile_operations);
    let locked = store.record_keys(&|name| name.to_ascii_lowercase().starts_with("tile."));
    for (section, keys) in locked {
        let target = keys.iter().find(|(key, _)| key == "target");
        let launcher = target.and_then(|(_, value)| {
            let head = value.get(..7)?;
            head.eq_ignore_ascii_case("config:")
                .then(|| value[7..].to_ascii_lowercase())
        });
        if launcher.is_some_and(|launcher| already.contains(&launcher)) {
            operations.push(StoreOperation::RemoveRecord { section });
        }
    }
    Ok(Handover {
        keys: locks.len(),
        operations,
        tiles,
        already,
    })
}

/// How many of the lines of `config.ini`, as `bytes`, a handover leaves
/// behind in the renamed file: each one its reader reports, an unknown
/// section or key or a value it cannot read.
pub fn left_behind(bytes: &[u8]) -> usize {
    let Ok(text) = super::decode::decode(bytes) else {
        return 0;
    };
    let mut diagnostics = Vec::new();
    let document = super::ini::parse(&text, &mut diagnostics);
    super::mapping::map_document(&document, &mut diagnostics);
    diagnostics.len()
}

/// The launchers a tile notes it came from, by section in lower case.
fn handed_over(store: &SettingsStore) -> Vec<String> {
    let tiles = store.record_keys(&|name| name.to_ascii_lowercase().starts_with("tile."));
    tiles
        .into_iter()
        .flat_map(|(_, keys)| keys)
        .filter(|(key, _)| key == "migrated_from")
        .map(|(_, value)| value.trim().to_ascii_lowercase())
        .collect()
}
