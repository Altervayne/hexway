//! What a routine's steps run, resolved once for its run, its ask and its
//! trust, so the three never part: a step's own app target whose entry is
//! gone runs as the current one (`own_runs`), and the routine is
//! fingerprinted on that, so a re-match asks again and the ask names the app
//! that will open. A hive's rebuild waiting for its ask resolves its steps by
//! its members; a rebuild under way was asked already, and a run of its
//! routine from Start meanwhile is refused as during any run. A run decided
//! before the installed apps were known is checked again as it starts, by
//! the same resolution its ask uses: when what it runs is no longer trusted,
//! it only shows the ask, and never runs from there.

// -- Std Imports --
use std::borrow::Cow;

// -- Crate Imports --
use super::super::AppState;
use super::super::hive_rebuild::RebuildWaiting;
use super::super::start_lifecycle::StartSource;
use crate::app::routine::{RoutineRunner, own_runs, rematched};
use crate::config::{
    HiveRecord, RoutineRecord, Runnable, StartRecords, TileTarget, untrusted_running,
};
use crate::ui::StartRun;

/// What a routine about to start does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::app::state) enum AsItStarts {
    /// What it runs is trusted: it starts.
    Starts,
    /// It shows the ask in Start, and runs nothing until it is answered.
    Asks,
    /// It needs an ask no bar can host: nothing runs.
    RunsNothing,
}

impl AppState {
    /// What each step of `routine` runs itself, `rebuilt` being the hive
    /// the run rebuilds, if it does.
    pub(in crate::app::state) fn own_runs_of<'run>(
        &self,
        routine: &'run RoutineRecord,
        rebuilt: Option<&HiveRecord>,
    ) -> Vec<Option<Cow<'run, Runnable>>> {
        own_runs(routine, rebuilt, &self.windows.lookup, self.apps.is_known())
    }

    /// The hive whose rebuild waits for its ask to run the routine `run`
    /// starts (`asking_rebuild`).
    pub(in crate::app::state) fn rebuilt_by(&self, run: &StartRun) -> Option<&HiveRecord> {
        let StartRun::Command { target: TileTarget::Routine(id), .. } = run else {
            return None;
        };
        asking_rebuild(self.hives.rebuild.as_ref(), self.settings.session.store().hives(), id)
    }

    /// The records the routine `run` starts needs trusted that are not, the
    /// routine fingerprinted on what its steps run; `None` for another run.
    pub(in crate::app::state) fn untrusted_routine(
        &self,
        run: &StartRun,
        rebuilt: Option<&HiveRecord>,
    ) -> Option<Vec<(String, String)>> {
        let StartRun::Command { target: TileTarget::Routine(id), .. } = run else {
            return None;
        };
        let records = self.settings.session.store().start();
        let routine = records.routines().iter().find(|routine| routine.id == *id);
        let own = routine.map(|routine| self.own_runs_of(routine, rebuilt)).unwrap_or_default();
        let trusted = |record: &str, fingerprint: &str| self.runs.trusts(record, fingerprint);
        Some(untrusted_resolved(records, id, &own, &trusted))
    }

    /// Whether the routine `id`, about to start, needs trust it lacks for
    /// what its steps run now, resolved as its ask resolves them: then it
    /// does not start, and shows the ask in Start instead.
    pub(in crate::app::state) fn asks_as_it_starts(&mut self, id: &str) -> bool {
        let records = self.settings.session.store().start();
        let Some(routine) = records.routines().iter().find(|routine| routine.id == id) else {
            return false;
        };
        let target = TileTarget::Routine(id.to_owned());
        let run = StartRun::Command { target, label: routine.name.clone() };
        let name = routine.name.clone();
        let rebuilt = self.rebuilt_by(&run).cloned();
        let untrusted = self.untrusted_routine(&run, rebuilt.as_ref()).unwrap_or_default();
        let anchor = self.start_anchor(self.runs.started_from);
        let decision = as_it_starts(&mut self.runs.runner, id, &untrusted, anchor.is_some());
        if decision == AsItStarts::Starts {
            return false;
        }
        eprintln!("hexway: {name} runs another app than it was trusted for; asking");
        self.runs.apps_wait = None;
        if let Some((window, anchor)) = anchor {
            if !self.start.visible {
                self.open_start(StartSource::Bar { window, anchor });
            }
            if let Some(ask) = self.ask_in(&run, rebuilt.as_ref()) {
                self.show_run_ask(ask);
            }
        }
        self.after_runner_input(Vec::new());
        true
    }
}

