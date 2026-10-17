//! A routine step's window, resolved for running: whether the step waits for
//! one and whether it uses one already open (what it runs decides both
//! defaults), the clauses it wrote with `%VAR%` expanded, and the identity
//! its target gives when it wrote none: the AppUserModelID an app opens, the
//! program an app's shortcut or a path runs, or the folder a path shows. Only
//! a launch, or a wait written to wait for a window, waits for one.

// -- Crate Imports --
use crate::app::routine::{StepWork, WindowWork};
use crate::app::windows::matcher::{DerivedIdentity, StepMatcher};
use crate::config::{RoutineRecord, RoutineStep, Runnable, TileTarget, WindowMatcher};
use crate::platform::{InstalledApp, expand_environment_variables};

/// The window `step` waits for, when it waits for one. `run` is what it
/// runs (the command's, for a command step), `work` how it runs.
pub(in crate::app::state) fn window_work(
    step: &RoutineStep,
    run: Option<&Runnable>,
    work: &StepWork,
    apps: &[InstalledApp],
) -> Option<WindowWork> {
    if !matches!(work, StepWork::Launch { .. } | StepWork::Wait(_)) {
        return None;
    }
    let window = step.window.window(run)?;
    Some(WindowWork {
        if_open: window.if_open,
        matcher: StepMatcher {
            written: expanded(window.matcher),
            derived: run
                .map(|run| derived_identity(run, apps))
                .unwrap_or_default(),
        },
        place: window.place,
    })
}

/// The step whose window comes forward at the end, by its place in the run.
pub(in crate::app::state) fn finish_index(routine: &RoutineRecord) -> Option<usize> {
    let finish = routine.finish_on.as_ref()?;
    routine.steps.iter().position(|step| step.id == *finish)
}

/// The written clauses, with the `%VAR%` of paths and of the app id, which a
/// setup file writes for a program in the profile folder, expanded.
fn expanded(matcher: WindowMatcher) -> WindowMatcher {
    let expand = |path: Option<String>| path.map(|path| expand_environment_variables(&path));
    WindowMatcher {
        app_user_model_id: expand(matcher.app_user_model_id),
        process_path: expand(matcher.process_path),
        explorer_folder: expand(matcher.explorer_folder),
        ..matcher
    }
}

/// What `run`'s target says its window belongs to.
fn derived_identity(run: &Runnable, apps: &[InstalledApp]) -> DerivedIdentity {
    let mut identity = DerivedIdentity::default();
    match run {
        Runnable::Open {
            target: TileTarget::App(name),
            ..
        } => {
            let name = &expand_environment_variables(name);
            let app = apps
                .iter()
                .find(|app| app.parsing_name.eq_ignore_ascii_case(name));
            identity.app_user_model_id = if name.contains('!') {
                Some(name.clone())
            } else {
                app.and_then(|app| app.app_user_model_id.clone())
            };
            identity.image_path = app
                .and_then(|app| app.link_target.as_deref())
                .map(expand_environment_variables);
        }
        Runnable::Open {
            target: TileTarget::Path(path),
            ..
        } => {
            let path = expand_environment_variables(path);
            let name = file_name(&path);
            if is_program(name) {
                identity.process_name = Some(name.to_owned());
            } else if !name.contains('.') {
                identity.explorer_folder = Some(path);
            }
        }
        Runnable::Run { program, .. } => {
            let name = file_name(program);
            if is_program(name) {
                identity.process_name = Some(name.to_owned());
            }
        }
        Runnable::Open { .. } | Runnable::Action(_) | Runnable::Search(_) => {}
    }
    identity
}

fn file_name(path: &str) -> &str {
    let trimmed = path.trim().trim_end_matches(['\\', '/']);
    trimmed.rsplit(['\\', '/']).next().unwrap_or(trimmed)
}

fn is_program(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with(".exe")
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::derived_identity;
    use crate::config::{RunWindow, Runnable, TileTarget};
    use crate::platform::InstalledApp;

    fn open(target: TileTarget) -> Runnable {
        Runnable::Open {
            target,
            arguments: Vec::new(),
        }
    }

    #[test]
    fn a_target_names_its_window_by_what_it_opens() {
        let apps = [InstalledApp {
            display_name: "Code".to_owned(),
            parsing_name: "{6D809377}\\Code.exe".to_owned(),
            app_user_model_id: None,
            link_target: Some("C:\\Apps\\Code\\Code.exe".to_owned()),
        }];
        let app = derived_identity(
            &open(TileTarget::App("{6D809377}\\Code.exe".to_owned())),
            &apps,
        );
        assert_eq!(app.image_path.as_deref(), Some("C:\\Apps\\Code\\Code.exe"));
        let packaged = derived_identity(&open(TileTarget::App("Calc_8w!App".to_owned())), &apps);
        assert_eq!(packaged.app_user_model_id.as_deref(), Some("Calc_8w!App"));
        let program = derived_identity(&open(TileTarget::Path("C:\\Tools\\x.EXE".to_owned())), &[]);
        assert_eq!(program.process_name.as_deref(), Some("x.EXE"));
        let folder = derived_identity(&open(TileTarget::Path("D:\\Work\\".to_owned())), &[]);
        assert_eq!(folder.explorer_folder.as_deref(), Some("D:\\Work\\"));
        let document = derived_identity(&open(TileTarget::Path("D:\\notes.txt".to_owned())), &[]);
        assert_eq!(document, Default::default(), "any new window will do");
        let run = Runnable::Run {
            program: "conhost.exe".to_owned(),
            arguments: Vec::new(),
            folder: None,
            window: RunWindow::Normal,
            elevated: false,
        };
        assert_eq!(
            derived_identity(&run, &[]).process_name.as_deref(),
            Some("conhost.exe")
        );
    }

    #[test]
    fn a_written_app_id_path_and_folder_expand_as_an_imported_app_name_does() {
        let Ok(profile) = std::env::var("USERPROFILE") else {
            return;
        };
        let written = crate::config::WindowMatcher {
            app_user_model_id: Some("%USERPROFILE%/Apps/x.exe".to_owned()),
            process_path: Some("%USERPROFILE%/Apps/x.exe".to_owned()),
            explorer_folder: Some("%USERPROFILE%/Docs".to_owned()),
            ..Default::default()
        };
        let matcher = super::expanded(written);
        let expected = format!("{profile}/Apps/x.exe");
        assert_eq!(matcher.app_user_model_id.as_deref(), Some(expected.as_str()));
        assert_eq!(matcher.process_path.as_deref(), Some(expected.as_str()));
        assert_eq!(matcher.explorer_folder, Some(format!("{profile}/Docs")));
        let apps = [InstalledApp {
            display_name: "X".to_owned(),
            parsing_name: expected.clone(),
            app_user_model_id: None,
            link_target: Some(expected.clone()),
        }];
        let app = derived_identity(&open(TileTarget::App("%USERPROFILE%/Apps/x.exe".to_owned())), &apps);
        assert_eq!(app.image_path.as_deref(), Some(expected.as_str()));
    }
}
