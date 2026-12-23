//! The app a routine step opens, resolved for running and never written. A
//! step stores the AppsFolder name of the app it opens; an updater can make
//! that app's Start entry again under a new name, which leaves the stored
//! one off the list. The step then opens the one listed app that runs the
//! program its window matcher names, by the rule a closed hive member shows
//! by (`stored_app_shown`): the stored app while it is listed, nothing that
//! could be a guess. The matcher is the step's own; a step of a hive's
//! rebuild that writes none goes by its member's, as the rebuild's window
//! does. A step not re-matched runs as stored. A routine's run, its ask and
//! its trust fingerprint all take what its steps run from `own_runs`.

// -- Std Imports --
use std::borrow::Cow;

// -- Crate Imports --
use crate::app::hives::member_app::stored_app_shown;
use crate::app::windows::app_lookup::AppLookup;
use crate::app::windows::pin_identity::Shown;
use crate::config::{
    HiveRecord, RoutineRecord, RoutineStep, Runnable, StepRun, TileTarget, WindowMatcher,
};

/// What each step of `routine` runs itself, in step order: `step_run` of a
/// step that runs something of its own, `None` for the others. `rebuilt` is
/// the hive the run rebuilds, if it does.
pub(in crate::app) fn own_runs<'run>(
    routine: &'run RoutineRecord,
    rebuilt: Option<&HiveRecord>,
    lookup: &AppLookup,
    apps_known: bool,
) -> Vec<Option<Cow<'run, Runnable>>> {
    let own = |step: &'run RoutineStep| match &step.run {
        StepRun::Do(run) => Some(step_run(step, run, rebuilt, lookup, apps_known)),
        StepRun::Command(_) | StepRun::Wait(_) | StepRun::Hive(_) => None,
    };
    routine.steps.iter().map(own).collect()
}

/// The steps of `runs` that run another app entry than they store, by their
/// place in the run, with what they run instead.
pub(in crate::app) fn rematched<'run>(
    runs: &'run [Option<Cow<'_, Runnable>>],
) -> Vec<(usize, &'run Runnable)> {
    let owned = |(index, run): (usize, &'run Option<Cow<'_, Runnable>>)| match run {
        Some(Cow::Owned(run)) => Some((index, run)),
        Some(Cow::Borrowed(_)) | None => None,
    };
    runs.iter().enumerate().filter_map(owned).collect()
}

/// The steps of `routine` that run another app entry than they store, by id,
/// each with the entry's AppsFolder name: what its editor names them by.
pub(in crate::app) fn rematched_targets(
    routine: &RoutineRecord,
    rebuilt: Option<&HiveRecord>,
    lookup: &AppLookup,
    apps_known: bool,
) -> Vec<(String, String)> {
    let runs = own_runs(routine, rebuilt, lookup, apps_known);
    let named = |(index, run): (usize, &Runnable)| match run {
        Runnable::Open { target: TileTarget::App(name), .. } => Some((routine.steps[index].id.clone(), name.clone())),
        _ => None,
    };
    rematched(&runs).into_iter().filter_map(named).collect()
}

/// What `step` runs when it runs `run`, its own: `run`, its app target
/// re-matched to the current entry when the stored one is gone. `lookup`
/// holds the installed apps, a complete list when `apps_known`; `rebuilt`
/// is the hive the run rebuilds, if it does.
pub(in crate::app) fn step_run<'run>(
    step: &RoutineStep,
    run: &'run Runnable,
    rebuilt: Option<&HiveRecord>,
    lookup: &AppLookup,
    apps_known: bool,
) -> Cow<'run, Runnable> {
    let Runnable::Open { target: TileTarget::App(name), arguments } = run else {
        return Cow::Borrowed(run);
    };
    let matcher = match (&step.window.matcher, rebuilt) {
        (Some(written), Some(hive)) if written.is_empty() => member_matcher(step, hive),
        (written, _) => written.as_ref(),
    };
    match stored_app_shown(Some(name), matcher, lookup, apps_known) {
        Shown::Rematched(app) => Cow::Owned(Runnable::Open {
            target: TileTarget::App(app.parsing_name.clone()),
            arguments: arguments.clone(),
        }),
        Shown::App(_) | Shown::Program(_) | Shown::AsStored => Cow::Borrowed(run),
    }
}

