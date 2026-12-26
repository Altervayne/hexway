//! The words of an import's preview and outcome, and the chords Hexway's
//! own shortcuts hold, which an import never takes from them.

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_words::SUGGESTED_NAME;
use super::super::routines::plan::{ask_line_of, with_expansion};
use super::setup_io::PlanFailed;
use crate::config::{
    ChordHolder, ColourMode, HeldChord, HotkeySetting, ImportPlan, ImportRefusal, ImportRun, LeftOut, RECORD_LIMITS, RingOpens, RingTarget,
    Runnable, TileTarget, direction_marks_shown,
};
use crate::locale::{Catalog, PluralKey};
use crate::ui::ReviewLine;
use crate::ui::copy::{Phrase, builtin_name, routine_name};
use crate::ui::settings_copy as copy;

/// The counts an import adds or changes, joined into one list: pages,
/// tiles, commands, routines, quick ring items, pins, tray icon places,
/// presets, settings, pictures, each only when some.
pub(super) fn import_counts(plan: &ImportPlan, catalog: &Catalog) -> String {
    let counts: [(PluralKey<0>, usize); 10] = [
        (copy::SETUP_PAGES, plan.pages),
        (copy::SETUP_TILES, plan.tiles),
        (copy::SETUP_COMMANDS, plan.commands),
        (copy::SETUP_ROUTINES, plan.routines),
        (copy::SETUP_RING_ITEMS, plan.ring_items),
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
        ChordHolder::DockStep => catalog.text(copy::HOLDER_DOCK_STEP).to_owned(),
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
            LeftOut::RingFull(count) => {
                Phrase::counted(copy::LEFT_OUT_RING_FULL, *count).render(catalog)
            }
            LeftOut::Pictures(count) => {
                Phrase::counted(copy::LEFT_OUT_PICTURES, *count).render(catalog)
            }
        })
        .collect()
}

/// What `run` does, as a line that knows where what it opens starts.
pub(super) fn run_line(run: &Runnable, catalog: &Catalog, app_name: &dyn Fn(&str) -> Option<String>) -> ReviewLine {
    let text = ask_line_of(run, catalog, app_name);
    let place = match run {
        Runnable::Open { target: TileTarget::Path(place) | TileTarget::Url(place), .. } => place,
        Runnable::Run { program, .. } => program,
        _ => return text.into(),
    };
    let shown = direction_marks_shown(place);
    let start = text.find(&shown);
    ReviewLine::of(text, start.map(|start| start..start + shown.len()))
}

/// What an import runs: first what asks before it does, then what does not.
pub(super) fn import_run_lines(runs: &[ImportRun], catalog: &Catalog, app_name: &dyn Fn(&str) -> Option<String>) -> Vec<ReviewLine> {
    let (asks, free): (Vec<&ImportRun>, Vec<&ImportRun>) = runs.iter().partition(|run| run.asks);
    [(copy::IMPORT_RUNS, asks), (copy::IMPORT_RUNS_FREELY, free)]
        .into_iter()
        .filter(|(_, runs)| !runs.is_empty())
        .flat_map(|(title, runs)| {
            let lines = runs.into_iter().map(|run| run_line(&run.run, catalog, app_name));
            std::iter::once(catalog.text(title).to_owned().into()).chain(lines).collect::<Vec<_>>()
        })
        .collect()
}

