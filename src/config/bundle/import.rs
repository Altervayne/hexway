//! Reading a setup file into one step. A file that does not read, is over
//! the size cap, holds more records than the limits, is not a setup, or comes
//! from a newer Hexway is refused before anything is planned. The Look and
//! Bar parts become the setup's own, keys it does not set taken out; its
//! shortcuts are screened like a chord pressed in the capture box and left
//! out, listed, when Windows keeps them, apps rely on them or another of
//! Hexway's shortcuts holds them (`import_chords`); its records arrive with
//! fresh ids (`import_records`). Nothing here writes trust: what an import
//! brings asks before its first run, saying where it came from.

// -- Crate Imports --
use super::import_chords::{ChordHolder, ChordScreen, HeldChord};
use super::import_records::plan_records;
use super::{BUNDLE_CAP, BUNDLE_SCHEMA, BundlePart, RECORD_LIMITS, SECTION_LIMIT, STAYS_LOCAL, key_part};
use crate::config::decode::decode;
use crate::config::ini::{IniDocument, parse};
use crate::config::look::SettingKey;
use crate::config::settings::{SettingsStore, StoreOperation, older_name_removal};
use crate::config::start::{IdSource, Runnable};

/// How a setup's Start pages arrive: after the person's, or in place of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ImportMode {
    #[default]
    AddPages,
    ReplacePages,
}

/// What an import leaves out, for the preview to list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LeftOut {
    /// A shortcut meant for `meant_for`, refused, or held by `held_by`.
    Chord {
        meant_for: ChordHolder,
        chord: String,
        held_by: Option<ChordHolder>,
    },
    /// Records naming what the file does not hold or a hive, or that cannot
    /// run as written, with what holds them.
    Unresolved(usize),
    /// Apps and paths the person's Start or bar already has.
    AlreadyThere(usize),
    /// Records and keys this build does not import: of a part the file does
    /// not list, of an unknown class, hidden apps and hives.
    NotCarried(usize),
    /// Records whose picture is not a whole PNG within the cap, or is not
    /// in the file: they keep their app's icon.
    Pictures(usize),
}

/// What importing a setup file does, as one step's operations, what it
/// counts, the pictures it writes first, and what it leaves out.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportPlan {
    pub operations: Vec<StoreOperation>,
    pub pages: usize,
    pub tiles: usize,
    pub commands: usize,
    pub routines: usize,
    pub pins: usize,
    pub presets: usize,
    pub app_icons: usize,
    pub tray_icons: usize,
    /// Look, bar and shortcut keys set or taken out.
    pub settings: usize,
    /// Each picture to store, by the name its records give it, with its
    /// bytes.
    pub pictures: Vec<(String, Vec<u8>)>,
    /// What each imported command and routine step runs, in full.
    pub runs: Vec<Runnable>,
    pub left_out: Vec<LeftOut>,
    /// What of the person's Start goes when the file's pages replace theirs.
    pub removes: Removed,
}

/// The person's pages and tiles a replacing import takes out, the tiles a
/// handover wrote among them, and the first tiles when only those show.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Removed {
    pub pages: usize,
    pub tiles: usize,
    pub handed_over: usize,
}

impl ImportPlan {
    /// How many records, keys and pictures were left out.
    #[cfg(test)]
    pub fn left_out_count(&self) -> usize {
        self.left_out
            .iter()
            .map(|left| match left {
                LeftOut::Chord { .. } => 1,
                LeftOut::Unresolved(count)
                | LeftOut::AlreadyThere(count)
                | LeftOut::NotCarried(count)
                | LeftOut::Pictures(count) => *count,
            })
            .sum()
    }

    /// Take in what `other`, a plan of one record, left out.
    pub(super) fn absorb(&mut self, other: ImportPlan) {
        for left in other.left_out {
            match left {
                LeftOut::Unresolved(count) => self.leave_out(LeftOut::Unresolved, count),
                LeftOut::AlreadyThere(count) => self.leave_out(LeftOut::AlreadyThere, count),
                LeftOut::NotCarried(count) => self.leave_out(LeftOut::NotCarried, count),
                LeftOut::Pictures(count) => self.leave_out(LeftOut::Pictures, count),
                chord => self.left_out.push(chord),
            }
        }
    }

    /// Count `count` more of one kind left out.
    pub(super) fn leave_out(&mut self, kind: fn(usize) -> LeftOut, count: usize) {
        if count == 0 {
            return;
        }
        let probe = kind(0);
        let found = self
            .left_out
            .iter_mut()
            .find(|left| std::mem::discriminant(*left) == std::mem::discriminant(&probe));
        match found {
            Some(
                LeftOut::Unresolved(held)
                | LeftOut::AlreadyThere(held)
                | LeftOut::NotCarried(held)
                | LeftOut::Pictures(held),
            ) => *held += count,
            _ => self.left_out.push(kind(count)),
        }
    }
}

/// Why a setup file was not imported.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportRefusal {
    /// It does not read as text, or is over the size cap.
    Unreadable,
    /// It holds no `[export]` section: not a setup file.
    NotASetup,
    /// A newer Hexway wrote it.
    NewerSchema,
    /// It holds more records of a class than an import takes: the class's
    /// place in `RECORD_LIMITS` (past the end for every record), and the
    /// most it takes.
    TooMany(usize, usize),
    /// It holds nothing this build imports.
    Empty,
}