/// The hive of `hives` whose rebuild, `rebuild`, waits for its ask to run
/// the routine `id`.
pub(in crate::app::state) fn asking_rebuild<'hives>(
    rebuild: Option<&RebuildWaiting>,
    hives: &'hives [HiveRecord],
    id: &str,
) -> Option<&'hives HiveRecord> {
    let rebuild = rebuild.filter(|rebuild| rebuild.asking && rebuild.routine == id)?;
    hives.iter().find(|hive| hive.id == rebuild.hive)
}

/// What the routine `id` about to start does, `untrusted` holding what it
/// needs trusted that is not, and `start_opens` saying a bar can host the
/// ask. Unless it starts, `runner` lets go of its hold on the chip.
pub(in crate::app::state) fn as_it_starts(
    runner: &mut RoutineRunner,
    id: &str,
    untrusted: &[(String, String)],
    start_opens: bool,
) -> AsItStarts {
    let decision = match (untrusted.is_empty(), start_opens) {
        (true, _) => return AsItStarts::Starts,
        (false, true) => AsItStarts::Asks,
        (false, false) => AsItStarts::RunsNothing,
    };
    runner.let_go_starting(id);
    decision
}

/// What running the routine `id` needs trusted that `trusted` does not
/// trust, its steps running `own` (`own_runs`).
pub(in crate::app::state) fn untrusted_resolved(
    records: &StartRecords,
    id: &str,
    own: &[Option<Cow<'_, Runnable>>],
    trusted: &dyn Fn(&str, &str) -> bool,
) -> Vec<(String, String)> {
    let target = TileTarget::Routine(id.to_owned());
    untrusted_running(records, &target, None, &rematched(own), trusted)
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    // -- Std Imports --
    use std::time::{Duration, Instant};

    // -- Crate Imports --
    use super::{AsItStarts, as_it_starts, asking_rebuild, untrusted_resolved};
    use crate::app::routine::{RoutineRunner, own_runs};
    use crate::app::state::hive_rebuild::RebuildWaiting;
    use crate::app::windows::app_lookup::AppLookup;
    use crate::config::{HiveMode, HiveRecord, SettingsStore, store_from_text};
    use crate::platform::InstalledApp;
    use crate::ui::copy::Phrase;

    const OLD: &str = r"{6D809377-6AF0-444B-8957-A3773F02200E}\ArtCraft\ArtCraft.exe";
    const NEW: &str = "ArtCraft.Desktop.2";

    fn routine() -> SettingsStore {
        store_from_text(&format!(
            "[routine.r]\nname = R\n[routine_step.r.s]\norder = 1\nkind = open\n\
             target = app:{OLD}\nmatch_process = artcraft.exe\n"
        ))
    }

    /// A rebuild routine whose one step goes by its member's program.
    fn rebuild_routine() -> SettingsStore {
        store_from_text(&format!(
            "[routine.r]\nname = R\n[routine_step.r.s]\norder = 1\nkind = open\n\
             target = app:{OLD}\nmember = hive_member.h.m\n\
             [hive.h]\nrebuild = routine.r\n[hive_member.h.m]\napp = app:x\n\
             match_process = artcraft.exe\n"
        ))
    }

    fn lookup(parsing: &str) -> AppLookup {
        AppLookup::new(&[InstalledApp {
            display_name: "ArtCraft".to_owned(),
            parsing_name: parsing.to_owned(),
            app_user_model_id: None,
            link_target: Some(r"C:\Tools\ArtCraft\artcraft.exe".to_owned()),
        }])
    }

    /// What the routine needs trusted against `parsing` listed, when
    /// `known`, given what was trusted when it was decided; `rebuilt` the
    /// hive it rebuilds.
    fn untrusted(
        store: &SettingsStore,
        parsing: &str,
        (known, rebuilt): (bool, Option<&HiveRecord>),
        granted: &str,
    ) -> Vec<(String, String)> {
        let lookup = lookup(parsing);
        let own = own_runs(&store.start().routines()[0], rebuilt, &lookup, known);
        let trusted = |_: &str, fingerprint: &str| fingerprint == granted;
        untrusted_resolved(store.start(), "r", &own, &trusted)
    }

    fn held(now: Instant) -> RoutineRunner {
        let mut runner = RoutineRunner::default();
        assert!(runner.starting("r", Phrase::verbatim("R"), now + Duration::from_secs(2), now));
        runner
    }

    fn waiting(asking: bool) -> RebuildWaiting {
        RebuildWaiting {
            hive: "h".to_owned(),
            mode: HiveMode::OnTop,
            routine: "r".to_owned(),
            asking,
            members: Vec::new(),
        }
    }

    #[test]
    fn a_run_decided_before_the_list_asks_once_it_lands_with_a_re_match() {
        let store = routine();
        let granted = untrusted(&store, NEW, (false, None), "").remove(0).1;
        assert!(untrusted(&store, NEW, (false, None), &granted).is_empty(), "decided");
        let now = Instant::now();
        let mut runner = held(now);
        let moved = untrusted(&store, NEW, (true, None), &granted);
        assert_eq!(as_it_starts(&mut runner, "r", &moved, true), AsItStarts::Asks, "no launch");
        assert!(!runner.is_running(), "the hold gave way to the ask");
        let mut runner = held(now);
        let same = untrusted(&store, OLD, (true, None), &granted);
        assert_eq!(as_it_starts(&mut runner, "r", &same, true), AsItStarts::Starts);
        assert!(runner.is_starting("r"), "the hold stays for the run to take over");
    }

    #[test]
    fn with_no_bar_to_ask_from_nothing_runs_and_no_hold_is_left() {
        let mut runner = held(Instant::now());
        let untrusted = [("routine.r".to_owned(), "f".to_owned())];
        assert_eq!(as_it_starts(&mut runner, "r", &untrusted, false), AsItStarts::RunsNothing);
        assert!(!runner.is_running() && !runner.is_starting("r"));
    }

    #[test]
    fn a_rebuild_under_way_resolves_the_ask_and_the_start_alike() {
        let store = rebuild_routine();
        let hives = store.hives();
        let asking = waiting(true);
        let found = asking_rebuild(Some(&asking), hives, "r");
        assert_eq!(found.map(|hive| hive.id.as_str()), Some("h"));
        assert!(asking_rebuild(Some(&asking), hives, "other").is_none());
        let running = waiting(false);
        let rebuilt = asking_rebuild(Some(&running), hives, "r");
        assert!(rebuilt.is_none(), "a rebuild under way was asked already");
        let granted = untrusted(&store, NEW, (true, Some(&hives[0])), "").remove(0).1;
        let asked = untrusted(&store, NEW, (true, rebuilt), &granted);
        let starting = untrusted(&store, NEW, (true, rebuilt), &granted);
        assert_eq!(asked, starting, "one resolution decides both");
        assert_eq!(asked.len(), 1, "the rebuild's grant does not cover the plain run");
        let mut runner = held(Instant::now());
        let decision = as_it_starts(&mut runner, "r", &starting, true);
        assert_eq!(decision, AsItStarts::Asks, "it shows the ask once, and starts nothing");
    }
}
