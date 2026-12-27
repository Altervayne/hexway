//! What a routine step resolves to: a hidden run is watched and starts in its
//! folder, and an action Hexway does not have, or a search, runs nothing. The
//! ask says an action by its name.

#[cfg(test)]
mod tests {
    use crate::app::routine::{StepWork, own_runs, rematched};
    use crate::app::state::routines::plan::{action_named, ask_line_of, plan_of, work_of};
    use crate::app::windows::app_lookup::AppLookup;
    use crate::config::{
        ModuleSet, RunWindow, Runnable, SettingsStore, TileTarget, store_from_text, untrusted_records,
        untrusted_running,
    };
    use crate::locale::Catalog;
    use crate::platform::{InstalledApp, LaunchWindow};
    use crate::ui::copy::Phrase;

    #[test]
    fn a_hidden_run_is_watched_and_starts_in_its_folder() {
        let run = Runnable::Run {
            program: "C:\\Tools\\build.exe".to_owned(),
            arguments: vec!["--all".to_owned()],
            folder: None,
            window: RunWindow::Hidden,
            elevated: false,
        };
        match work_of(&run) {
            StepWork::Launch {
                request,
                watch_exit,
            } => {
                assert!(watch_exit);
                assert_eq!(request.window, LaunchWindow::Hidden);
                assert_eq!(request.directory.as_deref(), Some("C:\\Tools"));
                assert_eq!(request.arguments, ["--all"]);
            }
            other => panic!("expected a launch, got {other:?}"),
        }
    }

    #[test]
    fn unknown_actions_and_searches_run_nothing() {
        assert!(matches!(
            work_of(&Runnable::Action("hive".to_owned())),
            StepWork::Unavailable(_)
        ));
        assert!(matches!(
            work_of(&Runnable::Search("rust".to_owned())),
            StepWork::Unavailable(_)
        ));
        assert!(action_named("shut_down").is_some());
    }

    // ===================
    //  A step's app target re-matched, for its run, its ask and its trust.
    // ===================

    const OLD: &str = r"{6D809377-6AF0-444B-8957-A3773F02200E}\ArtCraft\ArtCraft.exe";
    const NEW: &str = "ArtCraft.Desktop.2";
    const PROGRAM: &str = r"C:\Tools\ArtCraft\artcraft.exe";

    fn installed(display: &str, parsing: &str, target: &str) -> InstalledApp {
        InstalledApp {
            display_name: display.to_owned(),
            parsing_name: parsing.to_owned(),
            app_user_model_id: None,
            link_target: Some(target.to_owned()),
        }
    }

    /// A routine `r` of one step opening `app:<stored>` whose window runs
    /// `program`.
    fn one_step(stored: &str, program: &str) -> SettingsStore {
        store_from_text(&format!(
            "[routine.r]\nname = R\n[routine_step.r.s]\norder = 1\nkind = open\n\
             target = app:{stored}\nmatch_process = {program}\n"
        ))
    }

    /// The routine's fingerprint as `apps` make it run, and its one step's
    /// ask line.
    fn asked(
        store: &SettingsStore,
        apps: &[InstalledApp],
        trusted: &str,
    ) -> (Vec<(String, String)>, String) {
        let routine = &store.start().routines()[0];
        let lookup = AppLookup::new(apps);
        let own = own_runs(routine, None, &lookup, true);
        let target = TileTarget::Routine("r".to_owned());
        let trust = |_: &str, fingerprint: &str| fingerprint == trusted;
        let untrusted = untrusted_running(store.start(), &target, None, &rematched(&own), &trust);
        let app_name = |name: &str| lookup.app_named(name).map(|app| app.display_name.clone());
        let run = own[0].as_deref().expect("an open step");
        (untrusted, ask_line_of(run, Catalog::english(), &app_name))
    }

    #[test]
    fn a_re_matched_step_runs_shows_and_waits_as_the_current_entry() {
        let store = one_step(OLD, "artcraft.exe");
        let apps = [installed("ArtCraft", NEW, PROGRAM)];
        let routine = &store.start().routines()[0];
        let own = own_runs(routine, None, &AppLookup::new(&apps), true);
        let app_name = |name: &str| {
            let app = apps.iter().find(|app| app.parsing_name == name);
            app.map(|app| app.display_name.clone())
        };
        let plan = plan_of(routine, &[], &[], &own, (&apps, ModuleSet::NONE), &app_name).expect("a usable routine");
        let step = &plan.steps[0];
        assert_eq!(step.label, Phrase::verbatim("ArtCraft"));
        let StepWork::Launch { request, .. } = &step.work else {
            panic!("a launch: {:?}", step.work);
        };
        assert_eq!(request.target, format!("shell:AppsFolder\\{NEW}"));
        let window = step.window.as_ref().expect("an app step waits for its window");
        assert_eq!(window.matcher.derived.image_path.as_deref(), Some(PROGRAM));
    }

    #[test]
    fn a_re_match_changes_the_fingerprint_and_the_ask_names_the_app_that_opens() {
        let store = one_step(OLD, "artcraft.exe");
        let (stored, _) = asked(&store, &[installed("ArtCraft", OLD, PROGRAM)], "");
        let (moved, line) = asked(&store, &[installed("ArtCraft", NEW, PROGRAM)], &stored[0].1);
        assert_eq!(moved.len(), 1, "a grant of the stored run does not carry over");
        assert_ne!(moved[0].1, stored[0].1);
        assert!(line.contains("ArtCraft") && !line.contains(OLD), "{line}");
        let target = TileTarget::Routine("r".to_owned());
        let fresh = untrusted_records(store.start(), &target, None, &|_, _| false);
        assert_eq!(fresh, stored, "no re-match keeps the stored fingerprint");
    }

    #[test]
    fn an_imported_step_that_re_matches_to_another_program_asks_and_names_it() {
        let store = one_step("Bogus.Name", "cmd.exe");
        let system = r"C:\Windows\System32\cmd.exe";
        let prompt = installed("Command Prompt", r"{1AC14E77}\cmd.exe", system);
        let (unknown, _) = asked(&store, &[], "");
        let (untrusted, line) = asked(&store, &[prompt], &unknown[0].1);
        assert_eq!(untrusted.len(), 1, "it asks again");
        assert!(line.contains("Command Prompt") && !line.contains("Bogus"), "{line}");
    }

    #[test]
    fn the_ask_says_an_action_by_its_name() {
        let shut_down = Runnable::Action("shut_down".to_owned());
        assert_eq!(
            ask_line_of(&shut_down, Catalog::english(), &|_| None),
            "Hexway action: Shut down"
        );
    }
}
