//! What a routine step resolves to: a hidden run is watched and starts in its
//! folder, and an action Hexway does not have, or a search, runs nothing. The
//! ask says an action by its name.

#[cfg(test)]
mod tests {
    use crate::app::routine::StepWork;
    use crate::app::state::routines::plan::{action_named, ask_line_of, work_of};
    use crate::config::{RunWindow, Runnable};
    use crate::locale::Catalog;
    use crate::platform::LaunchWindow;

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

    #[test]
    fn the_ask_says_an_action_by_its_name() {
        let shut_down = Runnable::Action("shut_down".to_owned());
        assert_eq!(
            ask_line_of(&shut_down, Catalog::english(), &|_| None),
            "Hexway action: Shut down"
        );
    }
}