/// What an import is planned against besides the person's file: where fresh
/// ids come from, the ids no record may take (`trust.ini`'s among them), the
/// chords the person's shortcuts hold, and how Start's pages arrive.
pub struct ImportContext<'a> {
    pub source: &'a mut dyn IdSource,
    pub held_ids: &'a [String],
    pub chords: &'a [HeldChord],
    pub mode: ImportMode,
}

/// What importing `bytes` into `store` does.
pub fn import_bundle(
    store: &SettingsStore,
    bytes: &[u8],
    context: ImportContext<'_>,
) -> Result<ImportPlan, ImportRefusal> {
    if bytes.len() > BUNDLE_CAP {
        return Err(ImportRefusal::Unreadable);
    }
    let text = decode(bytes).map_err(|_| ImportRefusal::Unreadable)?;
    if text.lines.iter().any(|line| !line.is_valid()) {
        return Err(ImportRefusal::Unreadable);
    }
    let document = parse(&text, &mut Vec::new());
    check_limits(&document)?;
    let header = document.section("export").ok_or(ImportRefusal::NotASetup)?;
    match header.entry("schema").map(|entry| entry.value.trim()) {
        Some(BUNDLE_SCHEMA) => {}
        Some(_) => return Err(ImportRefusal::NewerSchema),
        None => return Err(ImportRefusal::NotASetup),
    }
    let parts: Vec<BundlePart> = header
        .entry("parts")
        .map(|entry| {
            entry
                .value
                .split(',')
                .filter_map(BundlePart::parse)
                .collect()
        })
        .unwrap_or_default();
    let mut plan = ImportPlan::default();
    let mut chords = ChordScreen::new(context.chords);
    singleton_operations(store, &document, &parts, &mut chords, &mut plan);
    plan_records(
        store,
        bytes,
        &document,
        &parts,
        (context, &mut chords),
        &mut plan,
    );
    // A file whose every part stays out is shown, with why, not refused as
    // empty.
    if plan.operations.is_empty() && plan.left_out.is_empty() {
        return Err(ImportRefusal::Empty);
    }
    Ok(plan)
}

/// Refuse a file past the record limits, before anything reads its records.
fn check_limits(document: &IniDocument) -> Result<(), ImportRefusal> {
    let sections = document.sections();
    if sections.len() > SECTION_LIMIT {
        return Err(ImportRefusal::TooMany(RECORD_LIMITS.len(), SECTION_LIMIT));
    }
    let mut counts = [0usize; RECORD_LIMITS.len()];
    for section in sections {
        let Some((class, _)) = section.name.split_once('.') else {
            continue;
        };
        let place = RECORD_LIMITS
            .iter()
            .position(|(limited, _)| limited.eq_ignore_ascii_case(class));
        if let Some(place) = place {
            counts[place] += 1;
            if counts[place] > RECORD_LIMITS[place].1 {
                return Err(ImportRefusal::TooMany(place, RECORD_LIMITS[place].1));
            }
        }
    }
    Ok(())
}

/// The Look and Bar keys made the setup's own, and its shortcuts as the
/// screen lets them through.
fn singleton_operations(
    store: &SettingsStore,
    document: &IniDocument,
    parts: &[BundlePart],
    chords: &mut ChordScreen,
    plan: &mut ImportPlan,
) {
    for key in SettingKey::ALL {
        let value = document
            .section(key.section())
            .and_then(|section| key.winning_value(|name| section.entry(name), |entry| entry.value.as_str()))
            .map(|entry| entry.value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let Some(part) = key_part(key).filter(|part| parts.contains(part)) else {
            // A key that stays on this PC is counted as left out, never named.
            if STAYS_LOCAL.contains(&key) && value.is_some() {
                plan.leave_out(LeftOut::NotCarried, 1);
            }
            continue;
        };
        let section = key.section().to_owned();
        let name = key.name().to_owned();
        let value = match (part, value) {
            (BundlePart::Keyboard, Some(value)) => {
                let holder = match key {
                    SettingKey::StartHotkey => ChordHolder::Start,
                    SettingKey::QuietHotkey => ChordHolder::Quiet,
                    SettingKey::TrayHotkey => ChordHolder::Tray,
                    SettingKey::HistoryHotkey => ChordHolder::History,
                    _ => ChordHolder::PutBack,
                };
                chords.take(holder, &value, &mut plan.left_out)
            }
            (BundlePart::Look | BundlePart::Bar, value) => value,
            _ => continue,
        };
        let operation = match value {
            Some(value) if store.setting_text(key).as_deref() != Some(value.as_str()) => {
                StoreOperation::SetKey {
                    section,
                    key: name,
                    value,
                }
            }
            None if part != BundlePart::Keyboard && store.setting_text(key).is_some() => {
                StoreOperation::RemoveKey { section, key: name }
            }
            _ => continue,
        };
        plan.operations.push(operation);
        plan.operations.extend(older_name_removal(key));
        plan.settings += 1;
    }
}
