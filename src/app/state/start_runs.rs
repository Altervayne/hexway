//! What a run from Start launches: a tile's target through the launcher
//! worker (an app by its AppsFolder name, a path or a URL, a `config.ini`
//! launcher's target), the same as administrator, a program's folder with it
//! selected, a built-in action, or an answer copied to the clipboard. A
//! target that already has a window is switched to, except by the run of a
//! pin's new-window or fallback launch.

// -- Crate Imports --
use super::AppState;
use super::routines::plan::action_named;
use crate::app::power_command::start_power;
use crate::app::windows::grouping::text_key;
use crate::config::{TileTarget, is_shelf_record, launcher_named};
use crate::platform::{LaunchRequest, LaunchWindow, trace_click};
use crate::ui::{StartRun, WidgetAction};

impl AppState {
    pub(super) fn run_from_start(&mut self, run: StartRun) {
        let fresh = self.windows.net.take_fresh();
        // Restart and Shut down, the way Start's run names: with Shift or not.
        if let Some(power) = start_power(&run) {
            return self.run_power(power);
        }
        match run {
            StartRun::Quick(action) | StartRun::ShiftedPower(action) => {
                self.dispatch_action(WidgetAction::RunQuickAction(action));
            }
            StartRun::Copy(text) => self.copy_to_clipboard(self.start.handle, text),
            StartRun::OpenConverter(prefill) => self.open_converter(Some(prefill)),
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
            StartRun::Open { target, record, .. }
                if switches_to_running(record.as_deref(), fresh.as_deref())
                    && self.running_window_of(&target).is_some() =>
            {
                if let Some(window) = self.running_window_of(&target) {
                    trace_click(|| format!("start run: switches to {window:x} instead of launching"));
                    self.activate_window(window, None);
                }
            }
            StartRun::Open {
                target,
                label,
                record,
            } => {
                if let Some(mut request) = self.request_for(&target) {
                    request.literal = record.as_deref().is_some_and(is_shelf_record);
                    let pin = record.as_deref().and_then(|record| record.strip_prefix("pin."));
                    let key = pin.map(|pin| text_key(&format!("pin:{pin}")));
                    let pending = key.map(|key| (key, self.note_starting(key)));
                    self.note_app_opened(&target);
                    self.runs.history.record(target.clone());
                    self.request_slot_launch(&label, request, pending);
                }
            }
            StartRun::OpenElevated { target: TileTarget::Builtin(token), .. } => {
                if let Some(action) = action_named(&token) {
                    self.dispatch_action(WidgetAction::RunQuickAction(action));
                }
            }
            StartRun::OpenElevated { target, label, .. } => {
                if let Some(mut request) = self.request_for(&target) {
                    request.window = LaunchWindow::Elevated;
                    self.request_launch(&label, request);
                }
            }
            StartRun::OpenLocation { path, label } => self.open_program_folder(path, &label),
        }
    }

    /// Show the program at `path` in its folder with it selected, Explorer
    /// run through the launcher worker.
    pub(super) fn open_program_folder(&mut self, path: String, label: &str) {
        self.request_launch(label, folder_request(path));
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

/// Whether opening a target that already has a window switches to that
/// window instead of launching, for a run from the record `record`. The run
/// of a pin's new-window or fallback launch (`fresh`) never does: a new
/// window was asked for, or the window found may be one nobody can see.
fn switches_to_running(record: Option<&str>, fresh: Option<&str>) -> bool {
    record.is_none() || record != fresh
}

/// The Explorer launch that selects `path` in its folder, for Start's "Open
/// file location" and Hexsnap's "Show in folder". Explorer parses its own
/// command line and splits on commas, so the path is quoted inside the one
/// `/select,` argument, always; a path holds no quote of its own.
pub(in crate::app::state) fn folder_request(path: String) -> LaunchRequest {
    LaunchRequest {
        target: super::actions::FILE_EXPLORER.to_owned(),
        arguments: vec![format!("/select,\"{path}\"")],
        verbatim_arguments: true,
        directory: None,
        window: LaunchWindow::Normal,
        literal: false,
    }
}

// #########
// # Tests #
// #########

#[cfg(test)]
mod tests {
    use super::{folder_request, switches_to_running};
    use crate::platform::LaunchWindow;

    #[test]
    fn only_a_pins_new_window_or_fallback_run_skips_the_switch_to_its_running_window() {
        assert!(switches_to_running(Some("pin.discord"), None), "a plain click on a pin, as before");
        assert!(!switches_to_running(Some("pin.discord"), Some("pin.discord")));
        assert!(switches_to_running(Some("pin.notes"), Some("pin.discord")), "another pin's run");
        assert!(switches_to_running(Some("tile.notes"), None));
        assert!(switches_to_running(None, Some("pin.discord")));
    }

    #[test]
    fn the_folder_launch_selects_the_path_in_explorer() {
        let request = folder_request(r"C:\Tools\a.exe".to_owned());
        assert_eq!(request.target, r"%SystemRoot%\explorer.exe");
        assert_eq!(request.arguments, [r#"/select,"C:\Tools\a.exe""#]);
        assert!(request.verbatim_arguments);
        assert_eq!(request.directory, None);
        assert_eq!(request.window, LaunchWindow::Normal);
    }

    #[test]
    fn the_path_stays_whole_with_a_comma_spaces_or_both() {
        for path in [r"D:\Games,old\x.exe", r"C:\Program Files\a.exe", r"D:\My Games,old\x.exe"] {
            let request = folder_request(path.to_owned());
            assert_eq!(request.arguments, [format!("/select,\"{path}\"")], "{path}");
        }
    }
}
