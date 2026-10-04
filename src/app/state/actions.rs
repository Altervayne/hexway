//! The action dispatcher: the one place a widget or hub intent becomes a side
//! effect through `platform`.

// -- Crate Imports --
use super::AppState;
use crate::platform::{launch_application, lock_workstation};
use crate::ui::{QuickAction, WidgetAction};

// ###################
// # Action dispatch #
// ###################

impl AppState {
    /// Perform one widget/hub action. The single side-effect site: the bar's
    /// clicks (minus the hub toggle, handled at its click site) and the hub's key
    /// and click outcomes all route here. Every arm swallows and logs its failure
    /// so a bad launch never panics the UI. `OpenCommandHub` is not run here — it
    /// needs the click's anchor and owning bar, so the bar's click site opens it.
    pub(super) fn dispatch_action(&self, action: WidgetAction) {
        match action {
            WidgetAction::None => {}
            WidgetAction::LaunchApplication { target } => {
                if let Err(error) = launch_application(&target) {
                    eprintln!("hexway: application launch failed: {error}");
                }
            }
            WidgetAction::RunQuickAction(QuickAction::Lock) => {
                if let Err(error) = lock_workstation() {
                    eprintln!("hexway: workstation lock failed: {error}");
                }
            }
            WidgetAction::RunQuickAction(QuickAction::OpenSettings) => {
                // The Settings app opens through the shell like any other target,
                // via its `ms-settings:` protocol — no dedicated platform call.
                if let Err(error) = launch_application("ms-settings:") {
                    eprintln!("hexway: settings launch failed: {error}");
                }
            }
            WidgetAction::RunQuickAction(QuickAction::OpenHexwayConfig) => {
                // Open Hexway's own config file in whatever the shell associates
                // with it. With no resolvable path (APPDATA unset) there is nothing
                // to open, so log and move on.
                match crate::config::default_config_path() {
                    Some(path) => {
                        if let Err(error) = launch_application(&path.to_string_lossy()) {
                            eprintln!("hexway: config open failed: {error}");
                        }
                    }
                    None => eprintln!("hexway: no config path to open (APPDATA unset)"),
                }
            }
            WidgetAction::OpenCommandHub => {
                // Reaching here would mean an OpenCommandHub arrived without the
                // click context needed to place the popup; ignore it rather than
                // open a hub anchored to nothing.
            }
        }
    }
}
