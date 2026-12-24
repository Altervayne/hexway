//! The words of an import's preview and outcome, and the chords Hexway's
//! own shortcuts hold, which an import never takes from them.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_words::SUGGESTED_NAME;
use super::setup_io::PlanFailed;
use crate::config::{
    ChordHolder, ColourMode, HeldChord, HotkeySetting, ImportPlan, ImportRefusal, LeftOut, RECORD_LIMITS,
};
use crate::locale::{Catalog, PluralKey};
use crate::ui::copy::{Phrase, routine_name};
use crate::ui::settings_copy as copy;

/// The counts an import adds or changes, joined into one list: pages,
/// tiles, commands, routines, pins, tray icon places, presets, settings,
/// pictures, each only when some.
pub(super) fn import_counts(plan: &ImportPlan, catalog: &Catalog) -> String {
    let counts: [(PluralKey<0>, usize); 9] = [
        (copy::SETUP_PAGES, plan.pages),
        (copy::SETUP_TILES, plan.tiles),
        (copy::SETUP_COMMANDS, plan.commands),
        (copy::SETUP_ROUTINES, plan.routines),
        (copy::SETUP_PINS, plan.pins),
        (copy::SETUP_TRAY_ICONS, plan.tray_icons),
        (copy::SETUP_PRESETS, plan.presets),
        (copy::SETUP_SETTINGS, plan.settings),
        (copy::SETUP_PICTURES, plan.pictures.len()),
    ];
    counts
        .into_iter()
        .filter(|(_, count)| *count > 0)
        .map(|(key, count)| Phrase::counted(key, count).render(catalog))
        .reduce(|first, next| catalog.fill(copy::LIST_AND, [&first, &next]))
        .unwrap_or_default()
}

/// The person's pages and tiles a replacing import takes out, joined into
/// one list; empty when it takes none.
pub(super) fn removed_counts(plan: &ImportPlan, catalog: &Catalog) -> String {
    [
        (copy::SETUP_PAGES, plan.removes.pages),
        (copy::SETUP_TILES, plan.removes.tiles),
    ]
    .into_iter()
    .filter(|(_, count)| *count > 0)
    .map(|(key, count)| Phrase::counted(key, count).render(catalog))
    .reduce(|first, next| catalog.fill(copy::LIST_AND, [&first, &next]))
    .unwrap_or_default()
}

/// The line saying the person's mode stays, when the file sets none.
pub(super) fn kept_mode_line(plan: &ImportPlan, mode: ColourMode, catalog: &Catalog) -> Option<String> {
    let place = ColourMode::ALL.iter().position(|each| *each == mode)?;
    let name = catalog.text(*copy::MODE_CHOICES.get(place)?);
    plan.kept_mode.then(|| catalog.fill(copy::IMPORT_KEPT_MODE, [name]))
}

/// Whose a shortcut is, as a sentence names it.
fn holder_name(holder: &ChordHolder, catalog: &Catalog) -> String {
    match holder {
        ChordHolder::Start => catalog.text(copy::HOLDER_START).to_owned(),
        ChordHolder::PutBack => catalog.text(copy::HOLDER_PUT_BACK).to_owned(),
        ChordHolder::Quiet => catalog.text(copy::HOLDER_QUIET).to_owned(),
        ChordHolder::Tray => catalog.text(copy::HOLDER_TRAY).to_owned(),
        ChordHolder::History => catalog.text(copy::HOLDER_HISTORY).to_owned(),
        ChordHolder::QuickRing => catalog.text(copy::HOLDER_RING).to_owned(),
        ChordHolder::Hive { name, .. } => name.clone(),
        ChordHolder::Routine { name, .. } => routine_name(name, catalog),
    }
}

/// A line for each thing an import leaves out.
pub(super) fn left_out_lines(plan: &ImportPlan, catalog: &Catalog) -> Vec<String> {
    plan.left_out
        .iter()
        .map(|left| match left {
            LeftOut::Chord {
                meant_for,
                chord,
                held_by: Some(holder),
            } => catalog.fill(
                copy::LEFT_OUT_HELD,
                [
                    chord.as_str(),
                    &holder_name(meant_for, catalog),
                    &holder_name(holder, catalog),
                ],
            ),
            LeftOut::Chord {
                meant_for, chord, ..
            } => catalog.fill(
                copy::LEFT_OUT_CHORD,
                [chord.as_str(), &holder_name(meant_for, catalog)],
            ),
            LeftOut::Unresolved(count) => {
                Phrase::counted(copy::SETUP_LEFT_OUT, *count).render(catalog)
            }
            LeftOut::AlreadyThere(count) => {
                Phrase::counted(copy::LEFT_OUT_THERE, *count).render(catalog)
            }
            LeftOut::NotCarried(count) => {
                Phrase::counted(copy::LEFT_OUT_NOT_CARRIED, *count).render(catalog)
            }
            LeftOut::Pictures(count) => {
                Phrase::counted(copy::LEFT_OUT_PICTURES, *count).render(catalog)
            }
        })
        .collect()
}

/// Why an import was not planned, as the status line says it: a file that
/// does not read, or is over the cap, could not be read; one that reads is
/// not a setup, is newer, holds too much, or holds nothing to add.
pub(super) fn refusal_line(failure: &PlanFailed) -> Phrase {
    match failure {
        PlanFailed::Read(_) | PlanFailed::Refused(ImportRefusal::Unreadable) => {
            Phrase::new(copy::SETUP_NOT_IMPORTED)
        }
        PlanFailed::Refused(ImportRefusal::NotASetup) => Phrase::new(copy::SETUP_NOT_A_SETUP),
        PlanFailed::Refused(ImportRefusal::NewerSchema) => Phrase::new(copy::SETUP_NEWER),
        PlanFailed::Refused(ImportRefusal::Empty) => Phrase::new(copy::SETUP_EMPTY),
        PlanFailed::Refused(ImportRefusal::TooMany(place, limit)) => {
            let class = copy::LIMIT_CLASSES[(*place).min(RECORD_LIMITS.len())];
            Phrase::new(copy::SETUP_TOO_MANY)
                .with("limit", limit.to_string())
                .with_copy("what", class)
        }
    }
}

impl AppState {
    /// Every chord one of Hexway's shortcuts holds now, with whose it is.
    pub(super) fn held_chords(&self) -> Vec<HeldChord> {
        let catalog = self.catalog();
        let effective = &self.settings.effective;
        let store = self.settings.session.store();
        let mut held: Vec<(ChordHolder, HotkeySetting)> = vec![
            (ChordHolder::Start, effective.start_hotkey),
            (ChordHolder::PutBack, effective.hives.put_back_hotkey),
            (ChordHolder::Quiet, effective.quiet.hotkey),
            (ChordHolder::Tray, effective.tray.hotkey),
            (ChordHolder::History, effective.history.hotkey),
            (ChordHolder::QuickRing, effective.ring.hotkey),
        ];
        held.extend(store.hives().iter().map(|hive| {
            let name = hive.name_or(catalog.text(SUGGESTED_NAME)).to_owned();
            let holder = ChordHolder::Hive {
                id: hive.id.clone(),
                name,
            };
            (holder, hive.hotkey)
        }));
        held.extend(store.start().routines().iter().map(|routine| {
            let holder = ChordHolder::Routine {
                id: routine.id.clone(),
                name: routine.name.clone(),
            };
            (holder, routine.hotkey)
        }));
        held.into_iter()
            .filter_map(|(holder, setting)| match setting {
                HotkeySetting::Chord(chord) => Some(HeldChord { holder, chord }),
                HotkeySetting::Off => None,
            })
            .collect()
    }
}
