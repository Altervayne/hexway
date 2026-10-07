//! The action dispatcher: the one place a widget or Start intent becomes a side
//! effect through `platform`.

// -- Crate Imports --
use super::AppState;
use crate::config::Edit;
use crate::platform::{LaunchRequest, LaunchWindow, lock_workstation, sign_out};
use crate::ui::{QuickAction, WidgetAction};

/// The shell's own "Show desktop" command, which also brings the windows back.
const SHOW_DESKTOP_TARGET: &str = "shell:::{3080F90D-D7AD-11D9-BD98-0000947B0257}";

// ###################
// # Action dispatch #
// ###################

impl AppState {
    /// Perform one action. The single side-effect site: the bar's clicks (minus
    /// the Start toggle, handled at its click site) and Start's runs all route
    /// here. Every arm logs its failure, so a bad launch never panics the UI.
    /// Launches go to the launcher worker; Lock and sign-out pump nothing and
    /// run here; a look action commits its change and applies it at once.
    pub(super) fn dispatch_action(&mut self, action: WidgetAction) {
        let quick = match action {
            WidgetAction::None | WidgetAction::OpenStart => return,
            WidgetAction::RunQuickAction(quick) => quick,
        };
        match quick {
            QuickAction::Lock => {
                if let Err(error) = lock_workstation() {
                    eprintln!("hexway: workstation lock failed: {error}");
                }
            }
            QuickAction::SignOut => {
                if let Err(error) = sign_out() {
                    eprintln!("hexway: {error}");
                }
            }
            QuickAction::OpenSettings => {
                self.request_launch("Settings", LaunchRequest::open("ms-settings:"));
            }
            QuickAction::ShowDesktop => {
                self.request_launch("Show desktop", LaunchRequest::open(SHOW_DESKTOP_TARGET));
            }
            QuickAction::Snip => self.request_launch("Snip", LaunchRequest::open("ms-screenclip:")),
            QuickAction::Restart => self.request_launch("Restart", shutdown(&["/r", "/t", "0"])),
            QuickAction::ShutDown => {
                self.request_launch("Shut down", shutdown(&["/s", "/hybrid", "/t", "0"]));
            }
            QuickAction::OpenHexwayConfig => match crate::config::default_config_path() {
                // Open Hexway's own config file in whatever the shell associates
                // with it. With no path (APPDATA unset) there is nothing to open.
                Some(path) => self.request_launch(
                    "config.ini",
                    LaunchRequest::open(path.to_string_lossy().into_owned()),
                ),
                None => eprintln!("hexway: no config path to open (APPDATA unset)"),
            },
            QuickAction::ApplyPreset(preset) => self.commit_look(Edit::Preset(preset)),
            QuickAction::SetBarForm(form) => self.commit_look(Edit::Form(form)),
            QuickAction::SetBarStyle(style) => self.commit_look(Edit::BarStyle(style)),
        }
    }
}

/// `shutdown.exe` with `arguments`, run without a window. The tool enables its
/// own privilege.
fn shutdown(arguments: &[&str]) -> LaunchRequest {
    LaunchRequest {
        target: "shutdown.exe".to_owned(),
        arguments: arguments
            .iter()
            .map(|argument| (*argument).to_owned())
            .collect(),
        directory: None,
        window: LaunchWindow::Hidden,
    }
}