/// The matcher of the member of `hive` that `step` rebuilds, found as the
/// rebuild finds it.
fn member_matcher<'hive>(
    step: &RoutineStep,
    hive: &'hive HiveRecord,
) -> Option<&'hive WindowMatcher> {
    let reference = step.member.as_deref()?;
    let id = reference.strip_prefix(&format!("hive_member.{}.", hive.id))?;
    hive.members.iter().find(|known| known.id == id)?.matcher.as_ref()
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    // -- Std Imports --
    use std::borrow::Cow;

    // -- Crate Imports --
    use super::{own_runs, rematched, rematched_targets, step_run};
    use crate::app::windows::app_lookup::AppLookup;
    use crate::config::{Runnable, SettingsStore, StepRun, TileTarget, store_from_text};
    use crate::platform::InstalledApp;

    const OLD: &str = r"{6D809377-6AF0-444B-8957-A3773F02200E}\ArtCraft\ArtCraft.exe";
    const NEW: &str = "ArtCraft.Desktop.2";
    const PROGRAM: &str = r"C:\Tools\ArtCraft\artcraft.exe";

    fn app(display: &str, parsing: &str, target: Option<&str>) -> InstalledApp {
        InstalledApp {
            display_name: display.to_owned(),
            parsing_name: parsing.to_owned(),
            app_user_model_id: None,
            link_target: target.map(str::to_owned),
        }
    }

    /// A routine of one step opening `app:OLD` with `keys`, and the hive
    /// `hive` text adds.
    fn store(keys: &str, hive: &str) -> SettingsStore {
        store_from_text(&format!(
            "[routine.r]\nname = R\n[routine_step.r.s]\norder = 1\nkind = open\n\
             target = app:{OLD}\n{keys}{hive}"
        ))
    }

    /// The target the store's one step opens against `apps`, in a rebuild
    /// of the store's first hive when `rebuild`.
    fn opened_in(
        store: &SettingsStore,
        apps: &[InstalledApp],
        known: bool,
        rebuild: bool,
    ) -> TileTarget {
        let step = &store.start().routines()[0].steps[0];
        let StepRun::Do(run) = &step.run else {
            panic!("an open step: {:?}", step.run);
        };
        let rebuilt = store.hives().first().filter(|_| rebuild);
        match step_run(step, run, rebuilt, &AppLookup::new(apps), known).into_owned() {
            Runnable::Open { target, .. } => target,
            other => panic!("an open run: {other:?}"),
        }
    }

    fn opened(store: &SettingsStore, apps: &[InstalledApp], apps_known: bool) -> TileTarget {
        opened_in(store, apps, apps_known, false)
    }

    fn stale() -> SettingsStore {
        store("match_process = ARTCRAFT.exe\n", "")
    }

    #[test]
    fn a_listed_app_runs_as_itself_and_a_stale_one_as_the_one_named_shortcut_of_its_program() {
        let listed = [app("ArtCraft", OLD, Some(PROGRAM))];
        assert_eq!(opened(&stale(), &listed, true), TileTarget::App(OLD.to_owned()));
        let moved = [app("ArtCraft", NEW, Some(PROGRAM))];
        assert_eq!(opened(&stale(), &moved, true), TileTarget::App(NEW.to_owned()));
    }

    #[test]
    fn the_stored_app_wins_over_a_newer_entry_listed_with_it() {
        let both = [app("ArtCraft", OLD, Some(PROGRAM)), app("ArtCraft", NEW, Some(PROGRAM))];
        assert_eq!(opened(&stale(), &both, true), TileTarget::App(OLD.to_owned()));
    }

    #[test]
    fn nothing_that_could_be_a_guess_is_re_matched() {
        let two = [
            app("ArtCraft", NEW, Some(PROGRAM)),
            app("ArtCraft (safe mode)", "ArtCraft.Safe", Some(r"D:\Other\artcraft.exe")),
        ];
        assert_eq!(opened(&stale(), &two, true), TileTarget::App(OLD.to_owned()), "two candidates");
        let moved = [app("ArtCraft", NEW, Some(PROGRAM))];
        let old = TileTarget::App(OLD.to_owned());
        assert_eq!(opened(&stale(), &moved, false), old, "an incomplete list");
        assert_eq!(opened(&store("", ""), &moved, true), old, "no program");
        let other_id = store("match_process = artcraft.exe\nmatch_aumid = ArtCraft.Id\n", "");
        assert_eq!(opened(&other_id, &moved, true), old, "another app id");
    }

    #[test]
    fn only_a_rebuild_of_its_hive_goes_by_the_member_s_program() {
        let hive = "[hive.h]\nrebuild = routine.r\n\
                    [hive_member.h.m]\napp = app:x\nmatch_process = artcraft.exe\n";
        let rebuild = store("member = hive_member.h.m\n", hive);
        let moved = [app("ArtCraft", NEW, Some(PROGRAM))];
        let (old, new) = (TileTarget::App(OLD.to_owned()), TileTarget::App(NEW.to_owned()));
        assert_eq!(opened_in(&rebuild, &moved, true, true), new, "a rebuild");
        assert_eq!(opened_in(&rebuild, &moved, true, false), old, "an ordinary run");
        let own = store("member = hive_member.h.m\nmatch_process = other.exe\n", hive);
        assert_eq!(opened_in(&own, &moved, true, true), old, "its own matcher wins");
    }

    #[test]
    fn a_step_that_cannot_be_re_matched_runs_as_stored() {
        let store = stale();
        let step = &store.start().routines()[0].steps[0];
        let StepRun::Do(run) = &step.run else {
            panic!("an open step");
        };
        let ran = step_run(step, run, None, &AppLookup::new(&[]), true);
        assert!(matches!(ran, Cow::Borrowed(same) if std::ptr::eq(same, run)), "untouched");
    }

    #[test]
    fn only_re_matched_steps_are_listed_by_their_place() {
        let text = format!(
            "[routine.r]\nname = R\n[routine_step.r.a]\norder = 1\nkind = wait\nmilliseconds = 5\n\
             [routine_step.r.b]\norder = 2\nkind = open\ntarget = app:{OLD}\n\
             match_process = artcraft.exe\n\
             [routine_step.r.c]\norder = 3\nkind = open\ntarget = app:{NEW}\n"
        );
        let store = store_from_text(&text);
        let lookup = AppLookup::new(&[app("ArtCraft", NEW, Some(PROGRAM))]);
        let runs = own_runs(&store.start().routines()[0], None, &lookup, true);
        assert!(runs[0].is_none(), "a wait runs nothing of its own");
        let listed = rematched(&runs);
        assert_eq!(listed.len(), 1, "{listed:?}");
        assert_eq!(listed[0].0, 1);
        let new = TileTarget::App(NEW.to_owned());
        assert!(matches!(listed[0].1, Runnable::Open { target, .. } if *target == new));
    }

    #[test]
    fn an_editor_names_a_re_matched_step_by_the_app_that_opens_and_the_record_is_as_written() {
        let store = stale();
        let routine = &store.start().routines()[0];
        let written = routine.clone();
        let lookup = AppLookup::new(&[app("ArtCraft", NEW, Some(PROGRAM))]);
        assert_eq!(rematched_targets(routine, None, &lookup, true), [("s".to_owned(), NEW.to_owned())]);
        assert_eq!(*routine, written);
        assert!(rematched_targets(routine, None, &lookup, false).is_empty(), "an incomplete list");
        let listed = AppLookup::new(&[app("ArtCraft", OLD, Some(PROGRAM))]);
        assert!(rematched_targets(routine, None, &listed, true).is_empty(), "still listed");
    }
}
