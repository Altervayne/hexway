//! What a run from Start launches: a tile's target through the launcher
//! worker (an app by its AppsFolder name, a path or a URL, a `config.ini`
//! launcher's target), the same as administrator, a program's folder with it
//! selected, a built-in action, or an answer copied to the clipboard.

// -- Crate Imports --
use super::AppState;
use crate::app::windows::grouping::text_key;
use crate::config::{TileTarget, launcher_named};
use crate::platform::{LaunchRequest, LaunchWindow, copy_text};
use crate::ui::{StartRun, WidgetAction};

impl AppState {
    pub(super) fn run_from_start(&mut self, run: StartRun) {
        match run {
            StartRun::Quick(action) => self.dispatch_action(WidgetAction::RunQuickAction(action)),
            StartRun::Copy(text) => {
                let owner = self.start.handle;
                let scheduled = self.host.handle().run_outside_handler(move || {
                    if let Err(error) = copy_text(owner, &text) {
                        eprintln!("hexway: the answer could not be copied: {error}");
                    }
                });
                if let Err(error) = scheduled {
                    eprintln!("hexway: the answer could not be copied: {error}");
                }
            }
            StartRun::Command {
                target: TileTarget::Routine(id),
                ..
            } => {
                self.runs.history.record(TileTarget::Routine(id.clone()));
                self.start_routine(&id);
            }
            StartRun::Command { target, label } => self.run_quick_command(&target, &label),
            StartRun::SwitchTo(window) => self.activate_window(window as isize, None),
            StartRun::NewWindow(app) => self.launch_start_app_again(app),
            StartRun::Open { target, .. } if self.running_window_of(&target).is_some() => {
                if let Some(window) = self.running_window_of(&target) {
                    self.activate_window(window, None);
                }
            }
            StartRun::Open {
                target,
                label,
                record,
            } => {
                if let Some(request) = self.request_for(&target) {
                    if let Some(pin) = record.as_deref().and_then(|record| record.strip_prefix("pin.")) {
                        self.note_starting(text_key(&format!("pin:{pin}")));
                    }
                    self.note_app_opened(&target);
                    self.runs.history.record(target.clone());
                    self.request_launch(&label, request);
                }
            }
            StartRun::OpenElevated { target, label, .. } => {
                if let Some(mut request) = self.request_for(&target) {
                    request.window = LaunchWindow::Elevated;
                    self.request_launch(&label, request);
                }
            }
            StartRun::OpenLocation { path, label } => {
                let request = LaunchRequest {
                    target: "explorer.exe".to_owned(),
                    arguments: vec!["/select,".to_owned(), path],
                    directory: None,
                    window: LaunchWindow::Normal,
                };
                self.request_launch(&label, request);
            }
        }
    }

    /// The launch a tile's target makes, or `None` for what this build does
    /// not launch.
    pub(super) fn request_for(&self, target: &TileTarget) -> Option<LaunchRequest> {
        match target {
            TileTarget::App(parsing_name) => Some(LaunchRequest::open(format!(
                "shell:AppsFolder\\{parsing_name}"
            ))),
            TileTarget::Path(path) | TileTarget::Url(path) => {
                Some(LaunchRequest::open(path.clone()))
            }
            TileTarget::Launcher(section) => {
                launcher_named(&self.settings.effective.launcher.entries, section)
                    .map(|entry| LaunchRequest::open(entry.target.clone()))
            }
            TileTarget::Builtin(_) | TileTarget::Command(_) | TileTarget::Routine(_) => None,
        }
    }
}