/// What each quick ring item of a setup file opens, under a line that says so:
/// by the item's own name first when that is not what it opens, and with the
/// program an app's item runs once the app is gone.
pub(super) fn ring_lines(ring: &[RingOpens], catalog: &Catalog, app_name: &dyn Fn(&str) -> Option<String>) -> Vec<ReviewLine> {
    let line = |item: &RingOpens| {
        let place = match &item.target {
            RingTarget::Tile(TileTarget::Path(place) | TileTarget::Url(place)) => Some(place),
            _ => item.target_path.as_ref(),
        };
        let opened = match &item.target {
            RingTarget::Hive(_) => item.named.clone().unwrap_or_else(|| catalog.text(SUGGESTED_NAME).to_owned()),
            RingTarget::Tile(TileTarget::Path(place) | TileTarget::Url(place)) => place.clone(),
            RingTarget::Tile(TileTarget::App(name)) => {
                let app = app_name(name).unwrap_or_else(|| name.clone());
                match &item.target_path {
                    Some(program) => catalog.fill(copy::RING_FALLS_BACK, [&app, program]),
                    None => app,
                }
            }
            RingTarget::Tile(TileTarget::Builtin(token)) => {
                builtin_name(token).map_or_else(|| token.clone(), |name| catalog.text(name).to_owned())
            }
            RingTarget::Tile(TileTarget::Routine(_)) => routine_name(item.named.as_deref().unwrap_or_default(), catalog),
            RingTarget::Tile(target) => {
                let command = item.named.clone().unwrap_or_else(|| target.to_text());
                match item.action.as_deref().and_then(builtin_name) {
                    Some(action) => catalog.fill(copy::RING_ITEM_OPENS, [command.as_str(), catalog.text(action)]),
                    None => command,
                }
            }
        };
        let line = match item.label.is_empty() || item.label == opened {
            true => opened,
            false => catalog.fill(copy::RING_ITEM_OPENS, [&item.label, &opened]),
        };
        // Past the item's own name, which may hold anything.
        let target = place.map(|place| direction_marks_shown(place)).and_then(|place| {
            let start = direction_marks_shown(&line).rfind(&place)?;
            Some(start..start + place.len())
        });
        let text = with_expansion(line.clone(), &line, catalog);
        ReviewLine::of(text, target)
    };
    let title = (!ring.is_empty()).then(|| catalog.text(copy::RING_OPENS_LINES).to_owned().into());
    title.into_iter().chain(ring.iter().map(line)).collect()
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
            (ChordHolder::DockStep, effective.dock.step_hotkey),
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

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{PlanFailed, import_counts, import_run_lines, left_out_lines, refusal_line, ring_lines};
    use crate::config::{ImportPlan, ImportRefusal, ImportRun, LeftOut, RECORD_LIMITS, RingOpens, RingTarget, Runnable, TileTarget};
    use crate::locale::Catalog;

    #[test]
    fn the_preview_says_what_comes_for_the_ring_and_what_stays_out_in_both_languages() {
        let plan = ImportPlan { commands: 1, ring_items: 3, left_out: vec![LeftOut::RingFull(2)], ..ImportPlan::default() };
        let said = |tag: &str| {
            let catalog = Catalog::bundled(tag).expect("bundled");
            // A count and its word, and a colon, are held together in French.
            let plain = |line: String| line.replace(['\u{a0}', '\u{202f}'], " ");
            let lines: Vec<String> = left_out_lines(&plan, catalog).into_iter().map(plain).collect();
            (plain(import_counts(&plan, catalog)), lines)
        };
        let english = said("en");
        assert_eq!(english.0, "1 quick command, 3 quick ring items");
        assert_eq!(english.1, ["2 quick ring items left out: your ring is full."]);
        let french = said("fr");
        assert!(french.0.ends_with("3 \u{e9}l\u{e9}ments de l'anneau rapide"), "{}", french.0);
        assert_eq!(french.1, ["2 \u{e9}l\u{e9}ments de l'anneau rapide laiss\u{e9}s de c\u{f4}t\u{e9} : votre anneau est plein."]);
    }

    #[test]
    fn a_ring_item_is_named_with_what_it_really_opens() {
        let item = |label: &str, target: TileTarget, path: Option<&str>, named: Option<&str>| RingOpens {
            label: label.to_owned(),
            target: RingTarget::Tile(target),
            target_path: path.map(str::to_owned),
            named: named.map(str::to_owned),
            action: None,
        };
        let text = str::to_owned;
        let ring = [
            item("Calculator", TileTarget::Builtin(text("terminal_admin")), None, None),
            item("", TileTarget::Builtin(text("lock")), None, None),
            item("Lock", TileTarget::Builtin(text("lock")), None, None),
            item("Notes", TileTarget::App(text("Contoso.Notes")), Some(r"C:\x\y.exe"), None),
            item("Mail", TileTarget::App(text("Mail.App")), None, None),
            item("Look up", TileTarget::Command(text("c")), None, Some("Find")),
            RingOpens { action: Some(text("terminal_admin")), ..item("Calculator", TileTarget::Command(text("d")), None, Some("Notepad")) },
            item("Photos", TileTarget::Path(text(r"C:\x\photos.exe")), None, None),
            RingOpens { label: text("Work"), target: RingTarget::Hive(text("h")), target_path: None, named: Some(text("Games")), action: None },
        ];
        let app_name = |name: &str| (name == "Mail.App").then(|| "Mail".to_owned());
        let lines = ring_lines(&ring, Catalog::english(), &app_name);
        let expected = [
            "The quick ring opens:",
            "Calculator: Terminal (admin)",
            "Lock",
            "Lock",
            r"Notes: Contoso.Notes, or C:\x\y.exe when it is not installed",
            "Mail",
            "Look up: Find",
            "Calculator: Notepad: Terminal (admin)",
            r"Photos: C:\x\photos.exe",
            "Work: Games",
        ];
        assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), expected);
        let opened: Vec<&str> = lines.iter().map(|line| &line.text[line.target.clone()]).filter(|text| text.starts_with("C:")).collect();
        assert_eq!(opened, [r"C:\x\y.exe", r"C:\x\photos.exe"]);
        assert!(ring_lines(&[], Catalog::english(), &app_name).is_empty());
    }

    #[test]
    fn what_runs_without_an_ask_is_never_listed_as_asking() {
        let action = || Runnable::Action("terminal_admin".to_owned());
        let open = |target: TileTarget| Runnable::Open { target, arguments: Vec::new() };
        let runs = [
            ImportRun { run: action(), asks: false },
            ImportRun { run: open(TileTarget::Url("https://a.example".to_owned())), asks: true },
            ImportRun { run: open(TileTarget::App("Mail.App".to_owned())), asks: false },
            ImportRun { run: action(), asks: true },
        ];
        let lines = |runs: &[ImportRun]| -> Vec<String> {
            import_run_lines(runs, Catalog::english(), &|_| None).into_iter().map(|line| line.text).collect()
        };
        let all = lines(&runs);
        assert_eq!((all.len(), all[0].as_str(), all[3].as_str()), (6, "It runs, once you allow it:", "It can run without asking:"));
        assert!(all[1].ends_with("https://a.example") && all[2] == all[4] && all[5].contains("Mail.App"), "{all:?}");
        assert_eq!(lines(&runs[..1])[0], "It can run without asking:");
        assert!(lines(&[]).is_empty());
    }

    #[test]
    fn a_file_past_any_limit_is_refused_in_the_words_of_its_class() {
        let catalog = Catalog::english();
        let line = |place: usize| refusal_line(&PlanFailed::Refused(ImportRefusal::TooMany(place, 9))).render(catalog);
        let words = |class: &str| match class {
            "folder" => "groups".to_owned(),
            "command" => "quick commands".to_owned(),
            "routine_step" => "routine steps".to_owned(),
            "pin" => "bar pins".to_owned(),
            "image" => "pictures".to_owned(),
            "tray_icon" => "tray icon places".to_owned(),
            "container" => "tab panels".to_owned(),
            "ring_item" | "ring_inner" => "quick ring items".to_owned(),
            other => format!("{other}s"),
        };
        for (place, (class, _)) in RECORD_LIMITS.iter().enumerate() {
            assert!(line(place).ends_with(&format!("more than 9 {}.", words(class))), "{}", line(place));
        }
        assert!(line(RECORD_LIMITS.len()).ends_with("more than 9 records."));
    }
}
