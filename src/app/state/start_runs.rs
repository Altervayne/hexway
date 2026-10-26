//! What a run from Start launches: a tile's target through the launcher
//! worker (an app by its AppsFolder name, a path or a URL, a `config.ini`
//! launcher's target), the same as administrator, a program's folder with it
//! selected, a built-in action, or an answer copied to the clipboard.

// -- Crate Imports --
use super::AppState;
use crate::app::power_command::start_power;
use crate::app::windows::grouping::text_key;
use crate::config::{TileTarget, launcher_named};
use crate::platform::{LaunchRequest, LaunchWindow};
use crate::ui::{StartRun, WidgetAction};

impl AppState {
    pub(super) fn run_from_start(&mut self, run: StartRun) {
        // Restart and Shut down, the way Start's run names: with Shift or not.
        if let Some(power) = start_power(&run) {
            return self.run_power(power);
        }
        match run {
            StartRun::Quick(action) | StartRun::ShiftedPower(action) => {
                self.dispatch_action(WidgetAction::RunQuickAction(action));
            }
            StartRun::Copy(text) => self.copy_to_clipboard(self.start.handle, text),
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
                    let pin = record.as_deref().and_then(|record| record.strip_prefix("pin."));
                    let key = pin.map(|pin| text_key(&format!("pin:{pin}")));
                    let pending = key.map(|key| (key, self.note_starting(key)));
                    self.note_app_opened(&target);
                    self.runs.history.record(target.clone());
                    self.request_slot_launch(&label, request, pending);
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
                    target: super::actions::FILE_EXPLORER.to_owned(),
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
